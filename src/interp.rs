// couqs interpreter: runs a program that already passed the checker.
//
// Data blocks are evaluated lazily, when a command consumes them. That is
// what lets /loop\ re-evaluate its condition block on every round.

use crate::error::{mk, CqsError, Span};
use crate::parser::{Atom, Block, Command, DataBlock, Item};
use std::collections::{HashMap, HashSet};
use std::io::{self, Write};

#[derive(Clone, Debug)]
pub enum Val {
    Int(i64),
    Float(f64),
    Text(String),
    Bool(bool),
    List(Vec<Val>),
}

impl Val {
    fn show(&self) -> String {
        match self {
            Val::Int(v) => v.to_string(),
            Val::Float(v) => format!("{:?}", v),
            Val::Text(s) => s.clone(),
            Val::Bool(b) => {
                if *b {
                    "?1".to_string()
                } else {
                    "?0".to_string()
                }
            }
            Val::List(items) => {
                let parts: Vec<String> = items.iter().map(|x| x.show()).collect();
                format!("[{}]", parts.join(" "))
            }
        }
    }
}

enum RPend<'a> {
    Blk(&'a DataBlock),
    Val(Val),
}

struct FuncDef<'a> {
    params: Vec<String>,
    body: &'a [Item],
}

struct Interp<'a> {
    env: HashMap<String, Val>,
    funcs: HashMap<String, FuncDef<'a>>,
    ret: Option<Val>,
    rng: u64,
}

fn rt(code: &str, span: &Span, wrong: &str, why: &str, fix: &str) -> CqsError {
    mk(code, span, wrong, why, "a valid value", fix)
}

fn one(v: &[Val]) -> Val {
    match v.get(0) {
        Some(x) => x.clone(),
        None => Val::Int(0),
    }
}

fn body_of(c: &Command) -> &[Item] {
    match &c.body {
        Some(b) => b.as_slice(),
        None => &[],
    }
}



fn seed_rng() -> u64 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9E37_79B9_7F4A_7C15);
    let seed = nanos ^ ((std::process::id() as u64) << 32) ^ 0x9E37_79B9_7F4A_7C15;
    if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed }
}

fn internal(span: &Span) -> CqsError {
    rt("E906", span, "internal type error", "the checker let a wrong type through", "report this as a bug")
}

fn range_ok(start: i64, count: i64, size: i64) -> bool {
    start >= 0 && count >= 0 && start.checked_add(count).map_or(false, |end| end <= size)
}

fn part_error(span: &Span, start: i64, count: i64, size: i64, what: &str) -> CqsError {
    rt(
        "E902",
        span,
        &format!("part {} + {} is outside the {} (size {})", start, count, what, size),
        "/part\\ needs a start of at least 0 and a start plus count that fits inside",
        "use a start and a count that stay inside",
    )
}

fn arith(op: &str, a: Val, b: Val, span: &Span) -> Result<Val, CqsError> {
    let overflow = || {
        rt(
            "E903",
            span,
            "number overflow",
            "the result does not fit in the number type",
            "use smaller numbers",
        )
    };
    let div_zero = || {
        rt(
            "E904",
            span,
            "division by zero",
            "dividing by 0 has no result",
            "use a divisor other than 0",
        )
    };
    match (a, b) {
        (Val::Int(x), Val::Int(y)) => {
            let r = match op {
                "+" => x.checked_add(y),
                "-" => x.checked_sub(y),
                "*" => x.checked_mul(y),
                _ => {
                    if y == 0 {
                        return Err(div_zero());
                    }
                    x.checked_div(y)
                }
            };
            match r {
                Some(v) => Ok(Val::Int(v)),
                None => Err(overflow()),
            }
        }
        (Val::Float(x), Val::Float(y)) => {
            let r = match op {
                "+" => x + y,
                "-" => x - y,
                "*" => x * y,
                _ => {
                    if y == 0.0 {
                        return Err(div_zero());
                    }
                    x / y
                }
            };
            Ok(Val::Float(r))
        }
        (Val::Text(x), Val::Text(y)) => Ok(Val::Text(format!("{}{}", x, y))),
        _ => Err(rt(
            "E906",
            span,
            "internal type error",
            "the checker let a wrong type through",
            "report this as a bug",
        )),
    }
}

