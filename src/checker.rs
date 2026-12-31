// couqs checker: finds every error before the program is allowed to run.
//
// Rules enforced here:
//  * every command takes exactly the data blocks written right before it
//  * types are never mixed (no automatic conversion)
//  * a name can be created only once, ever (dropped names stay locked)
//  * no names inside loops or function bodies (function parameters excepted)
//  * data or results that nothing uses are errors

use crate::error::{mk, CqsError, Span};
use crate::parser::{Atom, Block, Command, DataBlock, Item};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, PartialEq)]
pub enum Ty {
    Int,
    Float,
    Text,
    Bool,
    List(Box<Ty>),
    /// a shape or kinds declared by the program
    Named(String),
}

impl Ty {
    pub fn name(&self) -> String {
        match self {
            Ty::Int => "a whole number (like 5^)".to_string(),
            Ty::Float => "a decimal number (like 5.0^^)".to_string(),
            Ty::Text => "a text (like \"hi\")".to_string(),
            Ty::Bool => "a boolean (?1 or ?0)".to_string(),
            Ty::List(t) => format!("a list of {}", t.name()),
            Ty::Named(n) => format!("a `{}", n),
        }
    }
}

#[derive(Clone, Debug)]
struct AtomInfo {
    ty: Option<Ty>,
    name: Option<String>,
    missing: Option<String>,
    span: Span,
}

#[derive(Clone, Debug)]
enum Pend {
    Atoms(Vec<AtomInfo>, Span),
    Val(Option<Ty>, Span),
}

impl Pend {
    fn span(&self) -> Span {
        match self {
            Pend::Atoms(_, s) => s.clone(),
            Pend::Val(_, s) => s.clone(),
        }
    }
}

#[derive(Clone, Debug)]
struct Decl {
    kinds: bool,
    fields: Vec<(String, Ty)>,
}

// Some(command) when items[i] is the condition block of a /while.carry\\
fn waits_for(items: &[Item], i: usize) -> Option<&Command> {
    if i > 0 && matches!(items[i - 1], Item::Data(_)) {
        return None;
    }
    match items[i + 1..].iter().find(|x| matches!(x, Item::Cmd(_))) {
        Some(Item::Cmd(c)) if c.name.starts_with("while.carry") => Some(c),
        _ => None,
    }
}

fn holds_named(t: &Ty) -> bool {
    match t {
        Ty::Named(_) => true,
        Ty::List(x) => holds_named(x),
        _ => false,
    }
}

#[derive(Clone, Debug)]
struct FuncSig {
    params: Vec<Ty>,
    out: Ty,
}

struct Checker {
    errs: Vec<CqsError>,
    names: HashMap<String, Option<Ty>>,
    ever: HashSet<String>,
    funcs: HashMap<String, FuncSig>,
    decls: HashMap<String, Decl>,
    /// the condition of /while.carry\\, checked once its names exist
    waiting: Option<DataBlock>,
    /// how many ( bodies ) surround the current item
    body_depth: usize,
    created: Vec<Vec<String>>,
    nested: usize,
    cur_fn: bool,
    fn_out: Option<Ty>,
    fold_depth: usize,
    fold_out: Option<Ty>,
}

const KNOWN: &str = "print nl read + - * % = >> << ! list at drop if loop repeat:`i each:`x fold:`acc:`x def:`name out as:int as:dec as:text len part has up low trim split join add abs pow sqrt min max time.now time.sleep random.int file.read file.write range skip:to file.each:`x file.carry:`x while.carry carry:`x next join.file both any quote line pick else give gives none shape kinds make:`name get:`field match";

pub fn check(items: &[Item]) -> Vec<CqsError> {
    let mut c = Checker {
        errs: Vec::new(),
        names: HashMap::new(),
        ever: HashSet::new(),
        funcs: HashMap::new(),
        decls: HashMap::new(),
        waiting: None,
        body_depth: 0,
        created: vec![Vec::new()],
        nested: 0,
        cur_fn: false,
        fn_out: None,
        fold_depth: 0,
        fold_out: None,
    };
    let left = c.run_items(items, true);
    c.report_unused(&left);
    c.errs
}

fn example_ty_of(a: &Atom) -> Option<Ty> {
    match a {
        Atom::Int(_) => Some(Ty::Int),
        Atom::Float(_) => Some(Ty::Float),
        Atom::Bool(_) => Some(Ty::Bool),
        Atom::Text(_) => Some(Ty::Text),
        Atom::ListEx(inner) => example_ty_of(inner).map(|t| Ty::List(Box::new(t))),
        Atom::Name(_) => None,
        Atom::Named(n) => Some(Ty::Named(format!("{}", n))),
    }
}

fn valid_name(s: &str) -> bool {
    if !s.starts_with('`') {
        return false;
    }
    let rest: Vec<char> = s.chars().skip(1).collect();
    if rest.is_empty() || !rest[0].is_ascii_lowercase() {
        return false;
    }
    rest.iter()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '_')
}

fn body_of(c: &Command) -> &[Item] {
    match &c.body {
        Some(b) => b.as_slice(),
        None => &[],
    }
}

impl Checker {
    fn report_unused(&mut self, left: &[Pend]) {
        for p in left {
            let sp = p.span();
            self.errs.push(mk(
                "E060",
                &sp,
                "data or a result that nothing uses",
                "in couqs every { } block and every command result must be consumed by a command",
                "a command that uses it (for example /print\\ or /`name<-\\)",
                "add a command that uses it, or delete it",
            ));
        }
    }

    fn run_items(&mut self, items: &[Item], allow_new: bool) -> Vec<Pend> {
        let mut pend: Vec<Pend> = Vec::new();
        for (i, it) in items.iter().enumerate() {
            match it {
                Item::Data(db) => {
                    let p = if let Some(cmd) = waits_for(items, i) {
                        self.waiting = Some(db.clone());
                        Pend::Val(None, cmd.span.clone())
                    } else {
                        self.eval_block(db)
                    };
                    pend.push(p);
                }
                Item::Cmd(c) => {
                    pend = self.exec(c, pend, allow_new);
                }
            }
        }
        pend
    }

    fn eval_block(&mut self, db: &DataBlock) -> Pend {
        match &db.block {
            Block::Atoms(atoms) => {
                let mut infos: Vec<AtomInfo> = Vec::new();
                for a in atoms {
                    let sp = a.span.clone();
                    let info = match &a.atom {
                        Atom::Int(_) => AtomInfo { ty: Some(Ty::Int), name: None, missing: None, span: sp },
                        Atom::Float(_) => AtomInfo { ty: Some(Ty::Float), name: None, missing: None, span: sp },
                        Atom::Bool(_) => AtomInfo { ty: Some(Ty::Bool), name: None, missing: None, span: sp },
                        Atom::Text(_) => AtomInfo { ty: Some(Ty::Text), name: None, missing: None, span: sp },
                        Atom::ListEx(inner) => AtomInfo {
                            ty: example_ty_of(inner).map(|t| Ty::List(Box::new(t))),
                            name: None,
                            missing: Some("example".to_string()),
                            span: sp,
                        },
                        Atom::Named(n) => AtomInfo { ty: Some(Ty::Named(n.clone())), name: None, missing: Some("example".to_string()), span: sp },
                        Atom::Name(n) => {
                            if let Some(t) = self.names.get(n) {
                                AtomInfo { ty: t.clone(), name: Some(n.clone()), missing: None, span: sp }
                            } else if self.ever.contains(n) {
                                AtomInfo { ty: None, name: Some(n.clone()), missing: Some("dropped".to_string()), span: sp }
                            } else {
                                AtomInfo { ty: None, name: Some(n.clone()), missing: Some("unknown".to_string()), span: sp }
                            }
                        }
                    };
                    infos.push(info);
                }
                Pend::Atoms(infos, db.span.clone())
            }
            Block::Chain(items) => {
                let outer = std::mem::replace(&mut self.body_depth, 0);
                let left = self.run_items(items, false);
                self.body_depth = outer;
                if left.len() == 1 {
                    let ty = self.one_ty(&left[0], "a { } block");
                    Pend::Val(ty, db.span.clone())
                } else {
                    self.errs.push(mk(
                        "E023",
                        &db.span,
                        &format!("a block that produces {} values", left.len()),
                        "a { } block with a command chain must end with exactly one value",
                        "exactly one value at the end of the chain",
                        "make the chain produce one value",
                    ));
                    Pend::Val(None, db.span.clone())
                }
            }
        }
    }

