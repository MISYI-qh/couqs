// couqs parser: tokens -> syntax tree.
//
// program   :=  ';' ( items )
// items     :=  (data-block | command [ ( items ) ])*
// data-block:=  { atoms }   |   { data-block-or-command chain }
// command   :=  /name\     (only /if\ /loop\ /def:`name\ /repeat:`i\ /each:`x\ take a ( body ))

use crate::error::{mk, CqsError, Span};
use crate::lexer::{Tok, Token};

#[derive(Clone, Debug)]
pub enum Atom {
    Int(i64),
    Float(f64),
    Bool(bool),
    Text(String),
    Name(String),
    ListEx(Box<Atom>),
    /// /node\\ inside [ ]: the type of a shape or of kinds
    Named(String),
}

#[derive(Clone, Debug)]
pub struct AtomS {
    pub atom: Atom,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub enum Block {
    Atoms(Vec<AtomS>),
    Chain(Vec<Item>),
}

#[derive(Clone, Debug)]
pub struct DataBlock {
    pub block: Block,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct Command {
    pub name: String,
    pub span: Span,
    pub body: Option<Vec<Item>>,
}

#[derive(Clone, Debug)]
pub enum Item {
    Data(DataBlock),
    Cmd(Command),
}

#[derive(Clone, Copy, PartialEq)]
enum Term {
    Paren,
    Brace,
}

struct Parser {
    toks: Vec<Token>,
    pos: usize,
    errs: Vec<CqsError>,
}

pub fn parse(tokens: Vec<Token>) -> (Option<Vec<Item>>, Vec<CqsError>) {
    let mut p = Parser { toks: tokens, pos: 0, errs: Vec::new() };
    let items = p.program();
    (items, p.errs)
}

impl Parser {
    fn peek(&self) -> Option<Token> {
        self.toks.get(self.pos).cloned()
    }

    fn last_span(&self) -> Span {
        match self.toks.last() {
            Some(t) => t.span.clone(),
            None => Span::new(1, 1, 1),
        }
    }

    fn err(&mut self, code: &str, span: &Span, wrong: &str, why: &str, missing: &str, fix: &str) {
        self.errs.push(mk(code, span, wrong, why, missing, fix));
    }

    fn program(&mut self) -> Option<Vec<Item>> {
        match self.peek() {
            Some(t) => {
                if t.tok == Tok::Start {
                    self.pos += 1;
                } else {
                    self.err(
                        "E003",
                        &t.span,
                        "the file does not start with ';'",
                        "every couqs file begins with the marker ';' (with the quotes)",
                        "the opening marker ';'",
                        "put ';' on the first line, before anything else",
                    );
                    return None;
                }
            }
            None => {
                self.err(
                    "E003",
                    &Span::new(1, 1, 1),
                    "the file is empty",
                    "every couqs file begins with the marker ';' (with the quotes)",
                    "the opening marker ';' and a program body ( ... )",
                    "start the file with ';' ( ... )",
                );
                return None;
            }
        }
        match self.peek() {
            Some(t) => {
                if t.tok == Tok::LParen {
                    self.pos += 1;
                } else {
                    self.err(
                        "E016",
                        &t.span,
                        "the program body does not start with (",
                        "after ';' the whole program is written inside ( ... )",
                        "an opening (",
                        "write ( right after ';'",
                    );
                    return None;
                }
            }
            None => {
                let sp = self.last_span();
                self.err(
                    "E016",
                    &sp,
                    "the program body is missing",
                    "after ';' the whole program is written inside ( ... )",
                    "an opening (",
                    "write ( right after ';'",
                );
                return None;
            }
        }
        let items = self.items(Term::Paren, true);
        match self.peek() {
            Some(t) => {
                if t.tok == Tok::RParen {
                    self.pos += 1;
                }
            }
            None => {
                let sp = self.last_span();
                self.err(
                    "E015",
                    &sp,
                    "the program's ( is never closed",
                    "every ( needs a matching )",
                    "a closing )",
                    "add ) at the end of the program",
                );
            }
        }
        if let Some(t) = self.peek() {
            self.err(
                "E011",
                &t.span,
                "extra content after the end of the program",
                "the program ends at its closing )",
                "nothing after the closing )",
                "remove everything after the final )",
            );
        }
        Some(items)
    }

