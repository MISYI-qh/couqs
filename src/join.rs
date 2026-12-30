// `{ "other.cqs" } /join.file\` brings the definitions of another file into a
// program. A joined file may only define things, so nothing in it runs on its
// own. Paths stay inside the folder of the main file, and a circle of files
// joining each other is refused.

use crate::error::{self, mk, CqsError, Span};
use crate::lexer;
use crate::parser::{self, Atom, Block, Command, DataBlock, Item};
use std::path::{Component, Path, PathBuf};

pub struct Loader {
    root: PathBuf,
    /// files being joined right now, to catch circles
    open: Vec<PathBuf>,
    /// files already joined, each is brought in once
    done: Vec<PathBuf>,
    pub errs: Vec<CqsError>,
}

fn refuse(span: &Span, wrong: &str, fix: &str) -> CqsError {
    mk(
        "E080",
        span,
        wrong,
        "a joined file is part of the program, so it must be inside the project and may only define things",
        "a safe file of definitions",
        fix,
    )
}

// the path written in the data block right before /join.file\
fn written_path(d: Option<&Item>) -> Option<String> {
    match d {
        Some(Item::Data(DataBlock { block: Block::Atoms(a), .. })) if a.len() == 1 => match &a[0].atom {
            Atom::Text(s) => Some(s.clone()),
            _ => None,
        },
        _ => None,
    }
}

impl Loader {
    pub fn new(main: &Path) -> Loader {
        let full = main.canonicalize().unwrap_or_else(|_| main.to_path_buf());
        let root = full.parent().map(|p| p.to_path_buf()).unwrap_or_default();
        Loader { root, open: vec![full.clone()], done: vec![full], errs: Vec::new() }
    }

    /// Replaces every top-level /join.file\ with the definitions of that file.
    pub fn expand(&mut self, items: Vec<Item>) -> Vec<Item> {
        let mut out: Vec<Item> = Vec::new();
        for it in items {
            match &it {
                Item::Cmd(c) if c.name == "join.file" && c.body.is_none() => match written_path(out.last()) {
                    Some(p) => {
                        out.pop();
                        let joined = self.file(&p, c);
                        out.extend(joined);
                    }
                    None => out.push(it),
                },
                _ => out.push(it),
            }
        }
        out
    }

    fn file(&mut self, name: &str, c: &Command) -> Vec<Item> {
        let rel = Path::new(name);
        let plain = rel.components().all(|x| matches!(x, Component::Normal(_) | Component::CurDir));
        if !plain || !name.ends_with(".cqs") {
            self.errs.push(refuse(&c.span, &format!("\"{}\" is not allowed here", name), "use a .cqs path inside the project folder, without .."));
            return Vec::new();
        }
        let full = match self.root.join(rel).canonicalize() {
            // a link may not lead out of the project either
            Ok(f) if f.starts_with(&self.root) => f,
            _ => {
                self.errs.push(refuse(&c.span, &format!("the file \"{}\" cannot be found in the project", name), "check the name; the path starts at the main file's folder"));
                return Vec::new();
            }
        };
        if self.open.contains(&full) {
            self.errs.push(refuse(&c.span, &format!("\"{}\" joins files in a circle", name), "move the shared parts into a third file"));
            return Vec::new();
        }
        if self.done.contains(&full) {
            return Vec::new();
        }
        let src = match std::fs::read_to_string(&full) {
            Ok(s) => s,
            Err(e) => {
                self.errs.push(refuse(&c.span, &format!("cannot read \"{}\": {}", name, e), "the file must be readable UTF-8 text"));
                return Vec::new();
            }
        };
        self.done.push(full.clone());
        // line numbers of this file start at its own base, so errors name it
        let base = error::add_source(name, &src);
        let mut lx = lexer::lex(&src);
        let mut errs = lx.errors.clone();
        errs.extend(lexer::check_indent(&lx.tokens, &lx.comment_lines));
        for t in lx.tokens.iter_mut() {
            t.span.line += base;
        }
        for e in errs.iter_mut() {
            e.span.line += base;
        }
        if !errs.is_empty() || lx.tokens.is_empty() {
            self.errs.extend(errs);
            return Vec::new();
        }
        let (items, perrs) = parser::parse(lx.tokens);
        if !perrs.is_empty() {
            self.errs.extend(perrs);
            return Vec::new();
        }
        let items = items.unwrap_or_default();
        self.only_definitions(&items);
        self.open.push(full);
        let out = self.expand(items);
        self.open.pop();
        out
    }

    fn only_definitions(&mut self, items: &[Item]) {
        let mut waiting: Option<Span> = None;
        for it in items {
            match it {
                Item::Data(d) => match d.block {
                    Block::Atoms(_) => waiting = Some(d.span.clone()),
                    Block::Chain(_) => self.errs.push(refuse(&d.span, "a joined file runs a command", "keep only definitions in this file")),
                },
                Item::Cmd(c) => {
                    waiting = None;
                    let ok = c.name.starts_with("def:") || c.name == "shape" || c.name == "kinds" || c.name == "join.file";
                    if !ok {
                        self.errs.push(refuse(&c.span, &format!("a joined file runs /{}\\", c.name), "keep only /def, /shape\\, /kinds\\ and /join.file\\ in this file"));
                    }
                }
            }
        }
        if let Some(span) = waiting {
            self.errs.push(refuse(&span, "a joined file holds a value that nothing defines", "remove it"));
        }
    }
}