    fn atom_ty(&mut self, a: &AtomInfo) -> Option<Ty> {
        if let Some(reason) = &a.missing {
            if reason.as_str() == "example" {
                self.errs.push(mk(
                    "E059",
                    &a.span,
                    "a [ ] type example used as a value",
                    "[0^] only describes a type: it is allowed in function parameter blocks and in /out\\",
                    "a real value",
                    "build a list with /list\\ or /range\\ instead",
                ));
                return None;
            }
            let n = a.name.clone().unwrap_or_default();
            if reason.as_str() == "dropped" {
                self.errs.push(mk(
                    "E022",
                    &a.span,
                    &format!("the name {} was dropped", n),
                    "a dropped name stays locked for the whole program and cannot be used again",
                    "a name that is still alive",
                    "create a new value under a new name",
                ));
            } else {
                self.errs.push(mk(
                    "E021",
                    &a.span,
                    &format!("the name {} does not exist here", n),
                    "a name must be created with { value } /`name<-\\ before it is used",
                    "the creation of the name before this line",
                    "create the name first, or fix the spelling",
                ));
            }
            return None;
        }
        a.ty.clone()
    }

    fn one_ty(&mut self, p: &Pend, ctx: &str) -> Option<Ty> {
        match p {
            Pend::Val(t, _) => t.clone(),
            Pend::Atoms(atoms, span) => {
                if atoms.len() != 1 {
                    self.errs.push(mk(
                        "E020",
                        span,
                        &format!("a block with {} values where exactly one is needed", atoms.len()),
                        &format!("{} needs exactly one value in each block", ctx),
                        "exactly one value",
                        "put one value per block (use /list\\ to build a list from several values)",
                    ));
                    return None;
                }
                let a = atoms[0].clone();
                self.atom_ty(&a)
            }
        }
    }

    fn example_ty(&mut self, p: &Pend, ctx: &str) -> Option<Ty> {
        if let Pend::Atoms(atoms, _) = p {
            if atoms.len() == 1 && atoms[0].missing.as_deref() == Some("example") {
                return atoms[0].ty.clone();
            }
        }
        self.one_ty(p, ctx)
    }

    fn same_pair(&mut self, a: &Option<Ty>, b: &Option<Ty>, at: &Span, name: &str) -> Option<Ty> {
        match (a, b) {
            (Some(x), Some(y)) => {
                if x == y {
                    Some(x.clone())
                } else {
                    self.errs.push(mk(
                        "E033",
                        at,
                        &format!("{} and {} cannot be mixed", x.name(), y.name()),
                        &format!("couqs never mixes types: both values of /{}\\ must have the same type", name),
                        "two values of the same type",
                        "make both values the same type (there is no automatic conversion)",
                    ));
                    None
                }
            }
            _ => None,
        }
    }


    fn want(&mut self, p: &Pend, ctx: &str, want: &Ty) -> bool {
        match self.one_ty(p, ctx) {
            Some(t) => {
                if t == *want {
                    true
                } else {
                    let sp = p.span();
                    self.errs.push(mk(
                        "E032",
                        &sp,
                        &format!("{} was given {} but needs {}", ctx, t.name(), want.name()),
                        "couqs never mixes types, so every block must have exactly the type the command needs",
                        &format!("a value of {}", want.name()),
                        "give the command the type it needs (use /as:text\\ or /as:int\\ to convert)",
                    ));
                    false
                }
            }
            None => false,
        }
    }

    fn fallback(&self, name: &str, span: &Span) -> Vec<Pend> {
        let produces = matches!(
            name,
            "read" | "+" | "-" | "*" | "%" | "=" | ">>" | "<<" | "!" | "list" | "at" | "as:int" | "as:dec" | "as:text"
                | "len" | "part" | "has" | "up" | "low" | "trim" | "split" | "join" | "add" | "abs" | "pow" | "sqrt"
                | "min" | "max" | "time.now" | "random.int" | "file.read" | "range"
        ) || name.starts_with("fold:")
            || name.starts_with("make:")
            || name.starts_with("get:")
            || name == "pick"
            || name == "skip:to"
            || name.starts_with("file.each:")
            || name.starts_with("carry:")
            || name.starts_with("file.carry:")
            || name.starts_with("while.carry")
            || name == "both"
            || name == "join.file"
            || name == "any"
            || name == "quote"
            || name == "line"
            || (name.starts_with('`') && !name.ends_with("<-"));
        if produces {
            vec![Pend::Val(None, span.clone())]
        } else {
            Vec::new()
        }
    }

    // A name created inside a ( body ) is visible only in that body.
    fn exec(&mut self, c: &Command, pend: Vec<Pend>, allow_new: bool) -> Vec<Pend> {
        if c.body.is_none() {
            return self.exec_command(c, pend, allow_new);
        }
        self.created.push(Vec::new());
        self.body_depth += 1;
        let out = self.exec_command(c, pend, allow_new);
        self.body_depth -= 1;
        for n in self.created.pop().unwrap_or_default() {
            self.names.remove(&n);
            // the name is free again once its body is over
            self.ever.remove(&n);
        }
        out
    }

    fn exec_command(&mut self, c: &Command, pend: Vec<Pend>, allow_new: bool) -> Vec<Pend> {
        let name = c.name.as_str();
        let span = c.span.clone();
        let is_def = name.starts_with("def:");
        let is_repeat = name.starts_with("repeat:");
        let is_each = name.starts_with("each:");
        let is_fold = name.starts_with("fold:");
        let is_store = name.starts_with('`') && name.ends_with("<-");
        let is_call = name.starts_with('`') && !name.ends_with("<-");
        if name == "shape" || name == "kinds" {
            return self.exec_decl(c, pend, &span);
        }
        // { } /quote\\ and { } /line\\ give the two characters a text cannot hold
        if name == "quote" || name == "line" {
            if pend.len() != 1 || !matches!(pend.first(), Some(Pend::Atoms(a, _)) if a.is_empty()) {
                self.shape_err(&span, &format!("/{}\\ takes one empty block", name), "write { } /quote\\ or { } /line\\");
            }
            return vec![Pend::Val(Some(Ty::Text), span.clone())];
        }
        if name == "none" {
            return self.exec_none(pend, &span);
        }
        if name == "pick" {
            return self.exec_pick(c, pend, allow_new, &span);
        }
        if name == "give" {
            self.shape_err(&span, "/give\\ in the wrong place", "use /give\\ only as the last line of a /pick\\, /else\\ or /match\\ branch");
            return Vec::new();
        }
        if let Some(var) = name.strip_prefix("carry:").or_else(|| name.strip_prefix("file.carry:")) {
            return self.exec_carry(c, Some(var), pend, &span);
        }
        if name.starts_with("while.carry") {
            return self.exec_carry(c, None, pend, &span);
        }
        if name == "next" {
            self.shape_err(&span, "/next\\ in the wrong place", "use /next\\ only as the last line of a /carry:`x\\ body");
            return Vec::new();
        }
        // { text } { from } { set } /skip:to\\  the first position of a character in the set
        if name == "skip:to" {
            if pend.len() != 3 {
                self.shape_err(&span, "/skip:to\\ needs a text, a position and the characters to stop at", "write { `s } { `i } { \" ()\" } /skip:to\\");
            } else {
                for (p, t) in pend.iter().zip([Ty::Text, Ty::Int, Ty::Text].iter()) {
                    let _ = self.want(p, "/skip:to\\", t);
                }
            }
            return vec![Pend::Val(Some(Ty::Int), span.clone())];
        }
        // { "file" } /file.each:`part\\ ( ... )   runs the body once for every line
        if let Some(var) = name.strip_prefix("file.each:") {
            if pend.len() != 1 || !valid_name(var) || self.names.contains_key(var) {
                self.shape_err(&span, "/file.each needs one file path and a new name", "write { \"a.txt\" } /file.each:`line\\ ( ... )");
                return Vec::new();
            }
            let _ = self.want(&pend[0], "/file.each", &Ty::Text);
            self.names.insert(var.to_string(), Some(Ty::Text));
            self.created.push(Vec::new());
            self.nested += 1;
            let left = self.run_items(body_of(c), false);
            self.report_unused(&left);
            self.nested -= 1;
            for n in self.created.pop().unwrap_or_default() {
                self.names.remove(&n);
                self.ever.remove(&n);
            }
            self.names.remove(var);
            return Vec::new();
        }
        // { a } { b } /both\\  (and)      { a } { b } /any\\  (or)
        if name == "both" || name == "any" {
            if pend.len() != 2 {
                self.shape_err(&span, &format!("/{}\\ needs two blocks", name), "write { a } { b } /both\\ or { a } { b } /any\\");
            } else {
                for p in &pend {
                    let _ = self.want(p, &format!("/{}\\", name), &Ty::Bool);
                }
            }
            return vec![Pend::Val(Some(Ty::Bool), span.clone())];
        }
        // the loader has already replaced every /join.file\\ that is written correctly
        if name == "join.file" {
            self.errs.push(mk(
                "E080",
                &span,
                "/join.file\\ cannot be used here",
                "files are joined before the program runs",
                "a written path at the top level",
                "write { \"other.cqs\" } /join.file\\ at the top level of a file",
            ));
            return Vec::new();
        }
        if name == "match" {
            return self.exec_match(c, pend, allow_new, &span);
        }
        if let Some(target) = name.strip_prefix("make:") {
            return self.exec_make(target, pend, &span);
        }
        if let Some(field) = name.strip_prefix("get:") {
            return self.exec_get(field, pend, &span);
        }
        let builtin = matches!(
            name,
            "print" | "nl" | "read" | "+" | "-" | "*" | "%" | "=" | ">>" | "<<" | "!" | "list" | "at"
                | "drop" | "if" | "loop" | "out" | "as:int" | "as:dec" | "as:text" | "len" | "part" | "has"
                | "up" | "low" | "trim" | "split" | "join" | "add"
                | "abs" | "pow" | "sqrt" | "min" | "max" | "time.now" | "time.sleep" | "random.int" | "file.read" | "file.write" | "range"
        );

        if !(builtin || is_def || is_store || is_repeat || is_each || is_fold || (is_call && self.funcs.contains_key(name))) {
            let wrong = if is_call {
                format!("the function {} is not defined (yet)", name)
            } else {
                format!("an unknown command /{}\\", name)
            };
            self.errs.push(mk(
                "E050",
                &span,
                &wrong,
                "only built-in commands and functions defined earlier in the file can be used",
                &format!("one of: {}", KNOWN),
                "check the spelling, or define the function before using it",
            ));
            return Vec::new();
        }

        if (name == "if" || name == "loop" || is_def || is_repeat || is_each || is_fold) && c.body.is_none() {
            self.errs.push(mk(
                "E051",
                &span,
                &format!("/{}\\ has no ( ... ) body", name),
                "/if\\ , /loop\\ , /repeat:`i\\ , /each:`x\\ and /def:`name\\ are followed by a ( ... ) body",
                "a ( ... ) body right after the command",
                "write the body inside ( ) after the command",
            ));
            return self.fallback(name, &span);
        }

        let arity: Option<usize> = if is_def {
            None
        } else if is_fold {
            Some(2)
        } else if is_store || is_repeat || is_each {
            Some(1)
        } else if is_call {
            self.funcs.get(name).map(|f| f.params.len())
        } else {
            Some(match name {
                "print" | "nl" | "!" | "list" | "drop" | "if" | "as:int" | "as:dec" | "as:text" | "len" | "up" | "low"
                | "trim" | "abs" | "sqrt" | "time.now" | "time.sleep" | "file.read" => 1,
                "part" => 3,
                _ => 2,
            })
        };

        if let Some(n) = arity {
            if pend.len() != n {
                self.errs.push(mk(
                    "E030",
                    &span,
                    &format!("/{}\\ has {} data block(s) before it but needs {}", name, pend.len(), n),
                    "in couqs every command takes exactly the data blocks written right before it (data first, then the command)",
                    &format!("exactly {} data block(s) before /{}\\", n, name),
                    "write the data blocks right before the command, no more and no fewer",
                ));
                return self.fallback(name, &span);
            }
        }

        if is_def {
            return self.exec_def(c, pend, &span);
        }
        if is_fold {
            return self.exec_fold(c, pend, &span);
        }
        if is_repeat || is_each {
            return self.exec_counted(c, pend, &span, is_repeat);
        }
        if is_store {
            return self.exec_store(c, pend, allow_new, &span);
        }
        if is_call {
            return self.exec_call(c, pend, &span);
        }
        self.exec_builtin(c, pend, allow_new, &span)
    }