    fn items(&mut self, term: Term, allow_body: bool) -> Vec<Item> {
        let mut out: Vec<Item> = Vec::new();
        loop {
            let t = match self.peek() {
                Some(t) => t,
                None => break,
            };
            match t.tok {
                Tok::RParen => {
                    if term == Term::Paren {
                        break;
                    }
                    self.err(
                        "E012",
                        &t.span,
                        "an unexpected )",
                        "this ) does not close any open (",
                        "a matching (",
                        "remove the ) or add the missing (",
                    );
                    self.pos += 1;
                }
                Tok::RBrace => {
                    if term == Term::Brace {
                        break;
                    }
                    self.err(
                        "E012",
                        &t.span,
                        "an unexpected }",
                        "this } does not close any open {",
                        "a matching {",
                        "remove the } or add the missing {",
                    );
                    self.pos += 1;
                }
                Tok::LBrace => {
                    let b = self.data_block();
                    out.push(Item::Data(b));
                }
                Tok::Cmd(ref name) => {
                    self.pos += 1;
                    let nm = name.clone();
                    let mut cmd = Command { name: nm.clone(), span: t.span.clone(), body: None };
                    let wants = nm == "if"
                        || nm == "loop"
                        || nm == "pick"
                        || nm == "else"
                        || nm.starts_with("def:")
                        || nm.starts_with("repeat:")
                        || nm.starts_with("each:")
                        || nm.starts_with("fold:")
                        || nm.starts_with("carry:")
                        || nm.starts_with("file.carry:")
                        || nm.starts_with("while.carry")
                        || nm.starts_with("file.each:")
                        || nm == "shape"
                        || nm == "kinds"
                        || nm == "match"
                        || (nm.starts_with('`') && nm.contains(':'));
                    if wants {
                        if let Some(n) = self.peek() {
                            if n.tok == Tok::LParen {
                                if !allow_body {
                                    self.err(
                                        "E012",
                                        &n.span,
                                        "a ( body inside a { } block",
                                        "blocks { } only hold values and command chains",
                                        "a { } block without a body",
                                        "move the command out of the { } block",
                                    );
                                }
                                self.pos += 1;
                                let body = self.items(Term::Paren, true);
                                match self.peek() {
                                    Some(cl) => {
                                        if cl.tok == Tok::RParen {
                                            self.pos += 1;
                                        }
                                    }
                                    None => {
                                        let sp = self.last_span();
                                        self.err(
                                            "E015",
                                            &sp,
                                            "a ( is never closed",
                                            "every ( needs a matching )",
                                            "a closing )",
                                            "add ) at the end of the body",
                                        );
                                    }
                                }
                                cmd.body = Some(body);
                            }
                        }
                    }
                    // /pick\\ ( ... ) /else\\ ( ... ) is kept as one command with two branches
                    if nm == "else" {
                        match out.last_mut() {
                            Some(Item::Cmd(p)) if p.name == "pick" && p.body.as_ref().map_or(false, |b| !matches!(b.last(), Some(Item::Cmd(n)) if n.name == "no")) => {
                                let yes = Command { name: "yes".to_string(), span: p.span.clone(), body: p.body.take() };
                                let no = Command { name: "no".to_string(), span: cmd.span.clone(), body: cmd.body.take() };
                                p.body = Some(vec![Item::Cmd(yes), Item::Cmd(no)]);
                            }
                            _ => self.err("E012", &cmd.span, "an /else\\ without /pick\\", "/else\\ is only written right after the ( ... ) of /pick\\", "a /pick\\ ( ... ) before it", "write { condition } /pick\\ ( ... ) /else\\ ( ... )"),
                        }
                        continue;
                    }
                    out.push(Item::Cmd(cmd));
                }
                Tok::LParen => {
                    self.err(
                        "E012",
                        &t.span,
                        "an unexpected (",
                        "a ( body is only allowed right after /if\\ , /loop\\ , /repeat:`i\\ , /each:`x\\ or /def:`name\\",
                        "a command that takes a body before the (",
                        "remove the ( ... ) or put it after /if\\ /loop\\ /def:`name\\",
                    );
                    self.pos += 1;
                    let _ = self.items(Term::Paren, true);
                    if let Some(cl) = self.peek() {
                        if cl.tok == Tok::RParen {
                            self.pos += 1;
                        }
                    }
                }
                _ => {
                    self.err(
                        "E013",
                        &t.span,
                        "a value that is not inside { }",
                        "couqs data always goes inside a { } block, followed by a command",
                        "a { } block around the value",
                        "wrap the value like { 5^ }",
                    );
                    self.pos += 1;
                }
            }
        }
        out
    }


