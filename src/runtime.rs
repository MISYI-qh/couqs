// couqs interpreter: runs a program that already passed the checker.
//
// Data blocks are evaluated lazily, when a command consumes them. That is
// what lets /loop\ re-evaluate its condition block on every round.

use std::cell::RefCell;
use std::rc::Rc;
use crate::error::{mk, CqsError, Span};
use crate::parser::Command;
use std::io::{self, Write};

/// The items of a list. Whole numbers are packed, 8 bytes each.
enum Store {
    /// whole numbers from 0 to 255, one byte each
    Bytes(Vec<u8>),
    Ints(Vec<i64>),
    Other(Vec<Val>),
}

impl Store {
    fn new(v: Vec<Val>) -> Store {
        // starts in the smallest form and widens as items need it
        let mut s = Store::Bytes(Vec::with_capacity(v.len()));
        for item in v {
            s.push(item);
        }
        s
    }
    fn truncate(&mut self, n: usize) {
        match self {
            Store::Bytes(v) => v.truncate(n),
            Store::Ints(v) => v.truncate(n),
            Store::Other(v) => v.truncate(n),
        }
    }
    fn len(&self) -> usize {
        match self {
            Store::Bytes(v) => v.len(),
            Store::Ints(v) => v.len(),
            Store::Other(v) => v.len(),
        }
    }
    fn get(&self, i: usize) -> Val {
        match self {
            Store::Bytes(v) => Val::Int(v[i] as i64),
            Store::Ints(v) => Val::Int(v[i]),
            Store::Other(v) => v[i].clone(),
        }
    }
    fn push(&mut self, item: Val) {
        match (&mut *self, item) {
            (Store::Bytes(v), Val::Int(i)) if (0..256).contains(&i) => v.push(i as u8),
            (Store::Bytes(v), Val::Int(i)) => {
                let mut wide: Vec<i64> = v.iter().map(|&x| x as i64).collect();
                wide.push(i);
                *self = Store::Ints(wide);
            }
            (Store::Ints(v), Val::Int(i)) => v.push(i),
            (Store::Other(v), item) => v.push(item),
            // a list holds one type, so only an empty packed list gets here
            (_, item) => *self = Store::Other(vec![item]),
        }
    }
}

/// A list that shares its storage. Appending to the newest version of a list
/// reuses the storage, so building a list item by item does not copy it.
/// Values stay unchangeable: every version only sees its own first `len` items.
#[derive(Clone)]
pub struct List {
    buf: Rc<RefCell<Store>>,
    len: usize,
}

impl List {
    pub fn new(v: Vec<Val>) -> List {
        List { len: v.len(), buf: Rc::new(RefCell::new(Store::new(v))) }
    }
    pub fn ints(v: Vec<i64>) -> List {
        List { len: v.len(), buf: Rc::new(RefCell::new(if v.iter().all(|x| (0..256).contains(x)) { Store::Bytes(v.into_iter().map(|x| x as u8).collect()) } else { Store::Ints(v) })) }
    }
    pub fn len(&self) -> usize {
        self.len
    }
    pub fn get(&self, i: usize) -> Val {
        assert!(i < self.len, "list position out of range");
        self.buf.borrow().get(i)
    }
    pub fn to_vec(&self) -> Vec<Val> {
        (0..self.len).map(|i| self.get(i)).collect()
    }
    /// A whole number at `i`, read without building a value. None when the
    /// position is outside the list or the list holds something else.
    #[inline]
    pub fn int_at(&self, i: i64) -> Option<i64> {
        if i < 0 || i as usize >= self.len {
            return None;
        }
        match &*self.buf.borrow() {
            Store::Bytes(v) => Some(v[i as usize] as i64),
            Store::Ints(v) => Some(v[i as usize]),
            Store::Other(_) => None,
        }
    }
    /// The first `len` items, sharing the same storage.
    pub fn front(&self, len: usize) -> List {
        List { buf: self.buf.clone(), len: len.min(self.len) }
    }
    pub fn push(&self, item: Val) -> List {
        // nobody else holds this storage, so what lies past our end can go
        if Rc::strong_count(&self.buf) == 1 {
            self.buf.borrow_mut().truncate(self.len);
        }
        if self.buf.borrow().len() == self.len {
            self.buf.borrow_mut().push(item);
            return List { buf: self.buf.clone(), len: self.len + 1 };
        }
        let mut v = self.to_vec();
        v.push(item);
        List::new(v)
    }
}

impl PartialEq for List {
    fn eq(&self, other: &List) -> bool {
        self.len == other.len && (0..self.len).all(|i| self.get(i) == other.get(i))
    }
}

impl std::fmt::Debug for List {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        self.to_vec().fmt(f)
    }
}

/// A text that is shared, not copied, and remembers whether it is pure ASCII.
#[derive(Clone, PartialEq, Debug)]
pub struct Str(Rc<(String, bool)>);

impl From<String> for Str {
    fn from(s: String) -> Str {
        let ascii = s.is_ascii();
        Str(Rc::new((s, ascii)))
    }
}

impl std::ops::Deref for Str {
    type Target = str;
    fn deref(&self) -> &str {
        &(self.0).0
    }
}

impl std::fmt::Display for Str {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(self)
    }
}