    fn shape_err(&mut self, span: &Span, wrong: &str, fix: &str) {
        self.errs.push(mk(
            "E070",
            span,
            wrong,
            "shapes and kinds are strict: every part is declared once and used with its exact type",
            "a use that matches the declaration",
            fix,
        ));
    }

    // every type named inside [ /x\\ ] must be declared
    fn known(&self, t: &Ty) -> bool {
        match t {
            Ty::Named(n) => self.decls.contains_key(n),
            Ty::List(x) => self.known(x),
            _ => true,
        }
    }

    // { `node } /shape\\ ( { `value 0^ } ... )   and   { `item } /kinds\\ ( { `num 0^ } ... )
    fn exec_decl(&mut self, c: &Command, pend: Vec<Pend>, span: &Span) -> Vec<Pend> {
        let how = "write { `node } /shape\\ ( { `value 0^ } ) with one { `name example } block per part, at the top level";
        let name = match pend.as_slice() {
            [Pend::Atoms(a, _)] if a.len() == 1 => a[0].name.clone(),
            _ => None,
        };
        let name = match name {
            Some(n) if self.nested == 0 && valid_name(&n) && !self.ever.contains(&n) => n,
            _ => {
                self.shape_err(span, &format!("/{}\\ needs a brand-new name at the top level", c.name), how);
                return Vec::new();
            }
        };
        let key = name[1..].to_string();
        self.ever.insert(name);
        let kinds = c.name == "kinds";
        // registered first, so that a part can be a list of the same shape
        self.decls.insert(key.clone(), Decl { kinds, fields: Vec::new() });
        let mut fields: Vec<(String, Ty)> = Vec::new();
        for it in body_of(c) {
            let part = match it {
                Item::Data(db) => match &db.block {
                    Block::Atoms(a) if a.len() == 2 => match (&a[0].atom, example_ty_of(&a[1].atom)) {
                        (Atom::Name(n), Some(t)) if self.known(&t) && !fields.iter().any(|f| f.0 == n[1..]) => {
                            Some((n[1..].to_string(), t))
                        }
                        _ => None,
                    },
                    _ => None,
                },
                Item::Cmd(_) => None,
            };
            match part {
                Some(p) => fields.push(p),
                None => self.shape_err(span, "a part that is not { `name example }, or is written twice", how),
            }
        }
        if fields.is_empty() {
            self.shape_err(span, &format!("/{}\\ with no parts", c.name), how);
        }
        self.decls.insert(key, Decl { kinds, fields });
        Vec::new()
    }

    // { 5^ } { `xs } /make:`node\\   and   { 5^ } /make:`item.num\\
    fn exec_make(&mut self, target: &str, pend: Vec<Pend>, span: &Span) -> Vec<Pend> {
        let full = target.strip_prefix('`').unwrap_or("");
        let (name, kind) = match full.split_once('.') {
            Some((n, k)) => (n, Some(k)),
            None => (full, None),
        };
        let want: Option<Vec<Ty>> = self.decls.get(name).and_then(|d| match kind {
            None if !d.kinds => Some(d.fields.iter().map(|f| f.1.clone()).collect()),
            Some(k) if d.kinds => d.fields.iter().find(|f| f.0 == k).map(|f| vec![f.1.clone()]),
            _ => None,
        });
        let want = match want {
            Some(w) => w,
            None => {
                self.shape_err(span, &format!("/make:{}\\ does not match any declaration", target), "use /make:`name\\ for a shape and /make:`name.kind\\ for kinds");
                return vec![Pend::Val(None, span.clone())];
            }
        };
        if pend.len() != want.len() {
            self.shape_err(span, &format!("/make:{}\\ has {} block(s) but needs {}", target, pend.len(), want.len()), "give one block per part, in the declared order");
        }
        for (p, w) in pend.iter().zip(want.iter()) {
            let _ = self.want(p, "/make\\", w);
        }
        vec![Pend::Val(Some(Ty::Named(name.to_string())), span.clone())]
    }

    // Runs one branch. Some(type) when it ends with { value } /give\\
    fn run_branch(&mut self, b: &Command, allow_new: bool) -> Option<Option<Ty>> {
        let body = body_of(b);
        let gives = matches!(body.last(), Some(Item::Cmd(g)) if g.name == "give");
        let items = if gives { &body[..body.len() - 1] } else { body };
        self.created.push(Vec::new());
        self.nested += 1;
        let left = self.run_items(items, allow_new);
        let mut result = None;
        if gives {
            if left.len() == 1 {
                result = Some(self.one_ty(&left[0], "/give\\"));
            } else {
                self.shape_err(&b.span, "/give\\ needs exactly one value", "end the branch with { value } /give\\");
                result = Some(None);
            }
        } else {
            self.report_unused(&left);
        }
        self.nested -= 1;
        for n in self.created.pop().unwrap_or_default() {
            self.names.remove(&n);
            self.ever.remove(&n);
        }
        result
    }