fn compare(op: &str, a: Val, b: Val) -> bool {
    match (a, b) {
        (Val::Int(x), Val::Int(y)) => match op {
            ">>" => x > y,
            "<<" => x < y,
            _ => x == y,
        },
        (Val::Float(x), Val::Float(y)) => match op {
            ">>" => x > y,
            "<<" => x < y,
            _ => x == y,
        },
        (Val::Text(x), Val::Text(y)) => op == "=" && x == y,
        (Val::Bool(x), Val::Bool(y)) => op == "=" && x == y,
        _ => false,
    }
}

impl<'a> Interp<'a> {
    fn new() -> Interp<'a> {
        Interp {
            env: HashMap::new(),
            funcs: HashMap::new(),
            ret: None,
            rng: seed_rng(),
        }
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        x.wrapping_mul(0x2545F4914F6CDD1D)
    }

    fn random_between(&mut self, lo: i64, hi: i64) -> i64 {
        let span = (hi as i128 - lo as i128 + 1) as u128;
        let r = (self.next_u64() as u128) % span;
        (lo as i128 + r as i128) as i64
    }

    fn eval(&mut self, p: &RPend<'a>) -> Result<Vec<Val>, CqsError> {
        match p {
            RPend::Val(v) => Ok(vec![v.clone()]),
            RPend::Blk(db) => {
                let d: &'a DataBlock = *db;
                self.eval_block(d)
            }
        }
    }

    fn eval_block(&mut self, db: &'a DataBlock) -> Result<Vec<Val>, CqsError> {
        match &db.block {
            Block::Atoms(atoms) => {
                let mut out: Vec<Val> = Vec::new();
                for a in atoms {
                    match &a.atom {
                        Atom::Int(v) => out.push(Val::Int(*v)),
                        Atom::Float(v) => out.push(Val::Float(*v)),
                        Atom::Bool(v) => out.push(Val::Bool(*v)),
                        Atom::Text(s) => out.push(Val::Text(s.clone())),
                        Atom::ListEx(_) => out.push(Val::List(Vec::new())),
                        Atom::Name(n) => {
                            if let Some(v) = self.env.get(n) {
                                out.push(v.clone());
                            }
                        }
                    }
                }
                Ok(out)
            }
            Block::Chain(items) => {
                let left = self.run_items(items)?;
                match left.get(0) {
                    Some(p) => self.eval(p),
                    None => Ok(Vec::new()),
                }
            }
        }
    }

    fn run_items(&mut self, items: &'a [Item]) -> Result<Vec<RPend<'a>>, CqsError> {
        let mut pend: Vec<RPend<'a>> = Vec::new();
        for it in items {
            match it {
                Item::Data(db) => pend.push(RPend::Blk(db)),
                Item::Cmd(c) => {
                    pend = self.exec(c, pend)?;
                }
            }
        }
        Ok(pend)
    }

    fn exec(&mut self, c: &'a Command, pend: Vec<RPend<'a>>) -> Result<Vec<RPend<'a>>, CqsError> {
        let name = c.name.as_str();

        if name == "loop" {
            return self.exec_loop(c, pend);
        }
        if name.starts_with("def:") {
            return self.exec_def(c, pend);
        }
        if name.starts_with("fold:") {
            return self.exec_fold(c, pend);
        }
        if name.starts_with("repeat:") || name.starts_with("each:") {
            return self.exec_counted(c, pend);
        }
        if name == "drop" {
            if let Some(RPend::Blk(db)) = pend.get(0) {
                if let Block::Atoms(atoms) = &db.block {
                    for a in atoms {
                        if let Atom::Name(n) = &a.atom {
                            self.env.remove(n);
                        }
                    }
                }
            }
            return Ok(Vec::new());
        }

        let mut args: Vec<Vec<Val>> = Vec::new();
        for p in &pend {
            let v = self.eval(p)?;
            args.push(v);
        }

        let out: Vec<RPend<'a>> = match name {
            "print" => {
                print!("{}", one(&args[0]).show());
                let _ = io::stdout().flush();
                Vec::new()
            }
            "nl" => {
                println!();
                Vec::new()
            }
            "read" => {
                let prompt = one(&args[0]).show();
                print!("{}", prompt);
                let _ = io::stdout().flush();
                let mut line = String::new();
                if io::stdin().read_line(&mut line).is_err() {
                    return Err(rt(
                        "E905",
                        &c.span,
                        "the input could not be read",
                        "the input stream failed",
                        "run the program again",
                    ));
                }
                let line = line
                    .trim_end_matches(|ch: char| ch == '\n' || ch == '\r')
                    .to_string();
                let example = one(&args[1]);
                let v = match example {
                    Val::Int(_) => match line.trim().parse::<i64>() {
                        Ok(x) => Val::Int(x),
                        Err(_) => {
                            return Err(rt(
                                "E901",
                                &c.span,
                                &format!("the input \"{}\" is not a whole number", line),
                                "/read\\ reads the same type as its second block (a whole number here)",
                                "type a whole number like 5",
                            ));
                        }
                    },
                    Val::Float(_) => match line.trim().parse::<f64>() {
                        Ok(x) => Val::Float(x),
                        Err(_) => {
                            return Err(rt(
                                "E901",
                                &c.span,
                                &format!("the input \"{}\" is not a decimal number", line),
                                "/read\\ reads the same type as its second block (a decimal number here)",
                                "type a decimal number like 5.5",
                            ));
                        }
                    },
                    Val::Bool(_) => match line.trim() {
                        "?1" => Val::Bool(true),
                        "?0" => Val::Bool(false),
                        _ => {
                            return Err(rt(
                                "E901",
                                &c.span,
                                &format!("the input \"{}\" is not ?1 or ?0", line),
                                "/read\\ reads the same type as its second block (a boolean here)",
                                "type ?1 or ?0",
                            ));
                        }
                    },
                    _ => Val::Text(line),
                };
                vec![RPend::Val(v)]
            }
            "+" | "-" | "*" | "%" => {
                let r = arith(name, one(&args[0]), one(&args[1]), &c.span)?;
                vec![RPend::Val(r)]
            }
            "=" | ">>" | "<<" => {
                let r = compare(name, one(&args[0]), one(&args[1]));
                vec![RPend::Val(Val::Bool(r))]
            }
            "as:int" => {
                let v = match one(&args[0]) {
                    Val::Int(x) => Val::Int(x),
                    Val::Float(f) => {
                        if !f.is_finite() || f.abs() >= 9.2e18 {
                            return Err(rt(
                                "E903",
                                &c.span,
                                "number overflow",
                                "the decimal does not fit in a whole number",
                                "use a smaller decimal",
                            ));
                        }
                        Val::Int(f.trunc() as i64)
                    }
                    Val::Text(t) => match t.trim().parse::<i64>() {
                        Ok(x) => Val::Int(x),
                        Err(_) => {
                            return Err(rt(
                                "E908",
                                &c.span,
                                &format!("the text \"{}\" is not a whole number", t),
                                "/as:int\\ turns a text into a whole number only when the text is one",
                                "use a text such as \"42\"",
                            ));
                        }
                    },
                    _ => {
                        return Err(rt("E906", &c.span, "internal type error", "the checker let a wrong type through", "report this as a bug"));
                    }
                };
                vec![RPend::Val(v)]
            }
            "as:dec" => {
                let v = match one(&args[0]) {
                    Val::Int(x) => Val::Float(x as f64),
                    Val::Float(f) => Val::Float(f),
                    Val::Text(t) => match t.trim().parse::<f64>() {
                        Ok(x) if x.is_finite() => Val::Float(x),
                        _ => {
                            return Err(rt(
                                "E908",
                                &c.span,
                                &format!("the text \"{}\" is not a decimal number", t),
                                "/as:dec\\ turns a text into a decimal number only when the text is one",
                                "use a text such as \"3.5\"",
                            ));
                        }
                    },
                    _ => {
                        return Err(rt("E906", &c.span, "internal type error", "the checker let a wrong type through", "report this as a bug"));
                    }
                };
                vec![RPend::Val(v)]
            }
            "as:text" => {
                let v = one(&args[0]);
                vec![RPend::Val(Val::Text(v.show()))]
            }
            "len" => {
                let n = match one(&args[0]) {
                    Val::Text(t) => t.chars().count() as i64,
                    Val::List(v) => v.len() as i64,
                    _ => {
                        return Err(rt("E906", &c.span, "internal type error", "the checker let a wrong type through", "report this as a bug"));
                    }
                };
                vec![RPend::Val(Val::Int(n))]
            }
            "part" => {
                let start = match one(&args[1]) { Val::Int(x) => x, _ => 0 };
                let count = match one(&args[2]) { Val::Int(x) => x, _ => 0 };
                match one(&args[0]) {
                    Val::Text(t) => {
                        let size = t.chars().count() as i64;
                        if !range_ok(start, count, size) {
                            return Err(part_error(&c.span, start, count, size, "text"));
                        }
                        let s: String = t.chars().skip(start as usize).take(count as usize).collect();
                        vec![RPend::Val(Val::Text(s))]
                    }
                    Val::List(v) => {
                        let size = v.len() as i64;
                        if !range_ok(start, count, size) {
                            return Err(part_error(&c.span, start, count, size, "list"));
                        }
                        let out = v[start as usize..(start + count) as usize].to_vec();
                        vec![RPend::Val(Val::List(out))]
                    }
                    _ => {
                        return Err(rt("E906", &c.span, "internal type error", "the checker let a wrong type through", "report this as a bug"));
                    }
                }
            }
            "has" => {
                let r = match (one(&args[0]), one(&args[1])) {
                    (Val::Text(h), Val::Text(n)) => h.contains(n.as_str()),
                    _ => false,
                };
                vec![RPend::Val(Val::Bool(r))]
            }
            "up" | "low" | "trim" => {
                let t = match one(&args[0]) { Val::Text(t) => t, _ => String::new() };
                let r = match name {
                    "up" => t.to_uppercase(),
                    "low" => t.to_lowercase(),
                    _ => t.trim().to_string(),
                };
                vec![RPend::Val(Val::Text(r))]
            }
            "split" => {
                let (t, sep) = match (one(&args[0]), one(&args[1])) {
                    (Val::Text(t), Val::Text(s)) => (t, s),
                    _ => (String::new(), String::new()),
                };
                if sep.is_empty() {
                    return Err(rt(
                        "E909",
                        &c.span,
                        "an empty separator",
                        "/split\\ needs a separator to cut the text at",
                        "use a separator such as \",\"",
                    ));
                }
                let items: Vec<Val> = t.split(sep.as_str()).map(|p| Val::Text(p.to_string())).collect();
                vec![RPend::Val(Val::List(items))]
            }
            "join" => {
                let (items, sep) = match (one(&args[0]), one(&args[1])) {
                    (Val::List(v), Val::Text(s)) => (v, s),
                    _ => (Vec::new(), String::new()),
                };
                let parts: Vec<String> = items.iter().map(|x| x.show()).collect();
                vec![RPend::Val(Val::Text(parts.join(sep.as_str())))]
            }
            "add" => {
                let mut v = match one(&args[0]) { Val::List(v) => v, _ => Vec::new() };
                v.push(one(&args[1]));
                vec![RPend::Val(Val::List(v))]
            }
            "abs" => {
                let v = match one(&args[0]) {
                    Val::Int(x) => match x.checked_abs() {
                        Some(y) => Val::Int(y),
                        None => return Err(rt("E903", &c.span, "number overflow", "the absolute value does not fit in the number type", "use a smaller number")),
                    },
                    Val::Float(f) => Val::Float(f.abs()),
                    _ => return Err(internal(&c.span)),
                };
                vec![RPend::Val(v)]
            }
            "pow" => {
                let v = match (one(&args[0]), one(&args[1])) {
                    (Val::Int(b), Val::Int(e)) => {
                        if e < 0 {
                            return Err(rt("E912", &c.span, "a negative exponent", "/pow\\ on whole numbers needs an exponent of 0 or more (use decimals for fractions)", "use an exponent of 0 or more"));
                        }
                        let r = u32::try_from(e).ok().and_then(|ex| b.checked_pow(ex));
                        match r {
                            Some(x) => Val::Int(x),
                            None => return Err(rt("E903", &c.span, "number overflow", "the result does not fit in the number type", "use smaller numbers")),
                        }
                    }
                    (Val::Float(b), Val::Float(e)) => {
                        let r = b.powf(e);
                        if !r.is_finite() {
                            return Err(rt("E903", &c.span, "the result is not a usable number", "the power is too big or not defined", "use other numbers"));
                        }
                        Val::Float(r)
                    }
                    _ => return Err(internal(&c.span)),
                };
                vec![RPend::Val(v)]
            }
            "sqrt" => {
                let v = match one(&args[0]) {
                    Val::Float(f) => {
                        if f < 0.0 {
                            return Err(rt("E910", &c.span, "the square root of a negative number", "a negative number has no real square root", "use a number of 0 or more"));
                        }
                        Val::Float(f.sqrt())
                    }
                    _ => return Err(internal(&c.span)),
                };
                vec![RPend::Val(v)]
            }
            "min" | "max" => {
                let v = match (one(&args[0]), one(&args[1])) {
                    (Val::Int(a), Val::Int(b)) => Val::Int(if name == "min" { a.min(b) } else { a.max(b) }),
                    (Val::Float(a), Val::Float(b)) => Val::Float(if name == "min" { a.min(b) } else { a.max(b) }),
                    _ => return Err(internal(&c.span)),
                };
                vec![RPend::Val(v)]
            }
            "time.now" => {
                let secs = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs() as i64)
                    .unwrap_or(0);
                vec![RPend::Val(Val::Int(secs))]
            }
            "time.sleep" => {
                let ms = match one(&args[0]) { Val::Int(x) => x, _ => 0 };
                if ms < 0 {
                    return Err(rt("E913", &c.span, "a negative sleep time", "the time to wait is counted in milliseconds and cannot be negative", "use 0 or more"));
                }
                let _ = io::stdout().flush();
                std::thread::sleep(std::time::Duration::from_millis(ms as u64));
                Vec::new()
            }
            "random.int" => {
                let (lo, hi) = match (one(&args[0]), one(&args[1])) {
                    (Val::Int(a), Val::Int(b)) => (a, b),
                    _ => return Err(internal(&c.span)),
                };
                if lo > hi {
                    return Err(rt("E914", &c.span, &format!("the range {} to {} is empty", lo, hi), "the first number of /random.int\\ must not be bigger than the second", "write the smaller number first"));
                }
                let n = self.random_between(lo, hi);
                vec![RPend::Val(Val::Int(n))]
            }
            "file.read" => {
                let path = match one(&args[0]) { Val::Text(t) => t, _ => return Err(internal(&c.span)) };
                match std::fs::read_to_string(&path) {
                    Ok(t) => vec![RPend::Val(Val::Text(t))],
                    Err(e) => {
                        return Err(rt("E911", &c.span, &format!("cannot read the file \"{}\"", path), &format!("the system says: {}", e), "check the path and the permissions"));
                    }
                }
            }
            "file.write" => {
                let (path, text) = match (one(&args[0]), one(&args[1])) {
                    (Val::Text(p), Val::Text(t)) => (p, t),
                    _ => return Err(internal(&c.span)),
                };
                if let Err(e) = std::fs::write(&path, text) {
                    return Err(rt("E911", &c.span, &format!("cannot write the file \"{}\"", path), &format!("the system says: {}", e), "check the path and the permissions"));
                }
                Vec::new()
            }
            "range" => {
                let (a, b) = match (one(&args[0]), one(&args[1])) {
                    (Val::Int(a), Val::Int(b)) => (a, b),
                    _ => return Err(internal(&c.span)),
                };
                let size = if a <= b { b as i128 - a as i128 + 1 } else { 0 };
                if size > 10_000_000 {
                    return Err(rt("E916", &c.span, &format!("a range of {} numbers is too big", size), "a range is built in memory, and couqs allows at most 10 million numbers", "use a smaller range"));
                }
                let v: Vec<Val> = if a <= b { (a..=b).map(Val::Int).collect() } else { Vec::new() };
                vec![RPend::Val(Val::List(v))]
            }
            "!" => {
                let b = matches!(one(&args[0]), Val::Bool(true));
                vec![RPend::Val(Val::Bool(!b))]
            }
            "list" => vec![RPend::Val(Val::List(args[0].clone()))],
            "at" => {
                let l = one(&args[0]);
                let i = one(&args[1]);
                match (l, i) {
                    (Val::List(v), Val::Int(ix)) => {
                        if ix < 0 || (ix as usize) >= v.len() {
                            return Err(rt(
                                "E902",
                                &c.span,
                                &format!("position {} is outside the list (size {})", ix, v.len()),
                                "list positions start at 0 and must be smaller than the list size",
                                "use a position from 0 up to size minus 1",
                            ));
                        }
                        vec![RPend::Val(v[ix as usize].clone())]
                    }
                    _ => {
                        return Err(rt(
                            "E906",
                            &c.span,
                            "internal type error",
                            "the checker let a wrong type through",
                            "report this as a bug",
                        ));
                    }
                }
            }
            "if" => {
                let cond = matches!(one(&args[0]), Val::Bool(true));
                if cond {
                    let before: HashSet<String> = self.env.keys().cloned().collect();
                    self.run_items(body_of(c))?;
                    self.env.retain(|k, _| before.contains(k));
                }
                Vec::new()
            }
            "out" => {
                self.ret = Some(one(&args[0]));
                Vec::new()
            }
            n if n.starts_with('`') && n.ends_with("<-") => {
                let base = n[..n.len() - 2].to_string();
                self.env.insert(base, one(&args[0]));
                Vec::new()
            }
            n if n.starts_with('`') => {
                let (params, body) = match self.funcs.get(n) {
                    Some(f) => (f.params.clone(), f.body),
                    None => {
                        return Err(rt(
                            "E907",
                            &c.span,
                            "an unknown function at runtime",
                            "the checker let an undefined function through",
                            "report this as a bug",
                        ));
                    }
                };
                let mut local: HashMap<String, Val> = HashMap::new();
                for (i, p) in params.iter().enumerate() {
                    local.insert(p.clone(), one(&args[i]));
                }
                let saved = std::mem::replace(&mut self.env, local);
                self.ret = None;
                let r = self.run_items(body);
                self.env = saved;
                r?;
                let v = match self.ret.take() {
                    Some(v) => v,
                    None => Val::Int(0),
                };
                vec![RPend::Val(v)]
            }
            _ => {
                return Err(rt(
                    "E907",
                    &c.span,
                    "an unknown command at runtime",
                    "the checker let an unknown command through",
                    "report this as a bug",
                ));
            }
        };
        Ok(out)
    }

    fn exec_def(&mut self, c: &'a Command, pend: Vec<RPend<'a>>) -> Result<Vec<RPend<'a>>, CqsError> {
        let fname = c.name[4..].to_string();
        let mut params: Vec<String> = Vec::new();
        for p in &pend {
            if let RPend::Blk(db) = p {
                if let Block::Atoms(atoms) = &db.block {
                    if let Some(first) = atoms.get(0) {
                        if let Atom::Name(n) = &first.atom {
                            params.push(n.clone());
                        }
                    }
                }
            }
        }
        self.funcs.insert(fname, FuncDef { params, body: body_of(c) });
        Ok(Vec::new())
    }



    fn exec_fold(&mut self, c: &'a Command, pend: Vec<RPend<'a>>) -> Result<Vec<RPend<'a>>, CqsError> {
        let parts: Vec<String> = c.name[5..].split(':').map(|s| s.to_string()).collect();
        let list_vals = self.eval(&pend[0])?;
        let items = match one(&list_vals) {
            Val::List(v) => v,
            _ => Vec::new(),
        };
        let start = self.eval(&pend[1])?;
        let mut acc = one(&start);
        let body = body_of(c);
        for item in items {
            self.env.insert(parts[0].clone(), acc.clone());
            self.env.insert(parts[1].clone(), item);
            self.ret = None;
            self.run_items(body)?;
            if let Some(v) = self.ret.take() {
                acc = v;
            }
        }
        self.env.remove(&parts[0]);
        self.env.remove(&parts[1]);
        Ok(vec![RPend::Val(acc)])
    }

    fn exec_counted(&mut self, c: &'a Command, pend: Vec<RPend<'a>>) -> Result<Vec<RPend<'a>>, CqsError> {
        let repeat = c.name.starts_with("repeat:");
        let var = if repeat { c.name[7..].to_string() } else { c.name[5..].to_string() };
        let vals = self.eval(&pend[0])?;
        let body = body_of(c);
        match one(&vals) {
            Val::Int(n) if repeat => {
                let mut i: i64 = 0;
                while i < n {
                    self.env.insert(var.clone(), Val::Int(i));
                    self.run_items(body)?;
                    i += 1;
                }
            }
            Val::List(items) if !repeat => {
                for item in items {
                    self.env.insert(var.clone(), item);
                    self.run_items(body)?;
                }
            }
            _ => {}
        }
        self.env.remove(&var);
        Ok(Vec::new())
    }

    fn exec_loop(&mut self, c: &'a Command, pend: Vec<RPend<'a>>) -> Result<Vec<RPend<'a>>, CqsError> {
        let maxv = self.eval(&pend[1])?;
        let max = match one(&maxv) {
            Val::Int(m) => m,
            _ => 0,
        };
        let body = body_of(c);
        let mut count: i64 = 0;
        while count < max {
            let cv = self.eval(&pend[0])?;
            if !matches!(one(&cv), Val::Bool(true)) {
                break;
            }
            self.run_items(body)?;
            count += 1;
        }
        Ok(Vec::new())
    }
}

pub fn run(items: &[Item]) -> Result<(), CqsError> {
    let mut it = Interp::new();
    it.run_items(items)?;
    let _ = io::stdout().flush();
    Ok(())
}