    // [0^]  a list example: the type "list of whole numbers" (function parameters and /out\)
    fn list_example(&mut self) -> Option<Atom> {
        let open = self.peek()?;
        self.pos += 1;
        let inner = match self.peek() {
            Some(t) => match t.tok {
                Tok::Int(v) => {
                    self.pos += 1;
                    Some(Atom::Int(v))
                }
                Tok::Float(v) => {
                    self.pos += 1;
                    Some(Atom::Float(v))
                }
                Tok::Bool(v) => {
                    self.pos += 1;
                    Some(Atom::Bool(v))
                }
                Tok::Text(ref s) => {
                    self.pos += 1;
                    Some(Atom::Text(s.clone()))
                }
                Tok::LBracket => self.list_example(),
                Tok::Cmd(ref s) => {
                    self.pos += 1;
                    Some(Atom::Named(s.clone()))
                }
                _ => None,
            },
            None => None,
        };
        if inner.is_none() {
            self.err(
                "E014",
                &open.span,
                "a [ ] with no example value inside",
                "a [ ] holds one example value that gives the type of the list items, like [0^] or [\"\"]",
                "an example value such as 0^, 0.0^^, \"\" or ?1",
                "write the example inside the brackets, like [0^]",
            );
        }
        match self.peek() {
            Some(t) => {
                if t.tok == Tok::RBracket {
                    self.pos += 1;
                } else {
                    self.err(
                        "E015",
                        &open.span,
                        "a [ is never closed",
                        "every [ needs a matching ]",
                        "a closing ]",
                        "add ] after the example value",
                    );
                }
            }
            None => {
                self.err(
                    "E015",
                    &open.span,
                    "a [ is never closed",
                    "every [ needs a matching ]",
                    "a closing ]",
                    "add ] after the example value",
                );
            }
        }
        inner.map(|a| Atom::ListEx(Box::new(a)))
    }

    fn data_block(&mut self) -> DataBlock {
        let open = match self.peek() {
            Some(t) => t,
            None => {
                return DataBlock { block: Block::Atoms(Vec::new()), span: self.last_span() };
            }
        };
        self.pos += 1;
        let span = open.span.clone();
        let block: Block;
        let nested = match self.peek() {
            Some(t) => t.tok == Tok::LBrace,
            None => false,
        };
        if nested {
            let items = self.items(Term::Brace, false);
            block = Block::Chain(items);
        } else {
            let mut atoms: Vec<AtomS> = Vec::new();
            loop {
                let t = match self.peek() {
                    Some(t) => t,
                    None => break,
                };
                if t.tok == Tok::LBracket {
                    let open_span = t.span.clone();
                    if let Some(a) = self.list_example() {
                        atoms.push(AtomS { atom: a, span: open_span });
                    }
                    continue;
                }
                let a: Option<Atom> = match t.tok {
                    Tok::Int(v) => Some(Atom::Int(v)),
                    Tok::Float(v) => Some(Atom::Float(v)),
                    Tok::Bool(v) => Some(Atom::Bool(v)),
                    Tok::Text(ref s) => Some(Atom::Text(s.clone())),
                    Tok::Name(ref s) => Some(Atom::Name(s.clone())),
                    Tok::RBrace => break,
                    _ => {
                        self.err(
                            "E014",
                            &t.span,
                            "something that is not a value inside { }",
                            "a { } block only holds values (numbers, text, ?1/?0, names) or a command chain starting with another { }",
                            "a value",
                            "close the } before this token, or remove it",
                        );
                        None
                    }
                };
                self.pos += 1;
                if let Some(a) = a {
                    atoms.push(AtomS { atom: a, span: t.span.clone() });
                }
            }
            block = Block::Atoms(atoms);
        }
        let mut span = span;
        match self.peek() {
            Some(t) => {
                if t.tok == Tok::RBrace {
                    if t.span.line == span.line && t.span.col >= span.col {
                        span.len = t.span.col - span.col + 1;
                    }
                    self.pos += 1;
                }
            }
            None => {
                let sp = self.last_span();
                self.err(
                    "E015",
                    &sp,
                    "a { is never closed",
                    "every { needs a matching }",
                    "a closing }",
                    "add } at the end of the block",
                );
            }
        }
        DataBlock { block, span }
    }
}