    // { condition } /pick\\ ( ... { a } /give\\ ) /else\\ ( ... { b } /give\\ )
    fn exec_pick(&mut self, c: &Command, pend: Vec<Pend>, allow_new: bool, span: &Span) -> Vec<Pend> {
        let how = "write { condition } /pick\\ ( { a } /give\\ ) /else\\ ( { b } /give\\ )";
        let none = vec![Pend::Val(None, span.clone())];
        if pend.len() != 1 {
            self.shape_err(span, "/pick\\ needs exactly one condition", how);
            return none;
        }
        let _ = self.want(&pend[0], "/pick\\", &Ty::Bool);
        let mut tys = Vec::new();
        for it in body_of(c) {
            match it {
                Item::Cmd(b) if b.name == "yes" || b.name == "no" => tys.push(self.run_branch(b, allow_new)),
                _ => {}
            }
        }
        match tys.as_slice() {
            [Some(a), Some(b)] => {
                if let (Some(x), Some(y)) = (a, b) {
                    if x != y {
                        self.shape_err(span, &format!("the branches give {} and {}", x.name(), y.name()), "give the same type in both branches");
                        return none;
                    }
                }
                vec![Pend::Val(a.clone(), span.clone())]
            }
            _ => {
                self.shape_err(span, "/pick\\ without two branches that each end with /give\\", how);
                none
            }
        }
    }

    // { list } { `a 0^ } { `b [0^] } /carry:`x\\ ( ... { new a } { new b } /next\\ )
    // two values travel from round to round; the second one is the result
    // /file.carry:`line\\ does the same over the lines of a file, and
    // /while.carry\\ repeats for as long as its condition block is ?1
    fn exec_carry(&mut self, c: &Command, var: Option<&str>, pend: Vec<Pend>, span: &Span) -> Vec<Pend> {
        let condition = if var.is_none() { self.waiting.take() } else { None };
        let how = "write { list } { `a 0^ } { `b [0^] } /carry:`x>`b\\ ( ... { new a } { new b } /next\\ )";
        // /carry:`x>`b\\ gives `b after the loop; without > it is the last one
        let var = var.map(|v| v.split_once('>').map_or(v, |x| x.0));
        let chosen = c.name.split_once('>').map(|x| x.1.to_string());
        let none = vec![Pend::Val(None, span.clone())];
        if pend.len() < 2 {
            self.shape_err(span, "/carry\\ needs a list and at least one { `name start } block", how);
            return none;
        }
        let item = if var.is_none() {
            None
        } else if c.name.starts_with("file.") {
            let _ = self.want(&pend[0], "/file.carry", &Ty::Text);
            Some(Ty::Text)
        } else {
            match self.one_ty(&pend[0], "/carry\\") {
                Some(Ty::List(t)) => Some(*t),
                Some(t) => {
                    self.shape_err(span, &format!("/carry\\ was given {}", t.name()), how);
                    return none;
                }
                None => return none,
            }
        };
        let mut vars: Vec<(String, Ty)> = Vec::new();
        for p in &pend[1..] {
            let found = match p {
                Pend::Atoms(a, _) if a.len() == 2 => match (&a[0].name, &a[1].name, &a[1].ty) {
                    (Some(n), None, Some(t)) if self.known(t) => Some((n.clone(), t.clone())),
                    (Some(n), Some(from), Some(t)) if self.names.contains_key(from) => Some((n.clone(), t.clone())),
                    _ => None,
                },
                _ => None,
            };
            match found {
                Some(v) => vars.push(v),
                None => {
                    self.shape_err(span, "a carried value is not written as { `name start }", how);
                    return none;
                }
            }
        }
        let mut names: Vec<String> = vars.iter().map(|v| v.0.clone()).collect();
        names.extend(var.map(|v| v.to_string()));
        let clash = names.iter().enumerate().any(|(i, n)| !valid_name(n) || self.names.contains_key(n) || names[..i].contains(n));
        if clash {
            self.shape_err(span, "the names of /carry\\ are invalid, repeated or already in use", "use different names that are not visible here");
            return none;
        }
        let result = match &chosen {
            Some(n) => match vars.iter().find(|v| &v.0 == n) {
                Some(v) => v.1.clone(),
                None => {
                    self.shape_err(span, &format!("{} is not one of the carried names", n), "name one of the carried values after >");
                    return none;
                }
            },
            None => vars[vars.len() - 1].1.clone(),
        };
        for (n, t) in vars.iter().cloned().chain(var.map(|v| v.to_string()).zip(item)) {
            self.names.insert(n, Some(t));
        }
        if var.is_none() {
            match condition {
                Some(db) => {
                    let p = self.eval_block(&db);
                    let _ = self.want(&p, "/while.carry\\", &Ty::Bool);
                }
                None => self.shape_err(span, "/while.carry\\ without a condition block", how),
            }
        }
        let body = body_of(c);
        let ends = matches!(body.last(), Some(Item::Cmd(g)) if g.name == "next");
        self.created.push(Vec::new());
        self.nested += 1;
        let left = self.run_items(if ends { &body[..body.len() - 1] } else { body }, false);
        if ends && left.len() == vars.len() {
            for (p, (_, t)) in left.iter().zip(vars.iter()) {
                let _ = self.want(p, "/next\\", t);
            }
        } else {
            self.shape_err(span, "the body of /carry\\ must end with one new value for every carried name, then /next\\", how);
        }
        self.nested -= 1;
        for n in self.created.pop().unwrap_or_default() {
            self.names.remove(&n);
            self.ever.remove(&n);
        }
        for n in &names {
            self.names.remove(n);
        }
        vec![Pend::Val(Some(result), span.clone())]
    }

    // { [/node\\] } /none\\   an empty list of the type shown
    fn exec_none(&mut self, pend: Vec<Pend>, span: &Span) -> Vec<Pend> {
        let t = match pend.as_slice() {
            [Pend::Atoms(a, _)] if a.len() == 1 && a[0].missing.as_deref() == Some("example") => a[0].ty.clone(),
            _ => None,
        };
        match t {
            Some(t @ Ty::List(_)) if self.known(&t) => vec![Pend::Val(Some(t), span.clone())],
            _ => {
                self.shape_err(span, "/none\\ was not given a list type", "write { [0^] } /none\\ or { [/node\\] } /none\\ with a declared shape");
                vec![Pend::Val(None, span.clone())]
            }
        }
    }

    // { `n } /get:`value\\
    fn exec_get(&mut self, field: &str, pend: Vec<Pend>, span: &Span) -> Vec<Pend> {
        let none = vec![Pend::Val(None, span.clone())];
        if pend.len() != 1 {
            self.shape_err(span, "/get\\ needs exactly one block", "write { `n } /get:`value\\");
            return none;
        }
        let t = match self.one_ty(&pend[0], "/get\\") {
            Some(t) => t,
            None => return none,
        };
        let found = match &t {
            Ty::Named(n) => self.decls.get(n).filter(|d| !d.kinds).and_then(|d| {
                d.fields.iter().find(|f| Some(f.0.as_str()) == field.strip_prefix('`')).map(|f| f.1.clone())
            }),
            _ => None,
        };
        match found {
            Some(f) => vec![Pend::Val(Some(f), span.clone())],
            None => {
                self.shape_err(span, &format!("{} has no part {}", t.name(), field), "use the name of a part declared with /shape\\");
                none
            }
        }
    }

    // { `x } /match\\ ( /`num:`n\\ ( ... ) /`word:`w\\ ( ... ) )   every kind, once
    fn exec_match(&mut self, c: &Command, pend: Vec<Pend>, allow_new: bool, span: &Span) -> Vec<Pend> {
        let how = "write { `x } /match\\ ( /`num:`n\\ ( ... ) ) with one branch for every kind";
        if pend.len() != 1 {
            self.shape_err(span, "/match\\ needs exactly one block", how);
            return Vec::new();
        }
        let t = match self.one_ty(&pend[0], "/match\\") {
            Some(t) => t,
            None => return Vec::new(),
        };
        let kinds = match &t {
            Ty::Named(n) => self.decls.get(n).filter(|d| d.kinds).map(|d| d.fields.clone()),
            _ => None,
        };
        let kinds = match kinds {
            Some(k) => k,
            None => {
                self.shape_err(span, &format!("/match\\ was given {}", t.name()), "/match\\ takes a value made from /kinds\\");
                return Vec::new();
            }
        };
        let mut seen: HashSet<String> = HashSet::new();
        let mut given: Vec<Option<Option<Ty>>> = Vec::new();
        for it in body_of(c) {
            let branch = match it {
                Item::Cmd(b) if b.body.is_some() => b.name.split_once(':').map(|(k, v)| (b, k.to_string(), v.to_string())),
                _ => None,
            };
            let (b, kind, var) = match branch {
                Some(x) => x,
                None => {
                    self.shape_err(span, "something in /match\\ that is not a branch", how);
                    continue;
                }
            };
            let ty = kinds.iter().find(|f| Some(f.0.as_str()) == kind.strip_prefix('`')).map(|f| f.1.clone());
            if ty.is_none() || !seen.insert(kind.clone()) {
                self.shape_err(&b.span, &format!("an unknown or repeated branch /{}\\", b.name), how);
                continue;
            }
            if !valid_name(&var) || self.names.contains_key(&var) {
                self.shape_err(&b.span, &format!("the branch name {} is invalid or already in use", var), "use a name that is not visible here");
                continue;
            }
            self.names.insert(var.clone(), ty);
            given.push(self.run_branch(b, allow_new));
            self.names.remove(&var);
        }
        if seen.len() != kinds.len() {
            self.shape_err(span, "/match\\ does not handle every kind", how);
        }
        if given.iter().all(|g| g.is_none()) {
            return Vec::new();
        }
        let first = given.iter().flatten().flatten().next().cloned();
        if given.iter().any(|g| g.is_none()) || given.iter().flatten().flatten().any(|t| Some(t) != first.as_ref()) {
            self.shape_err(span, "/match\\ branches that do not all give the same type", "end every branch with { value } /give\\ of one type, or none of them");
        }
        vec![Pend::Val(first, span.clone())]
    }