impl Str {
    pub fn same_storage(&self, other: &Str) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }

    pub fn is_ascii_text(&self) -> bool {
        (self.0).1
    }

    pub fn count(&self) -> usize {
        if (self.0).1 { (self.0).0.len() } else { self.chars().count() }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    Int(i64),
    Float(f64),
    Text(Str),
    Bool(bool),
    List(List),
    /// a value of a shape: its parts in declared order
    Record(Rc<Vec<Val>>),
    /// a value of kinds: which kind, and what it holds
    Variant(usize, Rc<Val>),
}

impl Val {
    pub fn show(&self) -> String {
        match self {
            Val::Int(v) => v.to_string(),
            Val::Float(v) => format!("{:?}", v),
            Val::Text(s) => s.to_string(),
            Val::Bool(b) => {
                if *b {
                    "?1".to_string()
                } else {
                    "?0".to_string()
                }
            }
            Val::List(items) => {
                let parts: Vec<String> = items.to_vec().iter().map(|x| x.show()).collect();
                format!("[{}]", parts.join(" "))
            }
            // the checker does not let shapes or kinds be printed
            Val::Record(_) | Val::Variant(_, _) => String::new(),
        }
    }
}

pub enum RPend {
    Val(Val),
}

pub struct Runtime {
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
        (Val::Text(x), Val::Text(y)) => Ok(Val::Text(format!("{}{}", x, y).into())),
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

impl Runtime {
    pub fn new() -> Runtime {
        Runtime { rng: seed_rng() }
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

    /// Runs one built-in command on the values of its data blocks.
    pub fn builtin(&mut self, c: &Command, args: Vec<Vec<Val>>) -> Result<Option<Val>, CqsError> {
        let name = c.name.as_str();
        let out: Vec<RPend> = match name {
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
                    _ => Val::Text(line.into()),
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
                vec![RPend::Val(Val::Text(v.show().into()))]
            }
            "len" => {
                let n = match one(&args[0]) {
                    Val::Text(t) => t.count() as i64,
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
                        let size = t.count() as i64;
                        if !range_ok(start, count, size) {
                            return Err(part_error(&c.span, start, count, size, "text"));
                        }
                        let (a, n) = (start as usize, count as usize);
                        // ASCII: every character is one byte, so jump straight there
                        let s: String = if t.len() == size as usize { t[a..a + n].to_string() } else { t.chars().skip(a).take(n).collect() };
                        vec![RPend::Val(Val::Text(s.into()))]
                    }
                    Val::List(v) => {
                        let size = v.len() as i64;
                        if !range_ok(start, count, size) {
                            return Err(part_error(&c.span, start, count, size, "list"));
                        }
                        let out = v.to_vec()[start as usize..(start + count) as usize].to_vec();
                        vec![RPend::Val(Val::List(List::new(out)))]
                    }
                    _ => {
                        return Err(rt("E906", &c.span, "internal type error", "the checker let a wrong type through", "report this as a bug"));
                    }
                }
            }
            "has" => {
                let r = match (one(&args[0]), one(&args[1])) {
                    (Val::Text(h), Val::Text(n)) => h.contains(&*n),
                    _ => false,
                };
                vec![RPend::Val(Val::Bool(r))]
            }
            "up" | "low" | "trim" => {
                let t = match one(&args[0]) { Val::Text(t) => t, _ => String::new().into() };
                let r = match name {
                    "up" => t.to_uppercase(),
                    "low" => t.to_lowercase(),
                    _ => t.trim().to_string(),
                };
                vec![RPend::Val(Val::Text(r.into()))]
            }
            "split" => {
                let (t, sep) = match (one(&args[0]), one(&args[1])) {
                    (Val::Text(t), Val::Text(s)) => (t, s),
                    _ => (String::new().into(), String::new().into()),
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
                let items: Vec<Val> = t.split(&*sep).map(|p| Val::Text(p.to_string().into())).collect();
                vec![RPend::Val(Val::List(List::new(items)))]
            }
            "join" => {
                let (items, sep) = match (one(&args[0]), one(&args[1])) {
                    (Val::List(v), Val::Text(s)) => (v, s),
                    _ => (List::new(Vec::new()), String::new().into()),
                };
                let parts: Vec<String> = items.to_vec().iter().map(|x| x.show()).collect();
                vec![RPend::Val(Val::Text(parts.join(&sep).into()))]
            }
            "add" => {
                let v = match one(&args[0]) { Val::List(v) => v, _ => List::new(Vec::new()) };
                vec![RPend::Val(Val::List(v.push(one(&args[1]))))]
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
                match std::fs::read_to_string(&*path) {
                    Ok(t) => vec![RPend::Val(Val::Text(t.into()))],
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
                if let Err(e) = std::fs::write(&*path, &*text) {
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
                vec![RPend::Val(Val::List(List::new(v)))]
            }
            "!" => {
                let b = matches!(one(&args[0]), Val::Bool(true));
                vec![RPend::Val(Val::Bool(!b))]
            }
            "list" => vec![RPend::Val(Val::List(List::new(args[0].clone())))],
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
                        vec![RPend::Val(v.get(ix as usize))]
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
            _ => {
                return Err(rt("E907", &c.span, "an unknown command at runtime", "the checker let an unknown command through", "report this as a bug"));
            }
        };
        Ok(out.into_iter().next().map(|RPend::Val(v)| v))
    }
}