    // { list } { start } /fold:`acc:`x\ ( ... { new value } { example } /out\ )
    // `acc holds the running result, `x the current item. The result of the whole fold is the last `acc.
    fn exec_fold(&mut self, c: &Command, pend: Vec<Pend>, span: &Span) -> Vec<Pend> {
        let t_list = self.one_ty(&pend[0], "/fold\\");
        let t_init = self.one_ty(&pend[1], "/fold\\");
        let mut item_ty: Option<Ty> = None;
        match &t_list {
            Some(Ty::List(inner)) => item_ty = Some((**inner).clone()),
            Some(other) => {
                let sp = pend[0].span();
                self.errs.push(mk(
                    "E035",
                    &sp,
                    &format!("/fold\\ was given {}", other.name()),
                    "/fold\\ goes through the items of a list",
                    "a list as the first block",
                    "build a list first with /list\\",
                ));
            }
            None => {}
        }
        let parts: Vec<String> = c.name[5..].split(':').map(|s| s.to_string()).collect();
        if parts.len() != 2 || !valid_name(&parts[0]) || !valid_name(&parts[1]) || parts[0] == parts[1] {
            self.errs.push(mk(
                "E038",
                span,
                &format!("invalid names in /{}\\", c.name),
                "a fold needs two different names: one for the running result and one for the current item",
                "two names like /fold:`acc:`x\\",
                "write /fold:`acc:`x\\",
            ));
            return Vec::new();
        }
        let acc = parts[0].clone();
        let x = parts[1].clone();
        for n in [&acc, &x] {
            if self.names.contains_key(n) {
                self.errs.push(mk(
                    "E043",
                    span,
                    &format!("the fold name {} is already in use here", n),
                    "a fold name must not hide a name that exists at this point",
                    "a name that is not visible here",
                    "use different names for this fold",
                ));
                return Vec::new();
            }
        }
        self.names.insert(acc.clone(), t_init.clone());
        self.names.insert(x.clone(), item_ty);
        let saved_out = self.fold_out.take();
        self.fold_depth += 1;
        self.nested += 1;
        let body = body_of(c);
        let left = self.run_items(body, false);
        self.nested -= 1;
        self.fold_depth -= 1;
        self.report_unused(&left);
        self.names.remove(&acc);
        self.names.remove(&x);
        let out_ty = std::mem::replace(&mut self.fold_out, saved_out);
        let last_is_out = match body.last() {
            Some(Item::Cmd(cc)) => cc.name == "out",
            _ => false,
        };
        let out_count = body
            .iter()
            .filter(|i| match i {
                Item::Cmd(cc) => cc.name == "out",
                _ => false,
            })
            .count();
        if !last_is_out || out_count != 1 {
            self.errs.push(mk(
                "E058",
                span,
                "a fold body that does not end with exactly one /out\\",
                "a fold body ends with the new running result: { value } { example } /out\\",
                "{ new value } { example } /out\\ as the last line of the body",
                "end the body with the new value and its type, like { 0^ } /out\\",
            ));
        }
        if let (Some(o), Some(a)) = (&out_ty, &t_init) {
            if o != a {
                self.errs.push(mk(
                    "E056",
                    span,
                    &format!("the fold gives back {} but it started with {}", o.name(), a.name()),
                    "the running result keeps the type of the start value",
                    "a new value of the same type as the start value",
                    "make the new value the same type as the start value",
                ));
            }
        }
        vec![Pend::Val(t_init, span.clone())]
    }

    // /repeat:`i\ ( ... )  and  /each:`x\ ( ... )
    // The loop name exists only inside the body, is read-only, and does not lock the name.
    fn exec_counted(&mut self, c: &Command, pend: Vec<Pend>, span: &Span, repeat: bool) -> Vec<Pend> {
        let var = if repeat { c.name[7..].to_string() } else { c.name[5..].to_string() };
        let me = if repeat { "/repeat\\" } else { "/each\\" };
        let t = self.one_ty(&pend[0], me);
        let mut item_ty: Option<Ty> = None;
        match (&t, repeat) {
            (Some(Ty::Int), true) => item_ty = Some(Ty::Int),
            (Some(other), true) => {
                let sp = pend[0].span();
                self.errs.push(mk(
                    "E032",
                    &sp,
                    &format!("the number of rounds is {}", other.name()),
                    "/repeat:`i\\ takes the number of rounds as a whole number",
                    "a whole number like 5^",
                    "write the number of rounds as a whole number",
                ));
            }
            (Some(Ty::List(inner)), false) => item_ty = Some((**inner).clone()),
            (Some(other), false) => {
                let sp = pend[0].span();
                self.errs.push(mk(
                    "E035",
                    &sp,
                    &format!("/each:`x\\ was given {}", other.name()),
                    "/each:`x\\ goes through the items of a list",
                    "a list",
                    "build a list first with /list\\",
                ));
            }
            (None, _) => {}
        }
        if !valid_name(&var) {
            self.errs.push(mk(
                "E038",
                span,
                &format!("an invalid loop name in /{}\\", c.name),
                "a loop name follows the name rules: a backtick, a lowercase letter, then lowercase letters, digits or _",
                "a name like `i",
                if repeat { "write /repeat:`i\\" } else { "write /each:`x\\" },
            ));
            return Vec::new();
        }
        if self.names.contains_key(&var) {
            self.errs.push(mk(
                "E043",
                span,
                &format!("the loop name {} is already in use here", var),
                "a loop name must not hide a name that exists at this point, including the name of an outer loop",
                "a name that is not visible here",
                "use a different name for this loop",
            ));
            return Vec::new();
        }
        self.names.insert(var.clone(), item_ty);
        self.nested += 1;
        let left = self.run_items(body_of(c), false);
        self.nested -= 1;
        self.report_unused(&left);
        self.names.remove(&var);
        Vec::new()
    }

    fn exec_store(&mut self, c: &Command, pend: Vec<Pend>, allow_new: bool, span: &Span) -> Vec<Pend> {
        let base = c.name[..c.name.len() - 2].to_string();
        if !valid_name(&base) {
            self.errs.push(mk(
                "E038",
                span,
                &format!("an invalid name in /{}\\", c.name),
                "a name starts with a backtick, then a lowercase letter, then lowercase letters, digits or _",
                "a name like `age",
                "write the command like /`age<-\\",
            ));
            return Vec::new();
        }
        let ty = self.one_ty(&pend[0], "storing a value");
        // at the top level, and inside any ( body ), but never inside a { } block
        if !allow_new && self.body_depth == 0 {
            self.errs.push(mk(
                "E041",
                span,
                &format!("the name {} is created here", base),
                "names cannot be created inside a { } block",
                "a place where the name would stay visible",
                "create the name outside the { } block",
            ));
            return Vec::new();
        }
        if self.ever.contains(&base) {
            self.errs.push(mk(
                "E040",
                span,
                &format!("the name {} was already used", base),
                "a name that was ever created is locked for the whole program, even after /drop\\",
                "a brand-new name",
                "use a different name for the new value",
            ));
            return Vec::new();
        }
        self.ever.insert(base.clone());
        self.names.insert(base.clone(), ty);
        if let Some(l) = self.created.last_mut() {
            l.push(base);
        }
        Vec::new()
    }

    fn exec_call(&mut self, c: &Command, pend: Vec<Pend>, span: &Span) -> Vec<Pend> {
        let sig = match self.funcs.get(c.name.as_str()) {
            Some(s) => s.clone(),
            None => return vec![Pend::Val(None, span.clone())],
        };
        let ctx = format!("/{}\\", c.name);
        for (i, p) in pend.iter().enumerate() {
            let t = self.one_ty(p, &ctx);
            if let Some(t) = t {
                if t != sig.params[i] {
                    let sp = p.span();
                    self.errs.push(mk(
                        "E033",
                        &sp,
                        &format!("{} was given but the function expects {}", t.name(), sig.params[i].name()),
                        "a function argument must have exactly the type of its parameter",
                        &format!("a value of {}", sig.params[i].name()),
                        "pass a value of the right type",
                    ));
                }
            }
        }
        vec![Pend::Val(Some(sig.out.clone()), span.clone())]
    }

    fn exec_def(&mut self, c: &Command, pend: Vec<Pend>, span: &Span) -> Vec<Pend> {
        if self.nested > 0 || self.cur_fn {
            self.errs.push(mk(
                "E053",
                span,
                "a function defined here",
                "functions can only be defined at the top level of the program",
                "a top-level position",
                "move the /def:`name\\ to the top level",
            ));
            return Vec::new();
        }
        // /def:`name:100^\\ may call itself, at most 100 calls deep
        let (fname, limit) = match c.name[4..].split_once(':') {
            Some((n, l)) => (n.to_string(), Some(l.to_string())),
            None => (c.name[4..].to_string(), None),
        };
        let mut bad = false;
        if let Some(l) = &limit {
            let ok = l.strip_suffix('^').and_then(|x| x.parse::<u32>().ok()).map_or(false, |x| (1..=10000).contains(&x));
            if !ok {
                self.errs.push(mk(
                    "E071",
                    span,
                    "an invalid depth limit",
                    "a function that calls itself states how deep it may go, from 1^ to 10000^",
                    "a limit such as 100^",
                    "write /def:`name:100^\\",
                ));
                bad = true;
            }
        }
        if !valid_name(&fname) {
            self.errs.push(mk(
                "E038",
                span,
                "an invalid function name",
                "function names follow the name rules: a backtick, a lowercase letter, then lowercase letters, digits or _",
                "a name like `twice",
                "write /def:`twice\\",
            ));
            bad = true;
        } else if self.ever.contains(&fname) {
            self.errs.push(mk(
                "E040",
                span,
                &format!("the name {} was already used", fname),
                "a name that was ever created is locked for the whole program",
                "a brand-new name",
                "use a different function name",
            ));
            bad = true;
        }
        if pend.is_empty() {
            self.errs.push(mk(
                "E054",
                span,
                "a function with no parameter block",
                "/def:`name\\ takes one block per parameter, like { `x 0^ }",
                "at least one block like { `x 0^ }",
                "add a parameter block before /def:`name\\",
            ));
            bad = true;
        }
        let mut pnames: Vec<String> = Vec::new();
        let mut ptys: Vec<Ty> = Vec::new();
        let mut pmap: HashMap<String, Option<Ty>> = HashMap::new();
        for p in &pend {
            let mut ok = false;
            if let Pend::Atoms(atoms, _) = p {
                // { `n `node }: the parameter is one value of a shape or of kinds
                let shape = atoms.get(1).and_then(|a| a.name.as_ref()).filter(|n| self.decls.contains_key(&n[1..])).map(|n| Ty::Named(n[1..].to_string()));
                if atoms.len() == 2 && atoms[0].name.is_some() && (atoms[1].name.is_none() || shape.is_some()) {
                    let pn = atoms[0].name.clone().unwrap_or_default();
                    if let Some(t) = shape.clone().or_else(|| atoms[1].ty.clone()) {
                        if self.ever.contains(&pn) || pnames.contains(&pn) {
                            self.errs.push(mk(
                                "E042",
                                &atoms[0].span,
                                &format!("the parameter name {} is already taken", pn),
                                "a parameter cannot reuse a global name or another parameter of the same function",
                                "a different parameter name",
                                "rename the parameter",
                            ));
                            bad = true;
                        }
                        pnames.push(pn.clone());
                        ptys.push(t.clone());
                        pmap.insert(pn, Some(t));
                        ok = true;
                    }
                }
            }
            if !ok {
                let sp = p.span();
                self.errs.push(mk(
                    "E054",
                    &sp,
                    "a parameter block that is not { `name example }",
                    "each parameter block holds a name and an example value that gives its type",
                    "a block like { `x 0^ }",
                    "write the parameter like { `x 0^ }",
                ));
                bad = true;
            }
        }
        if bad {
            return Vec::new();
        }

        let body = body_of(c);
        self.ever.insert(fname.clone());
        let mut inside = body;
        let mut gives: Option<Ty> = None;
        if limit.is_some() {
            gives = match (body.first(), body.get(1)) {
                (Some(Item::Data(db)), Some(Item::Cmd(g))) if g.name == "gives" => match &db.block {
                    Block::Atoms(a) if a.len() == 1 => example_ty_of(&a[0].atom).filter(|t| self.known(t)),
                    _ => None,
                },
                _ => None,
            };
            match &gives {
                Some(t) => {
                    inside = &body[2..];
                    self.funcs.insert(fname.clone(), FuncSig { params: ptys.clone(), out: t.clone() });
                }
                None => {
                    self.errs.push(mk(
                        "E072",
                        span,
                        "a function that may call itself without /gives\\ first",
                        "its result type must be known before it calls itself",
                        "{ 0^ } /gives\\ as the first line of the body",
                        "start the body with the result type, like { 0^ } /gives\\",
                    ));
                    return Vec::new();
                }
            }
        }
        let saved_names = std::mem::replace(&mut self.names, pmap);
        let saved_created = std::mem::replace(&mut self.created, vec![Vec::new()]);
        self.cur_fn = true;
        self.nested += 1;
        self.fn_out = None;
        let left = self.run_items(inside, false);
        self.nested -= 1;
        self.cur_fn = false;
        self.report_unused(&left);
        // names made inside the function are free again
        for n in self.created.iter().flatten() {
            self.ever.remove(n);
        }
        self.names = saved_names;
        self.created = saved_created;

        let out_ty = self.fn_out.take();
        let last_is_out = match body.last() {
            Some(Item::Cmd(cc)) => cc.name == "out",
            _ => false,
        };
        let out_count = body
            .iter()
            .filter(|i| match i {
                Item::Cmd(cc) => cc.name == "out",
                _ => false,
            })
            .count();
        if !last_is_out || out_count != 1 {
            self.errs.push(mk(
                "E055",
                span,
                "a function body that does not end with exactly one /out\\",
                "every function declares its result type at the end: { value } { 0^ } /out\\",
                "{ value } { example } /out\\ as the last line of the body",
                "end the body with the result and its type, like { 0^ } /out\\",
            ));
        }
        if let (Some(g), Some(o)) = (&gives, &out_ty) {
            if g != o {
                self.errs.push(mk(
                    "E056",
                    span,
                    &format!("/gives\\ says {} but the result is {}", g.name(), o.name()),
                    "the result must have the type announced with /gives\\",
                    "the same type at the start and the end",
                    "make both examples the same type",
                ));
            }
        }
        if let Some(o) = out_ty {
            self.funcs.insert(fname, FuncSig { params: ptys, out: o });
        }
        Vec::new()
    }

    fn exec_builtin(&mut self, c: &Command, pend: Vec<Pend>, allow_new: bool, span: &Span) -> Vec<Pend> {
        let name = c.name.as_str();
        match name {
            "print" => {
                if let Some(t) = self.one_ty(&pend[0], "/print\\") {
                    if holds_named(&t) {
                        self.shape_err(span, &format!("/print\\ was given {}", t.name()), "print its parts with /get:`field\\ or /match\\");
                    }
                }
                Vec::new()
            }
            "nl" => {
                match &pend[0] {
                    Pend::Atoms(a, _) if a.is_empty() => {}
                    other => {
                        let sp = other.span();
                        self.errs.push(mk(
                            "E031",
                            &sp,
                            "/nl\\ was given a block with something inside",
                            "a new line is written with an empty block: { } /nl\\",
                            "an empty block { }",
                            "write { } /nl\\",
                        ));
                    }
                }
                Vec::new()
            }
            "read" => {
                let t1 = self.one_ty(&pend[0], "/read\\");
                let t2 = self.one_ty(&pend[1], "/read\\");
                if let Some(t) = &t1 {
                    if *t != Ty::Text {
                        let sp = pend[0].span();
                        self.errs.push(mk(
                            "E032",
                            &sp,
                            &format!("the prompt is {}", t.name()),
                            "the first block of /read\\ is the prompt and must be a text",
                            "a text such as \"Age?\"",
                            "write the prompt as a text",
                        ));
                    }
                }
                if let Some(Ty::List(_)) = &t2 {
                    let sp = pend[1].span();
                    self.errs.push(mk(
                        "E032",
                        &sp,
                        "an example value that is a list",
                        "the second block of /read\\ is an example value of the type to read",
                        "an example like 0^, 0.0^^, \"\" or ?1",
                        "use a single value as the example",
                    ));
                    return vec![Pend::Val(None, span.clone())];
                }
                vec![Pend::Val(t2, span.clone())]
            }
            "+" | "-" | "*" | "%" => {
                let a = self.one_ty(&pend[0], name);
                let b = self.one_ty(&pend[1], name);
                let at = pend[1].span();
                let res = self.same_pair(&a, &b, &at, name);
                if let Some(t) = &res {
                    let ok = if name == "+" {
                        matches!(t, Ty::Int | Ty::Float | Ty::Text)
                    } else {
                        matches!(t, Ty::Int | Ty::Float)
                    };
                    if !ok {
                        self.errs.push(mk(
                            "E032",
                            span,
                            &format!("/{}\\ used on {}", name, t.name()),
                            "this operation only works on numbers (and + also joins texts)",
                            "two numbers",
                            "use numbers here",
                        ));
                        return vec![Pend::Val(None, span.clone())];
                    }
                }
                vec![Pend::Val(res, span.clone())]
            }
            "=" | ">>" | "<<" => {
                let a = self.one_ty(&pend[0], name);
                let b = self.one_ty(&pend[1], name);
                let at = pend[1].span();
                let res = self.same_pair(&a, &b, &at, name);
                if let Some(t) = &res {
                    let ok = if name == "=" {
                        !matches!(t, Ty::List(_) | Ty::Named(_))
                    } else {
                        matches!(t, Ty::Int | Ty::Float)
                    };
                    if !ok {
                        self.errs.push(mk(
                            "E032",
                            span,
                            &format!("/{}\\ used on {}", name, t.name()),
                            "this comparison does not work on this type",
                            "two numbers (or two texts / booleans for /=\\)",
                            "compare values of a supported type",
                        ));
                    }
                }
                vec![Pend::Val(Some(Ty::Bool), span.clone())]
            }
            "as:int" | "as:dec" | "as:text" => {
                let a = self.one_ty(&pend[0], name);
                let target = match name {
                    "as:int" => Ty::Int,
                    "as:dec" => Ty::Float,
                    _ => Ty::Text,
                };
                if let Some(src) = &a {
                    let ok = match src {
                        Ty::Int | Ty::Float | Ty::Text => true,
                        Ty::Bool => target == Ty::Text,
                        Ty::List(_) | Ty::Named(_) => false,
                    };
                    if !ok {
                        let sp = pend[0].span();
                        self.errs.push(mk(
                            "E057",
                            &sp,
                            &format!("{} cannot be turned into {}", src.name(), target.name()),
                            "numbers and texts can be converted into each other; a boolean can only become a text; a list cannot be converted",
                            "a number or a text (or ?1/?0 for /as:text\\)",
                            "convert a different value, or use /as:text\\ for a boolean",
                        ));
                    }
                }
                vec![Pend::Val(Some(target), span.clone())]
            }
            "len" => {
                let a = self.one_ty(&pend[0], "/len\\");
                if let Some(t) = &a {
                    if !matches!(t, Ty::Text | Ty::List(_)) {
                        let sp = pend[0].span();
                        self.errs.push(mk(
                            "E032",
                            &sp,
                            &format!("/len\\ was given {}", t.name()),
                            "/len\\ measures a text or a list",
                            "a text or a list",
                            "give /len\\ a text or a list",
                        ));
                    }
                }
                vec![Pend::Val(Some(Ty::Int), span.clone())]
            }
            "part" => {
                let a = self.one_ty(&pend[0], "/part\\");
                let _ = self.want(&pend[1], "/part\\", &Ty::Int);
                let _ = self.want(&pend[2], "/part\\", &Ty::Int);
                match a {
                    Some(t) => {
                        if matches!(t, Ty::Text | Ty::List(_)) {
                            vec![Pend::Val(Some(t), span.clone())]
                        } else {
                            let sp = pend[0].span();
                            self.errs.push(mk(
                                "E032",
                                &sp,
                                &format!("/part\\ was given {}", t.name()),
                                "/part\\ takes a part of a text or of a list",
                                "a text or a list first, then the start and the count",
                                "write { text } { start } { count } /part\\",
                            ));
                            vec![Pend::Val(None, span.clone())]
                        }
                    }
                    None => vec![Pend::Val(None, span.clone())],
                }
            }
            "has" => {
                let _ = self.want(&pend[0], "/has\\", &Ty::Text);
                let _ = self.want(&pend[1], "/has\\", &Ty::Text);
                vec![Pend::Val(Some(Ty::Bool), span.clone())]
            }
            "up" | "low" | "trim" => {
                let _ = self.want(&pend[0], name, &Ty::Text);
                vec![Pend::Val(Some(Ty::Text), span.clone())]
            }
            "split" => {
                let _ = self.want(&pend[0], "/split\\", &Ty::Text);
                let _ = self.want(&pend[1], "/split\\", &Ty::Text);
                vec![Pend::Val(Some(Ty::List(Box::new(Ty::Text))), span.clone())]
            }
            "join" => {
                let a = self.one_ty(&pend[0], "/join\\");
                match &a {
                    Some(Ty::List(inner)) if **inner == Ty::Text => {}
                    Some(t) => {
                        let sp = pend[0].span();
                        self.errs.push(mk(
                            "E032",
                            &sp,
                            &format!("/join\\ was given {}", t.name()),
                            "/join\\ glues a list of texts into one text",
                            "a list of texts",
                            "give /join\\ a list of texts, for example from /split\\",
                        ));
                    }
                    None => {}
                }
                let _ = self.want(&pend[1], "/join\\", &Ty::Text);
                vec![Pend::Val(Some(Ty::Text), span.clone())]
            }
            "add" => {
                let a = self.one_ty(&pend[0], "/add\\");
                let b = self.one_ty(&pend[1], "/add\\");
                match a {
                    Some(Ty::List(inner)) => {
                        if let Some(t) = &b {
                            if *inner != *t {
                                let sp = pend[1].span();
                                self.errs.push(mk(
                                    "E033",
                                    &sp,
                                    &format!("{} cannot be added to {}", t.name(), Ty::List(inner.clone()).name()),
                                    "every value in a list has the same type",
                                    &format!("a value of {}", inner.name()),
                                    "add a value of the list's type",
                                ));
                            }
                        }
                        vec![Pend::Val(Some(Ty::List(inner)), span.clone())]
                    }
                    Some(t) => {
                        let sp = pend[0].span();
                        self.errs.push(mk(
                            "E035",
                            &sp,
                            &format!("/add\\ was given {}", t.name()),
                            "the first block of /add\\ must be a list",
                            "a list",
                            "build a list first with /list\\",
                        ));
                        vec![Pend::Val(None, span.clone())]
                    }
                    None => vec![Pend::Val(None, span.clone())],
                }
            }
            "abs" => {
                let a = self.one_ty(&pend[0], "/abs\\");
                if let Some(t) = &a {
                    if !matches!(t, Ty::Int | Ty::Float) {
                        let sp = pend[0].span();
                        self.errs.push(mk(
                            "E032",
                            &sp,
                            &format!("/abs\\ was given {}", t.name()),
                            "/abs\\ works on numbers",
                            "a whole number or a decimal number",
                            "give /abs\\ a number",
                        ));
                        return vec![Pend::Val(None, span.clone())];
                    }
                }
                vec![Pend::Val(a, span.clone())]
            }
            "pow" | "min" | "max" => {
                let a = self.one_ty(&pend[0], name);
                let b = self.one_ty(&pend[1], name);
                let at = pend[1].span();
                let res = self.same_pair(&a, &b, &at, name);
                if let Some(t) = &res {
                    if !matches!(t, Ty::Int | Ty::Float) {
                        self.errs.push(mk(
                            "E032",
                            span,
                            &format!("/{}\\ used on {}", name, t.name()),
                            "this command works on numbers",
                            "two numbers of the same type",
                            "use numbers here",
                        ));
                        return vec![Pend::Val(None, span.clone())];
                    }
                }
                vec![Pend::Val(res, span.clone())]
            }
            "sqrt" => {
                let _ = self.want(&pend[0], "/sqrt\\", &Ty::Float);
                vec![Pend::Val(Some(Ty::Float), span.clone())]
            }
            "time.now" => {
                match &pend[0] {
                    Pend::Atoms(a, _) if a.is_empty() => {}
                    other => {
                        let sp = other.span();
                        self.errs.push(mk(
                            "E031",
                            &sp,
                            "/time.now\\ was given a block with something inside",
                            "the current time is asked with an empty block: { } /time.now\\",
                            "an empty block { }",
                            "write { } /time.now\\",
                        ));
                    }
                }
                vec![Pend::Val(Some(Ty::Int), span.clone())]
            }
            "time.sleep" => {
                let _ = self.want(&pend[0], "/time.sleep\\", &Ty::Int);
                Vec::new()
            }
            "random.int" => {
                let _ = self.want(&pend[0], "/random.int\\", &Ty::Int);
                let _ = self.want(&pend[1], "/random.int\\", &Ty::Int);
                vec![Pend::Val(Some(Ty::Int), span.clone())]
            }
            "file.read" => {
                let _ = self.want(&pend[0], "/file.read\\", &Ty::Text);
                vec![Pend::Val(Some(Ty::Text), span.clone())]
            }
            "file.write" => {
                let _ = self.want(&pend[0], "/file.write\\", &Ty::Text);
                let _ = self.want(&pend[1], "/file.write\\", &Ty::Text);
                Vec::new()
            }
            "range" => {
                let _ = self.want(&pend[0], "/range\\", &Ty::Int);
                let _ = self.want(&pend[1], "/range\\", &Ty::Int);
                vec![Pend::Val(Some(Ty::List(Box::new(Ty::Int))), span.clone())]
            }
            "!" => {
                let a = self.one_ty(&pend[0], "/!\\");
                if let Some(t) = a {
                    if t != Ty::Bool {
                        let sp = pend[0].span();
                        self.errs.push(mk(
                            "E034",
                            &sp,
                            &format!("/!\\ was given {}", t.name()),
                            "/!\\ flips a boolean: ?1 becomes ?0 and ?0 becomes ?1",
                            "a boolean (?1 or ?0)",
                            "give /!\\ a boolean",
                        ));
                    }
                }
                vec![Pend::Val(Some(Ty::Bool), span.clone())]
            }
            "list" => {
                let mut tys: Vec<Ty> = Vec::new();
                let mut ok = true;
                match &pend[0] {
                    Pend::Atoms(atoms, sp) => {
                        if atoms.is_empty() {
                            self.errs.push(mk(
                                "E020",
                                sp,
                                "an empty block given to /list\\",
                                "a list needs at least one value",
                                "one or more values",
                                "put values inside the block, like { 1^ 2^ 3^ } /list\\",
                            ));
                            ok = false;
                        }
                        for a in atoms {
                            match self.atom_ty(a) {
                                Some(t) => tys.push(t),
                                None => ok = false,
                            }
                        }
                    }
                    Pend::Val(t, _) => match t {
                        Some(t) => tys.push(t.clone()),
                        None => ok = false,
                    },
                }
                if !ok || tys.is_empty() {
                    return vec![Pend::Val(None, span.clone())];
                }
                let first = tys[0].clone();
                for t in &tys {
                    if *t != first {
                        let sp = pend[0].span();
                        self.errs.push(mk(
                            "E033",
                            &sp,
                            &format!("{} and {} are in the same list", first.name(), t.name()),
                            "every value in a list must have the same type",
                            "values of one type",
                            "make all values the same type",
                        ));
                        return vec![Pend::Val(None, span.clone())];
                    }
                }
                vec![Pend::Val(Some(Ty::List(Box::new(first))), span.clone())]
            }
            "at" => {
                let a = self.one_ty(&pend[0], "/at\\");
                let b = self.one_ty(&pend[1], "/at\\");
                if let Some(t) = &b {
                    if *t != Ty::Int {
                        let sp = pend[1].span();
                        self.errs.push(mk(
                            "E032",
                            &sp,
                            &format!("the position is {}", t.name()),
                            "the position in a list is a whole number, starting from 0",
                            "a whole number like 0^",
                            "use a whole number for the position",
                        ));
                    }
                }
                match a {
                    Some(Ty::List(inner)) => vec![Pend::Val(Some(*inner), span.clone())],
                    Some(t) => {
                        let sp = pend[0].span();
                        self.errs.push(mk(
                            "E035",
                            &sp,
                            &format!("/at\\ was given {}", t.name()),
                            "the first block of /at\\ must be a list",
                            "a list",
                            "build a list first with /list\\",
                        ));
                        vec![Pend::Val(None, span.clone())]
                    }
                    None => vec![Pend::Val(None, span.clone())],
                }
            }
            "drop" => {
                if self.nested > 0 {
                    self.errs.push(mk(
                        "E036",
                        span,
                        "/drop\\ used inside a body",
                        "names can only be dropped at the top level of the program",
                        "a top-level position",
                        "move /drop\\ to the top level",
                    ));
                    return Vec::new();
                }
                let mut target: Option<AtomInfo> = None;
                if let Pend::Atoms(atoms, _) = &pend[0] {
                    if atoms.len() == 1 && atoms[0].name.is_some() {
                        target = Some(atoms[0].clone());
                    }
                }
                match target {
                    Some(a) => {
                        if a.missing.is_some() {
                            let _ = self.atom_ty(&a);
                        } else if let Some(n) = &a.name {
                            self.names.remove(n);
                        }
                    }
                    None => {
                        let sp = pend[0].span();
                        self.errs.push(mk(
                            "E037",
                            &sp,
                            "/drop\\ was not given a name",
                            "/drop\\ removes a name, written like { `age } /drop\\",
                            "a block with exactly one name",
                            "write { `age } /drop\\",
                        ));
                    }
                }
                Vec::new()
            }
            "if" => {
                let t = self.one_ty(&pend[0], "/if\\");
                if let Some(t) = &t {
                    if *t != Ty::Bool {
                        let sp = pend[0].span();
                        self.errs.push(mk(
                            "E034",
                            &sp,
                            &format!("the condition is {}", t.name()),
                            "the condition of /if\\ must be a boolean",
                            "a boolean (?1 or ?0)",
                            "use a comparison such as />>\\ or /=\\ to make a boolean",
                        ));
                    }
                }
                self.created.push(Vec::new());
                self.nested += 1;
                let left = self.run_items(body_of(c), allow_new);
                self.nested -= 1;
                self.report_unused(&left);
                let made = self.created.pop().unwrap_or_default();
                for n in made {
                    self.names.remove(&n);
                    self.ever.remove(&n);
                }
                Vec::new()
            }
            "loop" => {
                let t0 = self.one_ty(&pend[0], "/loop\\");
                let t1 = self.one_ty(&pend[1], "/loop\\");
                if let Some(t) = &t0 {
                    if *t != Ty::Bool {
                        let sp = pend[0].span();
                        self.errs.push(mk(
                            "E034",
                            &sp,
                            &format!("the loop condition is {}", t.name()),
                            "the first block of /loop\\ is the condition and must be a boolean",
                            "a boolean (?1 or ?0)",
                            "use a boolean condition",
                        ));
                    }
                }
                if let Some(t) = &t1 {
                    if *t != Ty::Int {
                        let sp = pend[1].span();
                        self.errs.push(mk(
                            "E032",
                            &sp,
                            &format!("the maximum is {}", t.name()),
                            "the second block of /loop\\ is the maximum number of rounds, a whole number",
                            "a whole number like 100^",
                            "write the maximum as a whole number",
                        ));
                    }
                }
                self.nested += 1;
                let left = self.run_items(body_of(c), false);
                self.nested -= 1;
                self.report_unused(&left);
                Vec::new()
            }
            "out" => {
                if !self.cur_fn && self.fold_depth == 0 {
                    self.errs.push(mk(
                        "E052",
                        span,
                        "/out\\ used outside a function or a fold",
                        "/out\\ ends the body of a function or of a fold and gives its result",
                        "a function body or a fold body",
                        "use /out\\ only as the last line of a /def:`name\\ or /fold:`acc:`x\\ body",
                    ));
                    return Vec::new();
                }
                let a = self.one_ty(&pend[0], "/out\\");
                let b = self.example_ty(&pend[1], "/out\\");
                if let (Some(x), Some(y)) = (&a, &b) {
                    if x != y {
                        let sp = pend[1].span();
                        self.errs.push(mk(
                            "E056",
                            &sp,
                            &format!("the result is {} but {} was declared", x.name(), y.name()),
                            "the declared result type must match the value that is returned",
                            "a declared type equal to the result",
                            "change the example value so its type matches the result",
                        ));
                    }
                }
                let result = if b.is_some() { b } else { a };
                if self.fold_depth > 0 {
                    self.fold_out = result;
                } else {
                    self.fn_out = result;
                }
                Vec::new()
            }
            _ => vec![Pend::Val(None, span.clone())],
        }
    }
}
