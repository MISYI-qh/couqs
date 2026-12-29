// couqs compiler: turns a checked program into machine code (Cranelift).
//
// Numbers and booleans live in machine registers. Texts and lists live in a
// table (the generated code passes their positions around) and the commands on
// them call into the run-time library.

use crate::error::{mk, render, CqsError, Span};
use crate::parser::{Atom, Block, Command, DataBlock, Item};
use crate::runtime::{List, Runtime, Val};
use cranelift_codegen::ir::condcodes::{FloatCC, IntCC};
use cranelift_codegen::ir::{self, types, AbiParam, InstBuilder, Value};
use cranelift_codegen::settings::{self, Configurable};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
use cranelift_jit::{JITBuilder, JITModule};
use cranelift_module::{FuncId, Linkage, Module};
use std::cell::RefCell;
use std::sync::atomic::{AtomicI64, Ordering};
use std::collections::HashMap;
use std::io::Write;

#[derive(Debug)]
pub enum JitError {
    Unsupported(String),
    Internal(String),
}

type R<X> = Result<X, JitError>;

fn unsup<X>(why: &str) -> R<X> {
    Err(JitError::Unsupported(why.to_string()))
}

// ------------------------------------------------------------------
// run-time support called from the generated code
// ------------------------------------------------------------------

thread_local! {
    static OUT: RefCell<Vec<u8>> = RefCell::new(Vec::new());
    static CAPTURE: RefCell<bool> = RefCell::new(false);
    static SRC: RefCell<Option<(String, Vec<String>)>> = RefCell::new(None);
}

fn emit(bytes: &[u8]) {
    let capture = CAPTURE.with(|c| *c.borrow());
    OUT.with(|o| {
        let mut o = o.borrow_mut();
        o.extend_from_slice(bytes);
        if !capture && o.len() > 16 * 1024 {
            let so = std::io::stdout();
            let mut so = so.lock();
            let _ = so.write_all(&o);
            o.clear();
        }
    });
}

fn flush_out() {
    if CAPTURE.with(|c| *c.borrow()) {
        return;
    }
    OUT.with(|o| {
        let mut o = o.borrow_mut();
        let so = std::io::stdout();
        let mut so = so.lock();
        let _ = so.write_all(&o);
        let _ = so.flush();
        o.clear();
    });
}

extern "C" fn rt_print_int(v: i64) {
    emit(v.to_string().as_bytes());
}

extern "C" fn rt_print_float(v: f64) {
    emit(format!("{:?}", v).as_bytes());
}

extern "C" fn rt_print_bool(v: i64) {
    emit(if v != 0 { b"?1" } else { b"?0" });
}

// Texts and lists live in a table. Loops cut it back after every round.
thread_local! {
    static TABLE: RefCell<Vec<Val>> = const { RefCell::new(Vec::new()) };
    static ARGS: RefCell<Vec<Vec<Val>>> = RefCell::new(Vec::new());
    static RUNTIME: RefCell<Runtime> = RefCell::new(Runtime::new());
}

// What the generated code may read on its own.
// VIEW is the last ASCII text a character was taken from: handle, address, length.
// TOP is the number of entries in the table.
static VIEW: [AtomicI64; 3] = [AtomicI64::new(-1), AtomicI64::new(0), AtomicI64::new(0)];
static TOP: AtomicI64 = AtomicI64::new(0);
// how many function bodies are being placed inside each other right now
static INLINED: AtomicI64 = AtomicI64::new(0);
// the last two ASCII sets given to /has: handle, then one bit per character
static SETS: [[AtomicI64; 3]; 2] = [
    [AtomicI64::new(-1), AtomicI64::new(0), AtomicI64::new(0)],
    [AtomicI64::new(-1), AtomicI64::new(0), AtomicI64::new(0)],
];
static NEXT_SET: AtomicI64 = AtomicI64::new(0);

fn forget_view_from(mark: i64) {
    for set in &SETS {
        if set[0].load(Ordering::Relaxed) >= mark {
            set[0].store(-1, Ordering::Relaxed);
        }
    }
    if VIEW[0].load(Ordering::Relaxed) >= mark {
        VIEW[0].store(-1, Ordering::Relaxed);
    }
}

fn keep(v: Val) -> i64 {
    TABLE.with(|t| {
        let mut t = t.borrow_mut();
        t.push(v);
        TOP.store(t.len() as i64, Ordering::Relaxed);
        (t.len() - 1) as i64
    })
}

fn get(h: i64) -> Val {
    TABLE.with(|t| t.borrow()[h as usize].clone())
}

// the 64 bits that stand for a value in the generated code
fn bits(v: Val) -> i64 {
    match v {
        Val::Int(x) => x,
        Val::Float(f) => f.to_bits() as i64,
        Val::Bool(b) => b as i64,
        other => keep(other),
    }
}

extern "C" fn rt_range(lo: i64, hi: i64, line: i64, col: i64, len: i64) -> i64 {
    let size = if lo <= hi { hi as i128 - lo as i128 + 1 } else { 0 };
    if size > 10_000_000 {
        fail_with(
            "E916",
            &format!("a list of {} numbers is too big", size),
            "this range is stored as a list, and a range stored that way holds at most 10 million numbers",
            "go through the range with /each, /fold or /carry instead of storing it",
            line,
            col,
            len,
        );
    }
    keep(Val::List(List::ints((lo..=hi).collect())))
}

extern "C" fn rt_print_value(h: i64) {
    TABLE.with(|t| emit(t.borrow()[h as usize].show().as_bytes()));
}

extern "C" fn rt_list_len(h: i64) -> i64 {
    TABLE.with(|t| match &t.borrow()[h as usize] {
        Val::List(v) => v.len() as i64,
        _ => 0,
    })
}

extern "C" fn rt_list_get(h: i64, k: i64) -> i64 {
    if let Some(x) = TABLE.with(|t| match &t.borrow()[h as usize] {
        Val::List(v) => v.int_at(k),
        _ => None,
    }) {
        return x;
    }
    let item = TABLE.with(|t| match &t.borrow()[h as usize] {
        Val::List(v) => v.get(k as usize),
        _ => Val::Int(0),
    });
    bits(item)
}

extern "C" fn rt_arg() {
    ARGS.with(|a| a.borrow_mut().push(Vec::new()));
}

fn push(v: Val) {
    ARGS.with(|a| {
        if let Some(last) = a.borrow_mut().last_mut() {
            last.push(v);
        }
    });
}

extern "C" fn rt_push_int(v: i64) {
    push(Val::Int(v));
}

extern "C" fn rt_push_float(v: f64) {
    push(Val::Float(v));
}

extern "C" fn rt_push_bool(v: i64) {
    push(Val::Bool(v != 0));
}

extern "C" fn rt_push_table(h: i64) {
    push(get(h));
}

extern "C" fn rt_builtin(cmd: *const Command) -> i64 {
    let c = unsafe { &*cmd };
    let args = ARGS.with(|a| std::mem::take(&mut *a.borrow_mut()));
    // these write to the screen on their own or wait, so buffered output goes first
    if c.name == "read" || c.name == "time.sleep" {
        flush_out();
    }
    match RUNTIME.with(|r| r.borrow_mut().builtin(c, args)) {
        Ok(v) => v.map_or(0, bits),
        Err(e) => die(&e),
    }
}

fn last_args() -> Vec<Vec<Val>> {
    ARGS.with(|a| std::mem::take(&mut *a.borrow_mut()))
}

extern "C" fn rt_make_record() -> i64 {
    keep(Val::Record(std::rc::Rc::new(last_args().into_iter().flatten().collect())))
}

extern "C" fn rt_make_variant(tag: i64) -> i64 {
    let held = last_args().into_iter().flatten().next().unwrap_or(Val::Int(0));
    keep(Val::Variant(tag as usize, std::rc::Rc::new(held)))
}

extern "C" fn rt_field(h: i64, i: i64) -> i64 {
    match get(h) {
        Val::Record(v) => bits(v[i as usize].clone()),
        _ => 0,
    }
}

extern "C" fn rt_tag(h: i64) -> i64 {
    match get(h) {
        Val::Variant(tag, _) => tag as i64,
        _ => -1,
    }
}

extern "C" fn rt_payload(h: i64) -> i64 {
    match get(h) {
        Val::Variant(_, v) => bits((*v).clone()),
        _ => 0,
    }
}

// how many calls of each recursive function are running
thread_local! {
    static DEPTH: RefCell<HashMap<usize, i64>> = RefCell::new(HashMap::new());
}

extern "C" fn rt_enter(cmd: *const Command, limit: i64) {
    let now = DEPTH.with(|d| {
        let mut d = d.borrow_mut();
        let n = d.entry(cmd as usize).or_insert(0);
        *n += 1;
        *n
    });
    if now > limit {
        let c = unsafe { &*cmd };
        die(&mk(
            "E908",
            &c.span,
            &format!("{} went deeper than {} calls", c.name, limit),
            "a function that calls itself may not go past its depth limit",
            "a case that stops calling itself before the limit",
            "raise the limit in /def, or make the function stop earlier",
        ));
    }
}

extern "C" fn rt_leave(cmd: *const Command) {
    DEPTH.with(|d| {
        if let Some(n) = d.borrow_mut().get_mut(&(cmd as usize)) {
            *n -= 1;
        }
    });
}

// one ASCII character: no copy, its handle is its code
extern "C" fn rt_part(h: i64, start: i64, count: i64, cmd: *const Command) -> i64 {
    let quick = TABLE.with(|t| match &t.borrow()[h as usize] {
        Val::Text(s) if count == 1 && s.is_ascii_text() && start >= 0 && (start as usize) < s.len() => {
            // the bytes stay where they are for as long as the table holds this text
            VIEW[1].store(s.as_ptr() as i64, Ordering::Relaxed);
            VIEW[2].store(s.len() as i64, Ordering::Relaxed);
            VIEW[0].store(h, Ordering::Relaxed);
            Some(s.as_bytes()[start as usize] as i64)
        }
        _ => None,
    });
    if let Some(c) = quick {
        return c;
    }
    let c = unsafe { &*cmd };
    let args = vec![vec![get(h)], vec![Val::Int(start)], vec![Val::Int(count)]];
    match RUNTIME.with(|r| r.borrow_mut().builtin(c, args)) {
        Ok(v) => v.map_or(0, bits),
        Err(e) => die(&e),
    }
}

// /at\\ and /add\\ without collecting arguments first
extern "C" fn rt_at(h: i64, i: i64, cmd: *const Command) -> i64 {
    if let Some(x) = TABLE.with(|t| match &t.borrow()[h as usize] {
        Val::List(v) => v.int_at(i),
        _ => None,
    }) {
        return x;
    }
    let item = TABLE.with(|t| match &t.borrow()[h as usize] {
        Val::List(v) if i >= 0 && (i as usize) < v.len() => Some(v.get(i as usize)),
        _ => None,
    });
    if let Some(v) = item {
        return bits(v);
    }
    // out of range: the run time reports it
    let c = unsafe { &*cmd };
    let args = vec![vec![get(h)], vec![Val::Int(i)]];
    match RUNTIME.with(|r| r.borrow_mut().builtin(c, args)) {
        Ok(v) => v.map_or(0, bits),
        Err(e) => die(&e),
    }
}

fn add(h: i64, item: Val) -> i64 {
    TABLE.with(|t| {
        let mut t = t.borrow_mut();
        let list = match &t[h as usize] {
            Val::List(v) => v.push(item),
            _ => List::new(vec![item]),
        };
        t.push(Val::List(list));
        TOP.store(t.len() as i64, Ordering::Relaxed);
        (t.len() - 1) as i64
    })
}

extern "C" fn rt_add_int(h: i64, v: i64) -> i64 {
    add(h, Val::Int(v))
}

extern "C" fn rt_add_table(h: i64, item: i64) -> i64 {
    add(h, get(item))
}

extern "C" fn rt_skip(h: i64, from: i64, set: i64, cmd: *const Command) -> i64 {
    let found = TABLE.with(|t| {
        let t = t.borrow();
        let (s, set) = match (&t[h as usize], &t[set as usize]) {
            (Val::Text(s), Val::Text(set)) => (s, set),
            _ => return None,
        };
        if from < 0 {
            return None;
        }
        let from = from as usize;
        if s.is_ascii_text() && set.is_ascii_text() {
            if from > s.len() {
                return None;
            }
            let mask = set.bytes().fold(0u128, |m, c| m | 1u128 << c);
            let rest = &s.as_bytes()[from..];
            Some(rest.iter().position(|&c| mask >> c & 1 == 1).map_or(s.len(), |i| from + i) as i64)
        } else {
            let len = s.chars().count();
            if from > len {
                return None;
            }
            Some(s.chars().skip(from).position(|c| set.contains(c)).map_or(len, |i| from + i) as i64)
        }
    });
    match found {
        Some(p) => p,
        None => {
            let c = unsafe { &*cmd };
            die(&mk("E902", &c.span, &format!("position {} is outside the text", from), "a search starts inside the text or right at its end", "a valid position", "use a position from 0 up to the length of the text"))
        }
    }
}

// files being read line by line
thread_local! {
    static FILES: RefCell<Vec<Option<std::io::BufReader<std::fs::File>>>> = RefCell::new(Vec::new());
}

fn file_error(cmd: *const Command, why: &str) -> ! {
    let c = unsafe { &*cmd };
    die(&mk("E909", &c.span, why, "the file must exist, be readable and hold UTF-8 text", "a readable text file", "check the path and the content"))
}

extern "C" fn rt_open(path: i64, cmd: *const Command) -> i64 {
    let path = match get(path) {
        Val::Text(p) => p.to_string(),
        _ => String::new(),
    };
    match std::fs::File::open(&path) {
        Ok(f) => FILES.with(|all| {
            let mut all = all.borrow_mut();
            all.push(Some(std::io::BufReader::new(f)));
            (all.len() - 1) as i64
        }),
        Err(e) => file_error(cmd, &format!("cannot open {}: {}", path, e)),
    }
}

// the next line without its line break, or -1 at the end of the file
extern "C" fn rt_next_line(id: i64, cmd: *const Command) -> i64 {
    use std::io::BufRead;
    let mut line = String::new();
    let read = FILES.with(|all| match all.borrow_mut()[id as usize].as_mut() {
        Some(r) => r.read_line(&mut line),
        None => Ok(0),
    });
    match read {
        Ok(0) => {
            FILES.with(|all| all.borrow_mut()[id as usize] = None);
            -1
        }
        Ok(_) => {
            if line.ends_with('\n') {
                line.pop();
                if line.ends_with('\r') {
                    line.pop();
                }
            }
            keep(Val::Text(line.into()))
        }
        Err(e) => file_error(cmd, &format!("cannot read a line: {}", e)),
    }
}

extern "C" fn rt_forever(cmd: *const Command) {
    let c = unsafe { &*cmd };
    die(&mk("E910", &c.span, "/while.carry ran a billion rounds", "a condition that stays ?1 would run forever", "a condition that becomes ?0", "make the carried value move towards the end"));
}

extern "C" fn rt_text_len(h: i64) -> i64 {
    TABLE.with(|t| match &t.borrow()[h as usize] {
        Val::Text(s) => s.count() as i64,
        _ => 0,
    })
}

// /part\\ on a list. A part that starts at 0 shares the storage instead of copying.
extern "C" fn rt_list_part(h: i64, start: i64, count: i64, cmd: *const Command) -> i64 {
    let quick = TABLE.with(|t| match &t.borrow()[h as usize] {
        Val::List(v) if start == 0 && count >= 0 && (count as usize) <= v.len() => Some(v.front(count as usize)),
        _ => None,
    });
    if let Some(v) = quick {
        return keep(Val::List(v));
    }
    let c = unsafe { &*cmd };
    let args = vec![vec![get(h)], vec![Val::Int(start)], vec![Val::Int(count)]];
    match RUNTIME.with(|r| r.borrow_mut().builtin(c, args)) {
        Ok(v) => v.map_or(0, bits),
        Err(e) => die(&e),
    }
}

// entries below this were made while compiling
static FIXED: AtomicI64 = AtomicI64::new(0);

thread_local! {
    static TOP_DROPS: RefCell<std::collections::HashSet<usize>> = RefCell::new(Default::default());
    static STILL_USED: RefCell<Vec<i64>> = RefCell::new(Vec::new());
}

extern "C" fn rt_still_used(h: i64) {
    STILL_USED.with(|s| s.borrow_mut().push(h));
}

// Empties every table entry that holds the dropped text, so its storage is freed.
// Nothing happens if another name, or the program itself, uses the same text.
extern "C" fn rt_drop_text(h: i64) {
    let used = STILL_USED.with(|s| std::mem::take(&mut *s.borrow_mut()));
    let fixed = FIXED.load(Ordering::Relaxed) as usize;
    TABLE.with(|t| {
        let mut t = t.borrow_mut();
        let gone = match &t[h as usize] {
            Val::Text(s) => s.clone(),
            _ => return,
        };
        let same = |v: &Val| matches!(v, Val::Text(s) if s.same_storage(&gone));
        if t[..fixed].iter().any(same) || used.iter().any(|&u| same(&t[u as usize])) {
            return;
        }
        for v in t[fixed..].iter_mut() {
            if same(v) {
                *v = Val::Int(0);
            }
        }
    });
    // the machine code must not keep reading the freed bytes
    forget_view_from(0);
}

// three or more carried values survive the end of a round
thread_local! {
    static KEPT: RefCell<Vec<i64>> = RefCell::new(Vec::new());
}

extern "C" fn rt_keep_push(h: i64) {
    KEPT.with(|k| k.borrow_mut().push(h));
}

// returns the position of the first one; the others follow it
extern "C" fn rt_keep_commit(mark: i64) -> i64 {
    let values: Vec<Val> = KEPT.with(|k| std::mem::take(&mut *k.borrow_mut())).into_iter().map(get).collect();
    rt_release(mark);
    for v in values {
        keep(v);
    }
    mark
}

extern "C" fn rt_text_eq(a: i64, b: i64) -> i64 {
    TABLE.with(|t| {
        let t = t.borrow();
        (t[a as usize] == t[b as usize]) as i64
    })
}

extern "C" fn rt_has(a: i64, b: i64) -> i64 {
    // remember the set, so that the next single ASCII character is tested in machine code
    if (0..128).contains(&b) && SETS.iter().all(|s| s[0].load(Ordering::Relaxed) != a) {
        TABLE.with(|t| {
            if let Val::Text(x) = &t.borrow()[a as usize] {
                if x.is_ascii_text() {
                    let mask = x.bytes().fold(0u128, |m, c| m | 1u128 << c);
                    let set = &SETS[NEXT_SET.fetch_add(1, Ordering::Relaxed) as usize % 2];
                    set[1].store(mask as u64 as i64, Ordering::Relaxed);
                    set[2].store((mask >> 64) as u64 as i64, Ordering::Relaxed);
                    set[0].store(a, Ordering::Relaxed);
                }
            }
        });
    }
    TABLE.with(|t| {
        let t = t.borrow();
        match (&t[a as usize], &t[b as usize]) {
            (Val::Text(x), Val::Text(y)) => x.contains(&**y) as i64,
            _ => 0,
        }
    })
}

extern "C" fn rt_mark() -> i64 {
    TABLE.with(|t| t.borrow().len() as i64)
}

extern "C" fn rt_release(mark: i64) {
    // the text behind VIEW may be freed here, so it must not be read again
    forget_view_from(mark);
    TABLE.with(|t| t.borrow_mut().truncate(mark as usize));
    TOP.store(mark, Ordering::Relaxed);
}

// like rt_release, but the value carried by /fold survives
// two carried values survive; returns the first position, the second is next to it
extern "C" fn rt_release_keep2(mark: i64, a: i64, b: i64) -> i64 {
    let (m, i, j) = (mark as usize, a as usize, b as usize);
    forget_view_from(mark);
    TABLE.with(|t| {
        let mut t = t.borrow_mut();
        // values made this round are moved into place, older ones are copied
        let x = if i >= m && i != j { std::mem::replace(&mut t[i], Val::Int(0)) } else { t[i].clone() };
        let y = if j >= m && i != j { std::mem::replace(&mut t[j], Val::Int(0)) } else { t[j].clone() };
        t.truncate(m);
        t.push(x);
        t.push(y);
    });
    TOP.store(mark + 2, Ordering::Relaxed);
    mark
}

extern "C" fn rt_release_keep(mark: i64, h: i64) -> i64 {
    if h < mark {
        let v = get(h);
        rt_release(mark);
        return keep(v);
    }
    // the value was made this round: move it down instead of copying it
    forget_view_from(mark);
    TABLE.with(|t| {
        let mut t = t.borrow_mut();
        t.swap(mark as usize, h as usize);
        t.truncate(mark as usize + 1);
    });
    TOP.store(mark + 1, Ordering::Relaxed);
    mark
}

fn die(err: &CqsError) -> ! {
    flush_out();
    let (file, lines) = SRC.with(|s| s.borrow().clone().unwrap_or((String::from("program.cqs"), Vec::new())));
    eprintln!();
    eprint!("{}", render(&file, &lines, err));
    std::process::exit(1);
}

extern "C" fn rt_nl() {
    emit(b"\n");
}

fn fail_with(code: &str, wrong: &str, why: &str, fix: &str, line: i64, col: i64, len: i64) {
    let span = Span::new(line as usize, col as usize, len as usize);
    let err = mk(code, &span, wrong, why, "a valid value", fix);
    die(&err);
}

extern "C" fn rt_fail(code: i64, line: i64, col: i64, len: i64) {
    match code {
        904 => fail_with("E904", "division by zero", "dividing by 0 has no result", "use a divisor other than 0", line, col, len),
        910 => fail_with("E910", "the square root of a negative number", "a negative number has no real square root", "use a number of 0 or more", line, col, len),
        912 => fail_with("E912", "a negative exponent", "/pow\\ on whole numbers needs an exponent of 0 or more (use decimals for fractions)", "use an exponent of 0 or more", line, col, len),
        _ => fail_with("E903", "number overflow", "the result does not fit in the number type", "use smaller numbers", line, col, len),
    }
}

extern "C" fn rt_pow_int(b: i64, e: i64, line: i64, col: i64, len: i64) -> i64 {
    if e < 0 {
        rt_fail(912, line, col, len);
    }
    match u32::try_from(e).ok().and_then(|ex| b.checked_pow(ex)) {
        Some(r) => r,
        None => {
            rt_fail(903, line, col, len);
            0
        }
    }
}

extern "C" fn rt_pow_float(b: f64, e: f64, line: i64, col: i64, len: i64) -> f64 {
    let r = b.powf(e);
    if !r.is_finite() {
        fail_with("E903", "the result is not a usable number", "the power is too big or not defined", "use other numbers", line, col, len);
    }
    r
}

extern "C" fn rt_sqrt(v: f64, line: i64, col: i64, len: i64) -> f64 {
    if v < 0.0 {
        rt_fail(910, line, col, len);
    }
    v.sqrt()
}

extern "C" fn rt_abs_int(v: i64, line: i64, col: i64, len: i64) -> i64 {
    match v.checked_abs() {
        Some(r) => r,
        None => {
            rt_fail(903, line, col, len);
            0
        }
    }
}

// a loop only counts through a range, so any count that fits a whole number is fine
extern "C" fn rt_range_check(lo: i64, hi: i64, line: i64, col: i64, len: i64) {
    let size = if lo <= hi { hi as i128 - lo as i128 + 1 } else { 0 };
    if size > i64::MAX as i128 {
        fail_with("E916", &format!("a range of {} numbers is too big", size), "its numbers cannot even be counted", "use a smaller range", line, col, len);
    }
}

// ------------------------------------------------------------------
// lowering
// ------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Debug)]
enum Base {
    Int,
    Float,
    Bool,
    Text,
    Named(usize),
}

// the shapes and kinds of the program: name and parts
thread_local! {
    static DECLS: RefCell<Vec<(String, Vec<(String, T)>)>> = RefCell::new(Vec::new());
}

fn decl_id(name: &str) -> Option<usize> {
    DECLS.with(|d| d.borrow().iter().position(|x| x.0 == name))
}

// position and type of a part
fn part_of(id: usize, part: &str) -> Option<(usize, T)> {
    DECLS.with(|d| {
        let d = d.borrow();
        d[id].1.iter().position(|f| f.0 == part).map(|i| (i, d[id].1[i].1))
    })
}

fn declare(items: &[Item]) -> R<()> {
    DECLS.with(|d| d.borrow_mut().clear());
    for (i, it) in items.iter().enumerate() {
        let c = match it {
            Item::Cmd(c) if c.name == "shape" || c.name == "kinds" => c,
            _ => continue,
        };
        let name = match i.checked_sub(1).map(|p| &items[p]) {
            Some(Item::Data(DataBlock { block: Block::Atoms(a), .. })) => match &a[0].atom {
                Atom::Name(n) => n[1..].to_string(),
                _ => return unsup("a shape without a name"),
            },
            _ => return unsup("a shape without a name"),
        };
        let id = DECLS.with(|d| {
            d.borrow_mut().push((name, Vec::new()));
            d.borrow().len() - 1
        });
        let mut parts = Vec::new();
        for part in c.body.iter().flatten() {
            if let Item::Data(DataBlock { block: Block::Atoms(a), .. }) = part {
                match (&a[0].atom, atom_type(&a[1].atom)) {
                    (Atom::Name(n), Some(t)) => parts.push((n[1..].to_string(), t)),
                    _ => return unsup("a part without a type"),
                }
            }
        }
        DECLS.with(|d| d.borrow_mut()[id].1 = parts);
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum T {
    One(Base),
    /// a list, nested this many times
    List(Base, u8),
}

const INT: T = T::One(Base::Int);
const FLOAT: T = T::One(Base::Float);
const BOOL: T = T::One(Base::Bool);
const TEXT: T = T::One(Base::Text);

fn list_of(t: T) -> T {
    match t {
        T::One(b) => T::List(b, 1),
        T::List(b, d) => T::List(b, d + 1),
    }
}

fn item_of(t: T) -> R<T> {
    match t {
        T::List(b, 1) => Ok(T::One(b)),
        T::List(b, d) => Ok(T::List(b, d - 1)),
        _ => unsup("an item of something that is not a list"),
    }
}

fn atom_type(a: &Atom) -> Option<T> {
    match a {
        Atom::Int(_) => Some(INT),
        Atom::Float(_) => Some(FLOAT),
        Atom::Bool(_) => Some(BOOL),
        Atom::Text(_) => Some(TEXT),
        Atom::ListEx(inner) => atom_type(inner).map(list_of),
        Atom::Name(_) => None,
        Atom::Named(n) => decl_id(n).map(|id| T::One(Base::Named(id))),
    }
}

#[derive(Clone)]
enum JV {
    Int(Value),
    Float(Value),
    Bool(Value),
    Text(Value),
    List(T, Value),
    /// a value of a shape or of kinds
    Obj(T, Value),
    /// a name that has no value here (parameter blocks of /def)
    Nothing,
    /// first, last, and where it was written (line, column, length)
    Range(Value, Value, [Value; 3]),
}

impl JV {
    fn ty(&self) -> Option<T> {
        match self {
            JV::Int(_) => Some(INT),
            JV::Float(_) => Some(FLOAT),
            JV::Bool(_) => Some(BOOL),
            JV::Text(_) => Some(TEXT),
            JV::List(t, _) | JV::Obj(t, _) => Some(*t),
            JV::Range(..) => Some(T::List(Base::Int, 1)),
            JV::Nothing => None,
        }
    }
    fn of(t: T, v: Value) -> JV {
        match t {
            T::One(Base::Int) => JV::Int(v),
            T::One(Base::Float) => JV::Float(v),
            T::One(Base::Bool) => JV::Bool(v),
            T::One(Base::Text) => JV::Text(v),
            T::One(Base::Named(_)) => JV::Obj(t, v),
            T::List(_, _) => JV::List(t, v),
        }
    }
}

fn clif_ty(t: T) -> ir::Type {
    match t {
        T::One(Base::Float) => types::F64,
        _ => types::I64,
    }
}

struct Blk<'i> {
    vals: Vec<JV>,
    names: Vec<Option<String>>,
    /// the condition of /loop\\ is evaluated again on every round
    lazy: Option<&'i DataBlock>,
}

fn blk<'i>(v: JV) -> Blk<'i> {
    Blk { vals: vec![v], names: vec![None], lazy: None }
}

fn one(b: &Blk) -> R<JV> {
    if b.vals.len() == 1 {
        Ok(b.vals[0].clone())
    } else {
        unsup("a block with several values")
    }
}

#[derive(Clone)]
struct FuncInfo {
    id: FuncId,
    params: Vec<T>,
    ret: T,
    /// for functions that do not call themselves: their code is placed
    /// directly where they are called
    inline: Option<(Vec<String>, std::rc::Rc<Vec<Item>>)>,
}

struct Lower<'a, 'f> {
    b: FunctionBuilder<'f>,
    module: &'a mut JITModule,
    rt: &'a HashMap<&'static str, FuncId>,
    funcs: &'a HashMap<String, FuncInfo>,
    env: HashMap<String, JV>,
    out: Option<JV>,
    cond_depth: usize,
}

fn body_of(c: &Command) -> &[Item] {
    match &c.body {
        Some(b) => b.as_slice(),
        None => &[],
    }
}

impl<'a, 'f> Lower<'a, 'f> {
    fn iconst(&mut self, v: i64) -> Value {
        self.b.ins().iconst(types::I64, v)
    }

    fn call_rt(&mut self, name: &str, args: &[Value]) -> ir::Inst {
        let id = *self.rt.get(name).expect("runtime function");
        let fr = self.module.declare_func_in_func(id, self.b.func);
        self.b.ins().call(fr, args)
    }

    fn call1(&mut self, name: &str, args: &[Value]) -> Value {
        let i = self.call_rt(name, args);
        self.b.inst_results(i)[0]
    }

    /// A value of type `t` from the 64 bits the run time returns.
    fn from_bits(&mut self, t: T, v: Value) -> JV {
        if t == FLOAT {
            let f = self.b.ins().bitcast(types::F64, ir::MemFlags::new(), v);
            JV::Float(f)
        } else {
            JV::of(t, v)
        }
    }

    /// The register that carries a value; ranges become real lists here.
    fn raw(&mut self, v: &JV) -> R<Value> {
        match v {
            JV::Int(x) | JV::Float(x) | JV::Bool(x) | JV::Text(x) | JV::List(_, x) | JV::Obj(_, x) => Ok(*x),
            JV::Range(lo, hi, sp) => Ok(self.call1("rt_range", &[*lo, *hi, sp[0], sp[1], sp[2]])),
            JV::Nothing => unsup("a name without a value"),
        }
    }

    fn push_arg(&mut self, v: &JV) -> R<()> {
        let x = self.raw(v)?;
        match v.ty() {
            Some(t) if t == INT => self.call_rt("rt_push_int", &[x]),
            Some(t) if t == FLOAT => self.call_rt("rt_push_float", &[x]),
            Some(t) if t == BOOL => self.call_rt("rt_push_bool", &[x]),
            _ => self.call_rt("rt_push_table", &[x]),
        };
        Ok(())
    }

    /// Calls a built-in command of the run-time library.
    fn builtin(&mut self, c: &Command, pend: &[Blk], ret: Option<T>) -> R<Option<JV>> {
        for b in pend {
            self.call_rt("rt_arg", &[]);
            for v in &b.vals {
                self.push_arg(v)?;
            }
        }
        let cmd: &'static Command = Box::leak(Box::new(Command { name: c.name.clone(), span: c.span.clone(), body: None }));
        let p = self.iconst(cmd as *const Command as i64);
        let r = self.call1("rt_builtin", &[p]);
        Ok(ret.map(|t| self.from_bits(t, r)))
    }

    fn text_eq(&mut self, a: Value, b: Value) -> Value {
        let slow = self.b.create_block();
        let done = self.b.create_block();
        self.b.append_block_param(done, types::I64);
        let both = self.b.ins().bor(a, b);
        let small = self.b.ins().icmp_imm(IntCC::UnsignedLessThan, both, 128);
        let same = self.b.ins().icmp(IntCC::Equal, a, b);
        let same = self.b.ins().uextend(types::I64, same);
        self.b.ins().brif(small, done, &[same], slow, &[]);
        self.b.switch_to_block(slow);
        let r = self.call1("rt_text_eq", &[a, b]);
        self.b.ins().jump(done, &[r]);
        self.b.switch_to_block(done);
        self.b.block_params(done)[0]
    }

    fn load(&mut self, cell: &AtomicI64) -> Value {
        let p = self.iconst(cell.as_ptr() as i64);
        self.b.ins().load(types::I64, ir::MemFlags::new(), p, 0)
    }

    /// /part\\ on a text. One character of the text in VIEW is read right here,
    /// after checking the bounds; everything else goes to the run time.
    fn part_text(&mut self, h: Value, start: Value, count: Value, cmd: Value) -> Value {
        let check = self.b.create_block();
        let fast = self.b.create_block();
        let slow = self.b.create_block();
        let done = self.b.create_block();
        self.b.append_block_param(done, types::I64);
        let seen = self.load(&VIEW[0]);
        let same = self.b.ins().icmp(IntCC::Equal, h, seen);
        let single = self.b.ins().icmp_imm(IntCC::Equal, count, 1);
        let both = self.b.ins().band(same, single);
        self.b.ins().brif(both, check, &[], slow, &[]);
        self.b.switch_to_block(check);
        let len = self.load(&VIEW[2]);
        // unsigned: a negative position counts as too large
        let inside = self.b.ins().icmp(IntCC::UnsignedLessThan, start, len);
        self.b.ins().brif(inside, fast, &[], slow, &[]);
        self.b.switch_to_block(fast);
        let base = self.load(&VIEW[1]);
        let at = self.b.ins().iadd(base, start);
        let byte = self.b.ins().uload8(types::I64, ir::MemFlags::new(), at, 0);
        self.b.ins().jump(done, &[byte]);
        self.b.switch_to_block(slow);
        let r = self.call1("rt_part", &[h, start, count, cmd]);
        self.b.ins().jump(done, &[r]);
        self.b.switch_to_block(done);
        self.b.block_params(done)[0]
    }

    /// /has\\ with one ASCII character against a remembered set is a bit test.
    fn has_text(&mut self, hay: Value, needle: Value) -> Value {
        let slow = self.b.create_block();
        let done = self.b.create_block();
        self.b.append_block_param(done, types::I64);
        let single = self.b.create_block();
        let small = self.b.ins().icmp_imm(IntCC::UnsignedLessThan, needle, 128);
        self.b.ins().brif(small, single, &[], slow, &[]);
        self.b.switch_to_block(single);
        for set in &SETS {
            let hit = self.b.create_block();
            let other = self.b.create_block();
            let h = self.load(&set[0]);
            let same = self.b.ins().icmp(IntCC::Equal, hay, h);
            self.b.ins().brif(same, hit, &[], other, &[]);
            self.b.switch_to_block(hit);
            let lo = self.load(&set[1]);
            let hi = self.load(&set[2]);
            let low = self.b.ins().icmp_imm(IntCC::UnsignedLessThan, needle, 64);
            let word = self.b.ins().select(low, lo, hi);
            // the shift uses the lowest 6 bits of the character
            let moved = self.b.ins().ushr(word, needle);
            let bit = self.b.ins().band_imm(moved, 1);
            self.b.ins().jump(done, &[bit]);
            self.b.switch_to_block(other);
        }
        self.b.ins().jump(slow, &[]);
        self.b.switch_to_block(slow);
        let r = self.call1("rt_has", &[hay, needle]);
        self.b.ins().jump(done, &[r]);
        self.b.switch_to_block(done);
        self.b.block_params(done)[0]
    }

    fn mark(&mut self) -> Value {
        self.load(&TOP)
    }

    /// Cuts the table back, only if something was added since `mark`.
    fn release(&mut self, mark: Value) {
        let call = self.b.create_block();
        let done = self.b.create_block();
        let top = self.load(&TOP);
        let grew = self.b.ins().icmp(IntCC::NotEqual, top, mark);
        self.b.ins().brif(grew, call, &[], done, &[]);
        self.b.switch_to_block(call);
        self.call_rt("rt_release", &[mark]);
        self.b.ins().jump(done, &[]);
        self.b.switch_to_block(done);
    }

    /// Cuts the table back but keeps `h`. When `h` is already the only entry
    /// above `mark` there is nothing to do.
    fn release_keep(&mut self, mark: Value, h: Value) -> Value {
        let call = self.b.create_block();
        let done = self.b.create_block();
        self.b.append_block_param(done, types::I64);
        let top = self.load(&TOP);
        let next = self.b.ins().iadd_imm(mark, 1);
        let only = self.b.ins().icmp(IntCC::Equal, top, next);
        let same = self.b.ins().icmp(IntCC::Equal, h, mark);
        let settled = self.b.ins().band(only, same);
        self.b.ins().brif(settled, done, &[h], call, &[]);
        self.b.switch_to_block(call);
        let r = self.call1("rt_release_keep", &[mark, h]);
        self.b.ins().jump(done, &[r]);
        self.b.switch_to_block(done);
        self.b.block_params(done)[0]
    }

    fn literal(&mut self, s: &str) -> Value {
        // made once, while compiling
        let h = match s.as_bytes() {
            [b] if b.is_ascii() => *b as i64,
            _ => keep(Val::Text(s.to_string().into())),
        };
        self.iconst(h)
    }

    fn span_args(&mut self, span: &Span) -> [Value; 3] {
        [self.iconst(span.line as i64), self.iconst(span.col as i64), self.iconst(span.len as i64)]
    }

    fn fail_if(&mut self, cond: Value, code: i64, span: &Span) {
        let failb = self.b.create_block();
        let cont = self.b.create_block();
        self.b.set_cold_block(failb);
        self.b.ins().brif(cond, failb, &[], cont, &[]);
        self.b.switch_to_block(failb);
        let c = self.iconst(code);
        let sp = self.span_args(span);
        self.call_rt("rt_fail", &[c, sp[0], sp[1], sp[2]]);
        self.b.ins().trap(ir::TrapCode::User(1));
        self.b.switch_to_block(cont);
    }

    /// The number behind a value, when the program wrote it as a constant.
    fn const_int(&self, v: Value) -> Option<i64> {
        let inst = match self.b.func.dfg.value_def(v) {
            ir::ValueDef::Result(i, _) => i,
            _ => return None,
        };
        match self.b.func.dfg.insts[inst] {
            ir::InstructionData::UnaryImm { opcode: ir::Opcode::Iconst, imm } => Some(imm.bits()),
            _ => None,
        }
    }

    fn arith(&mut self, op: &str, a: JV, b: JV, span: &Span) -> R<JV> {
        match (a, b) {
            (JV::Int(x), JV::Int(y)) => {
                let r = match op {
                    "+" => {
                        let r = self.b.ins().iadd(x, y);
                        let t1 = self.b.ins().bxor(x, r);
                        let t2 = self.b.ins().bxor(y, r);
                        let t = self.b.ins().band(t1, t2);
                        let ov = self.b.ins().icmp_imm(IntCC::SignedLessThan, t, 0);
                        self.fail_if(ov, 903, span);
                        r
                    }
                    "-" => {
                        let r = self.b.ins().isub(x, y);
                        let t1 = self.b.ins().bxor(x, y);
                        let t2 = self.b.ins().bxor(x, r);
                        let t = self.b.ins().band(t1, t2);
                        let ov = self.b.ins().icmp_imm(IntCC::SignedLessThan, t, 0);
                        self.fail_if(ov, 903, span);
                        r
                    }
                    "*" => {
                        let lo = self.b.ins().imul(x, y);
                        let hi = self.b.ins().smulhi(x, y);
                        let sign = self.b.ins().sshr_imm(lo, 63);
                        let ov = self.b.ins().icmp(IntCC::NotEqual, hi, sign);
                        self.fail_if(ov, 903, span);
                        lo
                    }
                    // a divisor written in the program that is a power of two:
                    // it cannot be 0 or -1, and shifting gives the same result
                    _ if self.const_int(y).map_or(false, |d| d > 1 && (d & (d - 1)) == 0) => {
                        let k = self.const_int(y).unwrap_or(2).trailing_zeros() as i64;
                        let sign = self.b.ins().sshr_imm(x, 63);
                        let bias = self.b.ins().ushr_imm(sign, 64 - k);
                        let t = self.b.ins().iadd(x, bias);
                        self.b.ins().sshr_imm(t, k)
                    }
                    _ => {
                        let z = self.b.ins().icmp_imm(IntCC::Equal, y, 0);
                        self.fail_if(z, 904, span);
                        let m1 = self.b.ins().icmp_imm(IntCC::Equal, y, -1);
                        let minv = self.iconst(i64::MIN);
                        let is_min = self.b.ins().icmp(IntCC::Equal, x, minv);
                        let both = self.b.ins().band(m1, is_min);
                        self.fail_if(both, 903, span);
                        self.b.ins().sdiv(x, y)
                    }
                };
                Ok(JV::Int(r))
            }
            (JV::Float(x), JV::Float(y)) => {
                let r = match op {
                    "+" => self.b.ins().fadd(x, y),
                    "-" => self.b.ins().fsub(x, y),
                    "*" => self.b.ins().fmul(x, y),
                    _ => {
                        let zero = self.b.ins().f64const(0.0);
                        let z = self.b.ins().fcmp(FloatCC::Equal, y, zero);
                        self.fail_if(z, 904, span);
                        self.b.ins().fdiv(x, y)
                    }
                };
                Ok(JV::Float(r))
            }
            _ => unsup("arithmetic on these values"),
        }
    }

    fn compare(&mut self, op: &str, a: JV, b: JV) -> R<JV> {
        let c8 = match (a, b) {
            (JV::Int(x), JV::Int(y)) | (JV::Bool(x), JV::Bool(y)) => {
                let cc = match op {
                    ">>" => IntCC::SignedGreaterThan,
                    "<<" => IntCC::SignedLessThan,
                    _ => IntCC::Equal,
                };
                self.b.ins().icmp(cc, x, y)
            }
            (JV::Float(x), JV::Float(y)) => {
                let cc = match op {
                    ">>" => FloatCC::GreaterThan,
                    "<<" => FloatCC::LessThan,
                    _ => FloatCC::Equal,
                };
                self.b.ins().fcmp(cc, x, y)
            }
            _ => return unsup("comparing these values"),
        };
        let v = self.b.ins().uextend(types::I64, c8);
        Ok(JV::Bool(v))
    }

    fn print(&mut self, v: &JV) -> R<()> {
        match v {
            JV::Int(x) => {
                self.call_rt("rt_print_int", &[*x]);
            }
            JV::Float(x) => {
                self.call_rt("rt_print_float", &[*x]);
            }
            JV::Bool(x) => {
                self.call_rt("rt_print_bool", &[*x]);
            }
            _ => {
                let h = self.raw(v)?;
                self.call_rt("rt_print_value", &[h]);
            }
        }
        Ok(())
    }

    fn eval_block<'i>(&mut self, db: &'i DataBlock) -> R<Blk<'i>> {
        match &db.block {
            Block::Atoms(atoms) => {
                let mut vals = Vec::new();
                let mut names = Vec::new();
                for a in atoms {
                    match &a.atom {
                        Atom::Int(v) => {
                            let x = self.iconst(*v);
                            vals.push(JV::Int(x));
                            names.push(None);
                        }
                        Atom::Float(v) => {
                            let x = self.b.ins().f64const(*v);
                            vals.push(JV::Float(x));
                            names.push(None);
                        }
                        Atom::Bool(v) => {
                            let x = self.iconst(if *v { 1 } else { 0 });
                            vals.push(JV::Bool(x));
                            names.push(None);
                        }
                        Atom::Text(s) => {
                            let x = self.literal(s);
                            vals.push(JV::Text(x));
                            names.push(None);
                        }
                        Atom::Name(n) => {
                            // a name that is not alive here is a parameter name (function definitions)
                            let v = self.env.get(n).cloned().unwrap_or(JV::Nothing);
                            vals.push(v);
                            names.push(Some(n.clone()));
                        }
                        Atom::Named(_) => return unsup("a shape name used as a value"),
                        Atom::ListEx(_) => {
                            let t = atom_type(&a.atom).map_or_else(|| unsup("a list type"), Ok)?;
                            let h = {
                                // made once, while compiling; values never change, so it can be shared
                                let h = keep(Val::List(List::new(Vec::new())));
                                self.iconst(h)
                            };
                            vals.push(JV::List(t, h));
                            names.push(None);
                        }
                    }
                }
                Ok(Blk { vals, names, lazy: None })
            }
            Block::Chain(items) => {
                let left = self.lower_items(items)?;
                match left.into_iter().next() {
                    Some(b) => Ok(b),
                    None => unsup("an empty chain"),
                }
            }
        }
    }

    fn lower_items<'i>(&mut self, items: &'i [Item]) -> R<Vec<Blk<'i>>> {
        let mut pend: Vec<Blk<'i>> = Vec::new();
        for (i, it) in items.iter().enumerate() {
            match it {
                Item::Data(db) => {
                    let is_condition = matches!(items.get(i + 1), Some(Item::Data(_)))
                        && matches!(items.get(i + 2), Some(Item::Cmd(c)) if c.name == "loop")
                        || (i == 0 || matches!(items[i - 1], Item::Cmd(_)))
                            && matches!(items[i + 1..].iter().find(|x| matches!(x, Item::Cmd(_))), Some(Item::Cmd(c)) if c.name.starts_with("while.carry"));
                    let b = if is_condition {
                        Blk { vals: Vec::new(), names: Vec::new(), lazy: Some(db) }
                    } else {
                        self.eval_block(db)?
                    };
                    pend.push(b);
                }
                Item::Cmd(c) => {
                    pend = self.lower_cmd(c, pend)?;
                }
            }
        }
        Ok(pend)
    }

    fn count_of_range(&mut self, lo: Value, hi: Value) -> Value {
        let le = self.b.ins().icmp(IntCC::SignedLessThanOrEqual, lo, hi);
        let diff = self.b.ins().isub(hi, lo);
        let c1 = self.b.ins().iadd_imm(diff, 1);
        let zero = self.iconst(0);
        self.b.ins().select(le, c1, zero)
    }

    fn lower_cmd<'i>(&mut self, c: &Command, pend: Vec<Blk<'i>>) -> R<Vec<Blk<'i>>> {
        let name = c.name.as_str();
        let span = c.span.clone();
        match name {
            "print" => {
                let v = one(&pend[0])?;
                self.print(&v)?;
                Ok(vec![])
            }
            "nl" => {
                self.call_rt("rt_nl", &[]);
                Ok(vec![])
            }
            "+" | "-" | "*" | "%" => {
                let a = one(&pend[0])?;
                let b = one(&pend[1])?;
                if a.ty() == Some(TEXT) {
                    let r = self.builtin(c, &pend, Some(TEXT))?;
                    return Ok(r.map(blk).into_iter().collect());
                }
                Ok(vec![blk(self.arith(name, a, b, &span)?)])
            }
            "=" | ">>" | "<<" => {
                let a = one(&pend[0])?;
                let b = one(&pend[1])?;
                if name == "=" && a.ty() == Some(TEXT) {
                    let x = [self.raw(&a)?, self.raw(&b)?];
                    return Ok(vec![blk(JV::Bool(self.text_eq(x[0], x[1])))]);
                }
                if !matches!(a.ty(), Some(t) if t == INT || t == FLOAT || t == BOOL) {
                    let r = self.builtin(c, &pend, Some(BOOL))?;
                    return Ok(r.map(blk).into_iter().collect());
                }
                Ok(vec![blk(self.compare(name, a, b)?)])
            }
            "!" => match one(&pend[0])? {
                JV::Bool(v) => {
                    let r = self.b.ins().bxor_imm(v, 1);
                    Ok(vec![blk(JV::Bool(r))])
                }
                _ => unsup("!"),
            },
            "as:int" | "as:dec" if one(&pend[0])?.ty() != Some(TEXT) => {
                let v = one(&pend[0])?;
                match (name, v) {
                    ("as:int", JV::Float(f)) => {
                        let a = self.b.ins().fabs(f);
                        let lim = self.b.ins().f64const(9.2e18);
                        let big = self.b.ins().fcmp(FloatCC::GreaterThanOrEqual, a, lim);
                        let nan = self.b.ins().fcmp(FloatCC::Unordered, f, f);
                        let bad = self.b.ins().bor(big, nan);
                        self.fail_if(bad, 903, &span);
                        let r = self.b.ins().fcvt_to_sint_sat(types::I64, f);
                        Ok(vec![blk(JV::Int(r))])
                    }
                    ("as:dec", JV::Int(x)) => {
                        let r = self.b.ins().fcvt_from_sint(types::F64, x);
                        Ok(vec![blk(JV::Float(r))])
                    }
                    (_, v) => Ok(vec![blk(v)]),
                }
            }
            "abs" => match one(&pend[0])? {
                JV::Float(f) => {
                    let r = self.b.ins().fabs(f);
                    Ok(vec![blk(JV::Float(r))])
                }
                JV::Int(v) => {
                    let sp = self.span_args(&span);
                    let i = self.call_rt("rt_abs_int", &[v, sp[0], sp[1], sp[2]]);
                    let r = self.b.inst_results(i)[0];
                    Ok(vec![blk(JV::Int(r))])
                }
                _ => unsup("abs"),
            },
            "min" | "max" => {
                let a = one(&pend[0])?;
                let b = one(&pend[1])?;
                match (a, b) {
                    (JV::Int(x), JV::Int(y)) => {
                        let r = if name == "min" { self.b.ins().smin(x, y) } else { self.b.ins().smax(x, y) };
                        Ok(vec![blk(JV::Int(r))])
                    }
                    (JV::Float(x), JV::Float(y)) => {
                        let r = if name == "min" { self.b.ins().fmin(x, y) } else { self.b.ins().fmax(x, y) };
                        Ok(vec![blk(JV::Float(r))])
                    }
                    _ => unsup("min/max"),
                }
            }
            "pow" => {
                let a = one(&pend[0])?;
                let b = one(&pend[1])?;
                let sp = self.span_args(&span);
                match (a, b) {
                    (JV::Int(x), JV::Int(y)) => {
                        let i = self.call_rt("rt_pow_int", &[x, y, sp[0], sp[1], sp[2]]);
                        let r = self.b.inst_results(i)[0];
                        Ok(vec![blk(JV::Int(r))])
                    }
                    (JV::Float(x), JV::Float(y)) => {
                        let i = self.call_rt("rt_pow_float", &[x, y, sp[0], sp[1], sp[2]]);
                        let r = self.b.inst_results(i)[0];
                        Ok(vec![blk(JV::Float(r))])
                    }
                    _ => unsup("pow"),
                }
            }
            "sqrt" => match one(&pend[0])? {
                JV::Float(f) => {
                    let sp = self.span_args(&span);
                    let i = self.call_rt("rt_sqrt", &[f, sp[0], sp[1], sp[2]]);
                    let r = self.b.inst_results(i)[0];
                    Ok(vec![blk(JV::Float(r))])
                }
                _ => unsup("sqrt"),
            },
            "range" => {
                let a = one(&pend[0])?;
                let b = one(&pend[1])?;
                match (a, b) {
                    (JV::Int(lo), JV::Int(hi)) => {
                        let sp = self.span_args(&span);
                        self.call_rt("rt_range_check", &[lo, hi, sp[0], sp[1], sp[2]]);
                        Ok(vec![blk(JV::Range(lo, hi, [sp[0], sp[1], sp[2]]))])
                    }
                    _ => unsup("range"),
                }
            }
            "part" if one(&pend[0])?.ty() == Some(TEXT) => {
                let mut x = Vec::new();
                for b in &pend {
                    let v = one(b)?;
                    x.push(self.raw(&v)?);
                }
                let cmd: &'static Command = Box::leak(Box::new(Command { name: c.name.clone(), span: c.span.clone(), body: None }));
                x.push(self.iconst(cmd as *const Command as i64));
                Ok(vec![blk(JV::Text(self.part_text(x[0], x[1], x[2], x[3])))])
            }
            "at" if matches!(one(&pend[0])?.ty(), Some(T::List(_, _))) => {
                let (list, i) = (one(&pend[0])?, one(&pend[1])?);
                let t = match list.ty() {
                    Some(t) => item_of(t)?,
                    None => return unsup("/at\\ without a list"),
                };
                let cmd: &'static Command = Box::leak(Box::new(Command { name: c.name.clone(), span: c.span.clone(), body: None }));
                let x = [self.raw(&list)?, self.raw(&i)?, self.iconst(cmd as *const Command as i64)];
                let bits = self.call1("rt_at", &x);
                Ok(vec![blk(self.from_bits(t, bits))])
            }
            // numbers and table values; decimals and ?1 / ?0 take the general path
            "add" if matches!(one(&pend[1])?.ty(), Some(t) if t != FLOAT && t != BOOL) => {
                let (list, item) = (one(&pend[0])?, one(&pend[1])?);
                let t = match list.ty() {
                    Some(t) => t,
                    None => return unsup("/add\\ without a list"),
                };
                let f = if item.ty() == Some(INT) { "rt_add_int" } else { "rt_add_table" };
                let x = [self.raw(&list)?, self.raw(&item)?];
                let h = self.call1(f, &x);
                Ok(vec![blk(JV::of(t, h))])
            }
            "len" if matches!(one(&pend[0])?.ty(), Some(T::List(_, _))) => {
                let v = one(&pend[0])?;
                let h = self.raw(&v)?;
                Ok(vec![blk(JV::Int(self.call1("rt_list_len", &[h])))])
            }
            "len" if one(&pend[0])?.ty() == Some(TEXT) => {
                let v = one(&pend[0])?;
                let h = self.raw(&v)?;
                Ok(vec![blk(JV::Int(self.call1("rt_text_len", &[h])))])
            }
            "part" if matches!(one(&pend[0])?.ty(), Some(T::List(_, _))) => {
                let (list, start, count) = (one(&pend[0])?, one(&pend[1])?, one(&pend[2])?);
                let t = match list.ty() {
                    Some(t) => t,
                    None => return unsup("/part\\ without a list"),
                };
                let cmd: &'static Command = Box::leak(Box::new(Command { name: c.name.clone(), span: c.span.clone(), body: None }));
                let x = [self.raw(&list)?, self.raw(&start)?, self.raw(&count)?, self.iconst(cmd as *const Command as i64)];
                let h = self.call1("rt_list_part", &x);
                Ok(vec![blk(JV::of(t, h))])
            }
            "both" | "any" => {
                match (one(&pend[0])?, one(&pend[1])?) {
                    (JV::Bool(a), JV::Bool(b)) => {
                        let r = if name == "both" { self.b.ins().band(a, b) } else { self.b.ins().bor(a, b) };
                        Ok(vec![blk(JV::Bool(r))])
                    }
                    _ => unsup("/both\\ or /any\\ on something else"),
                }
            }
            "has" => {
                let (a, b) = (one(&pend[0])?, one(&pend[1])?);
                let x = [self.raw(&a)?, self.raw(&b)?];
                Ok(vec![blk(JV::Bool(self.has_text(x[0], x[1])))])
            }
            "as:int" | "as:dec" | "as:text" | "len" | "up" | "low" | "trim" | "part" | "split" | "join" | "add"
            | "list" | "at" | "read" | "time.now" | "time.sleep" | "random.int" | "file.read" | "file.write" => {
                let first = pend.get(0).and_then(|b| b.vals.get(0)).and_then(|v| v.ty());
                let ret = match name {
                    "as:int" | "len" | "time.now" | "random.int" => Some(INT),
                    "as:dec" => Some(FLOAT),
                    "as:text" | "up" | "low" | "trim" | "join" | "file.read" => Some(TEXT),
                    "has" => Some(BOOL),
                    "split" => Some(list_of(TEXT)),
                    "part" | "add" => first,
                    "list" => first.map(list_of),
                    "at" => match first {
                        Some(t) => Some(item_of(t)?),
                        None => return unsup("/at\\ without a list"),
                    },
                    "read" => pend.get(1).and_then(|b| b.vals.get(0)).and_then(|v| v.ty()),
                    _ => None,
                };
                let r = self.builtin(c, &pend, ret)?;
                Ok(r.map(blk).into_iter().collect())
            }
            "shape" | "kinds" | "gives" => Ok(vec![]),
            // the type block has already made the empty list
            "none" => Ok(vec![blk(one(&pend[0])?)]),
            "match" => self.lower_match(c, pend),
            "pick" => self.lower_pick(c, pend),
            n if n.starts_with("make:") => {
                let full = &n[6..];
                let (name, kind) = match full.split_once('.') {
                    Some((a, b)) => (a, Some(b)),
                    None => (full, None),
                };
                let id = match decl_id(name) {
                    Some(id) => id,
                    None => return unsup("an unknown shape"),
                };
                for b in &pend {
                    self.call_rt("rt_arg", &[]);
                    for v in &b.vals {
                        self.push_arg(v)?;
                    }
                }
                let h = match kind {
                    None => self.call1("rt_make_record", &[]),
                    Some(k) => {
                        let tag = match part_of(id, k) {
                            Some((tag, _)) => self.iconst(tag as i64),
                            None => return unsup("an unknown kind"),
                        };
                        self.call1("rt_make_variant", &[tag])
                    }
                };
                Ok(vec![blk(JV::Obj(T::One(Base::Named(id)), h))])
            }
            n if n.starts_with("get:") => {
                let (h, id) = match one(&pend[0])? {
                    JV::Obj(T::One(Base::Named(id)), h) => (h, id),
                    _ => return unsup("/get\\ on something else"),
                };
                let (i, t) = match part_of(id, &n[5..]) {
                    Some(x) => x,
                    None => return unsup("an unknown part"),
                };
                let i = self.iconst(i as i64);
                let bits = self.call1("rt_field", &[h, i]);
                Ok(vec![blk(self.from_bits(t, bits))])
            }
            "quote" | "line" => {
                let h = self.literal(if name == "quote" { "\"" } else { "\n" });
                Ok(vec![blk(JV::Text(h))])
            }
            n if n.starts_with("carry:") || n.starts_with("file.carry:") || n.starts_with("while.carry") => self.lower_carry(c, pend),
            "skip:to" => {
                let mut x = Vec::new();
                for b in &pend {
                    let v = one(b)?;
                    x.push(self.raw(&v)?);
                }
                let cmd: &'static Command = Box::leak(Box::new(Command { name: c.name.clone(), span: c.span.clone(), body: None }));
                x.push(self.iconst(cmd as *const Command as i64));
                Ok(vec![blk(JV::Int(self.call1("rt_skip", &x)))])
            }
            n if n.starts_with("file.each:") => {
                let path = one(&pend[0])?;
                let path = self.raw(&path)?;
                let cmd: &'static Command = Box::leak(Box::new(Command { name: c.name.clone(), span: c.span.clone(), body: None }));
                let cmd = self.iconst(cmd as *const Command as i64);
                let id = self.call1("rt_open", &[path, cmd]);
                let head = self.b.create_block();
                let body_b = self.b.create_block();
                let done = self.b.create_block();
                let mark = self.mark();
                self.b.ins().jump(head, &[]);
                self.b.switch_to_block(head);
                let line = self.call1("rt_next_line", &[id, cmd]);
                let more = self.b.ins().icmp_imm(IntCC::SignedGreaterThanOrEqual, line, 0);
                self.b.ins().brif(more, body_b, &[], done, &[]);
                self.b.switch_to_block(body_b);
                let saved = self.env.clone();
                self.env.insert(n[10..].to_string(), JV::Text(line));
                self.lower_body(c)?;
                self.env = saved;
                self.release(mark);
                self.b.ins().jump(head, &[]);
                self.b.switch_to_block(done);
                Ok(vec![])
            }
            "drop" => {
                for n in pend[0].names.iter().flatten() {
                    self.env.remove(n);
                }
                // Memory is given back only for a text, and only for a /drop
                // written at the top level, where no loop can run it twice.
                let top = TOP_DROPS.with(|d| d.borrow().contains(&(c as *const Command as usize)));
                if let (true, Ok(JV::Text(h))) = (top, one(&pend[0])) {
                    // tell the run time which texts other names still use
                    let others: Vec<Value> = self.env.values().filter_map(|v| if let JV::Text(x) = v { Some(*x) } else { None }).collect();
                    for x in others {
                        self.call_rt("rt_still_used", &[x]);
                    }
                    self.call_rt("rt_drop_text", &[h]);
                }
                Ok(vec![])
            }
            "out" => {
                if self.cond_depth > 0 {
                    return unsup("/out\\ inside /if\\");
                }
                let v = one(&pend[0])?;
                if v.ty().is_none() {
                    return unsup("returning nothing");
                }
                self.out = Some(v);
                Ok(vec![])
            }
            "if" => self.lower_if(c, pend),
            n if n.starts_with("def:") => Ok(vec![]),
            n if n.starts_with("repeat:") => self.lower_repeat(c, pend),
            "loop" => self.lower_loop(c, pend),
            n if n.starts_with("each:") => self.lower_each(c, pend),
            n if n.starts_with("fold:") => self.lower_fold(c, pend),
            n if n.starts_with('`') && n.ends_with("<-") => {
                let v = one(&pend[0])?;
                let base = n[..n.len() - 2].to_string();
                self.env.insert(base, v);
                Ok(vec![])
            }
            n if n.starts_with('`') => self.lower_call(c, pend),
            _ => unsup(name),
        }
    }

    fn lower_body(&mut self, c: &Command) -> R<()> {
        // names made in the body end with it
        let outer = self.env.clone();
        let left = self.lower_items(body_of(c))?;
        self.env = outer;
        if !left.is_empty() {
            return unsup("unused data in a body");
        }
        Ok(())
    }

    fn lower_if<'i>(&mut self, c: &Command, pend: Vec<Blk<'i>>) -> R<Vec<Blk<'i>>> {
        let cv = match one(&pend[0])? {
            JV::Bool(v) => v,
            _ => return unsup("if"),
        };
        let then_b = self.b.create_block();
        let merge = self.b.create_block();
        let c8 = self.b.ins().icmp_imm(IntCC::NotEqual, cv, 0);
        self.b.ins().brif(c8, then_b, &[], merge, &[]);
        self.b.switch_to_block(then_b);
        let saved = self.env.clone();
        self.cond_depth += 1;
        self.lower_body(c)?;
        self.cond_depth -= 1;
        self.env = saved;
        self.b.ins().jump(merge, &[]);
        self.b.switch_to_block(merge);
        Ok(vec![])
    }

    fn lower_loop<'i>(&mut self, c: &Command, pend: Vec<Blk<'i>>) -> R<Vec<Blk<'i>>> {
        let max = match one(&pend[1])? {
            JV::Int(v) => v,
            _ => return unsup("loop limit"),
        };
        let head = self.b.create_block();
        let test = self.b.create_block();
        let body_b = self.b.create_block();
        let done = self.b.create_block();
        self.b.append_block_param(head, types::I64);
        let zero = self.iconst(0);
        self.b.ins().jump(head, &[zero]);
        self.b.switch_to_block(head);
        let k = self.b.block_params(head)[0];
        let more = self.b.ins().icmp(IntCC::SignedLessThan, k, max);
        self.b.ins().brif(more, test, &[], done, &[]);
        self.b.switch_to_block(test);
        let mark = self.mark();
        let cond = match pend[0].lazy {
            Some(db) => one(&self.eval_block(db)?)?,
            None => one(&pend[0])?,
        };
        let cv = match cond {
            JV::Bool(v) => v,
            _ => return unsup("loop condition"),
        };
        self.b.ins().brif(cv, body_b, &[], done, &[]);
        self.b.switch_to_block(body_b);
        let saved = self.env.clone();
        self.lower_body(c)?;
        self.env = saved;
        self.release(mark);
        let k2 = self.b.ins().iadd_imm(k, 1);
        self.b.ins().jump(head, &[k2]);
        self.b.switch_to_block(done);
        Ok(vec![])
    }

    /// The list that /each and /fold go through: how many items, and how to get one.
    fn source(&mut self, v: JV) -> R<(T, Value, JV)> {
        match v {
            JV::Range(lo, hi, sp) => Ok((INT, self.count_of_range(lo, hi), JV::Range(lo, hi, sp))),
            JV::List(t, h) => Ok((item_of(t)?, self.call1("rt_list_len", &[h]), JV::List(t, h))),
            _ => unsup("going through something that is not a list"),
        }
    }

    fn item(&mut self, t: T, src: &JV, k: Value) -> R<JV> {
        match src {
            JV::Range(lo, _, _) => Ok(JV::Int(self.b.ins().iadd(*lo, k))),
            JV::List(_, h) => {
                let bits = self.call1("rt_list_get", &[*h, k]);
                Ok(self.from_bits(t, bits))
            }
            _ => unsup("an item"),
        }
    }

    /// Lowers one branch and jumps to `done`, passing the value of /give\\ if there is one.
    fn lower_branch(&mut self, b: &Command, done: ir::Block, result: &mut Option<T>) -> R<()> {
        let body = body_of(b);
        let gives = matches!(body.last(), Some(Item::Cmd(g)) if g.name == "give");
        let saved = self.env.clone();
        self.cond_depth += 1;
        if gives {
            let left = self.lower_items(&body[..body.len() - 1])?;
            if left.len() != 1 {
                return unsup("/give\\ without one value");
            }
            let v = one(&left[0])?;
            let t = match v.ty() {
                Some(t) => t,
                None => return unsup("a value without a type"),
            };
            if result.is_none() {
                self.b.append_block_param(done, clif_ty(t));
                *result = Some(t);
            }
            let x = self.raw(&v)?;
            self.b.ins().jump(done, &[x]);
        } else {
            self.lower_body(b)?;
            self.b.ins().jump(done, &[]);
        }
        self.cond_depth -= 1;
        self.env = saved;
        Ok(())
    }

    fn joined<'i>(&mut self, done: ir::Block, result: Option<T>) -> Vec<Blk<'i>> {
        self.b.switch_to_block(done);
        match result {
            Some(t) => {
                let v = self.b.block_params(done)[0];
                vec![blk(JV::of(t, v))]
            }
            None => vec![],
        }
    }

    fn lower_pick<'i>(&mut self, c: &Command, pend: Vec<Blk<'i>>) -> R<Vec<Blk<'i>>> {
        let cv = match one(&pend[0])? {
            JV::Bool(v) => v,
            _ => return unsup("pick"),
        };
        let (yes, no) = match c.body.as_deref() {
            Some([Item::Cmd(y), Item::Cmd(n)]) => (y, n),
            _ => return unsup("/pick\\ without two branches"),
        };
        let yes_b = self.b.create_block();
        let no_b = self.b.create_block();
        let done = self.b.create_block();
        let c8 = self.b.ins().icmp_imm(IntCC::NotEqual, cv, 0);
        self.b.ins().brif(c8, yes_b, &[], no_b, &[]);
        let mut result = None;
        self.b.switch_to_block(yes_b);
        self.lower_branch(yes, done, &mut result)?;
        self.b.switch_to_block(no_b);
        self.lower_branch(no, done, &mut result)?;
        Ok(self.joined(done, result))
    }

    fn lower_match<'i>(&mut self, c: &Command, pend: Vec<Blk<'i>>) -> R<Vec<Blk<'i>>> {
        let (h, id) = match one(&pend[0])? {
            JV::Obj(T::One(Base::Named(id)), h) => (h, id),
            _ => return unsup("/match\\ on something else"),
        };
        let tag = self.call1("rt_tag", &[h]);
        let done = self.b.create_block();
        let mut result = None;
        let branches: Vec<&Item> = c.body.iter().flatten().collect();
        for (n, it) in branches.iter().enumerate() {
            let b = match it {
                Item::Cmd(b) => b,
                _ => return unsup("a branch"),
            };
            let (kind, var) = match b.name.split_once(':') {
                Some(x) => x,
                None => return unsup("a branch"),
            };
            let (i, t) = match part_of(id, &kind[1..]) {
                Some(x) => x,
                None => return unsup("an unknown kind"),
            };
            // every kind has a branch, so the last one needs no test
            let next = if n + 1 < branches.len() {
                let yes = self.b.create_block();
                let no = self.b.create_block();
                let same = self.b.ins().icmp_imm(IntCC::Equal, tag, i as i64);
                self.b.ins().brif(same, yes, &[], no, &[]);
                self.b.switch_to_block(yes);
                Some(no)
            } else {
                None
            };
            let bits = self.call1("rt_payload", &[h]);
            let x = self.from_bits(t, bits);
            let old = self.env.insert(var.to_string(), x);
            self.lower_branch(b, done, &mut result)?;
            match old {
                Some(o) => self.env.insert(var.to_string(), o),
                None => self.env.remove(var),
            };
            if let Some(no) = next {
                self.b.switch_to_block(no);
            }
        }
        Ok(self.joined(done, result))
    }

    fn lower_carry<'i>(&mut self, c: &Command, pend: Vec<Blk<'i>>) -> R<Vec<Blk<'i>>> {
        // what drives the rounds: a list, the lines of a file, or a condition
        let chosen = c.name.split_once('>').map(|x| x.1.to_string());
        let head_name = c.name.split('>').next().unwrap_or_default();
        let item_name = head_name.split_once(':').map(|x| x.1.to_string());
        let cmd: &'static Command = Box::leak(Box::new(Command { name: c.name.clone(), span: c.span.clone(), body: None }));
        let cmd = self.iconst(cmd as *const Command as i64);
        let list = if c.name.starts_with("carry:") { Some(self.source(one(&pend[0])?)?) } else { None };
        let file = if c.name.starts_with("file.") {
            let path = one(&pend[0])?;
            let path = self.raw(&path)?;
            Some(self.call1("rt_open", &[path, cmd]))
        } else {
            None
        };
        let mut names = Vec::new();
        let mut tys = Vec::new();
        let mut start = Vec::new();
        for b in &pend[1..] {
            let (name, v) = match (b.names.get(0), b.vals.get(1)) {
                (Some(Some(n)), Some(v)) => (n.clone(), v.clone()),
                _ => return unsup("a carried value without a name"),
            };
            tys.push(match v.ty() {
                Some(t) => t,
                None => return unsup("a carried value without a type"),
            });
            start.push(self.raw(&v)?);
            names.push(name);
        }
        let in_table = |t: T| !matches!(t, T::One(Base::Int | Base::Float | Base::Bool));
        let mark = self.mark();
        let head = self.b.create_block();
        let body_b = self.b.create_block();
        let done = self.b.create_block();
        self.b.append_block_param(head, types::I64);
        for t in &tys {
            self.b.append_block_param(head, clif_ty(*t));
        }
        let zero = self.iconst(0);
        let mut first = vec![zero];
        first.extend(&start);
        self.b.ins().jump(head, &first);
        self.b.switch_to_block(head);
        let p: Vec<Value> = self.b.block_params(head).to_vec();
        let k = p[0];
        let saved = self.env.clone();
        for i in 0..names.len() {
            self.env.insert(names[i].clone(), JV::of(tys[i], p[i + 1]));
        }
        if let Some((et, count, src)) = list {
            let more = self.b.ins().icmp(IntCC::SignedLessThan, k, count);
            self.b.ins().brif(more, body_b, &[], done, &[]);
            self.b.switch_to_block(body_b);
            let x = self.item(et, &src, k)?;
            self.env.insert(item_name.unwrap_or_default(), x);
        } else if let Some(id) = file {
            let line = self.call1("rt_next_line", &[id, cmd]);
            let more = self.b.ins().icmp_imm(IntCC::SignedGreaterThanOrEqual, line, 0);
            self.b.ins().brif(more, body_b, &[], done, &[]);
            self.b.switch_to_block(body_b);
            self.env.insert(item_name.unwrap_or_default(), JV::Text(line));
        } else {
            let cond = match pend[0].lazy {
                Some(db) => one(&self.eval_block(db)?)?,
                None => return unsup("/while.carry\\ without a condition"),
            };
            let cv = match cond {
                JV::Bool(v) => v,
                _ => return unsup("loop condition"),
            };
            let go = self.b.create_block();
            let stuck = self.b.create_block();
            self.b.ins().brif(cv, go, &[], done, &[]);
            self.b.switch_to_block(go);
            // a safety net: a condition that never turns false must not hang forever
            let fine = self.b.ins().icmp_imm(IntCC::SignedLessThan, k, 1_000_000_000);
            self.b.ins().brif(fine, body_b, &[], stuck, &[]);
            self.b.switch_to_block(stuck);
            self.call_rt("rt_forever", &[cmd]);
            self.b.ins().jump(body_b, &[]);
            self.b.switch_to_block(body_b);
        }
        let body = body_of(c);
        let left = self.lower_items(&body[..body.len().saturating_sub(1)])?;
        if left.len() != names.len() {
            return unsup("/next\\ with the wrong number of values");
        }
        let mut next = Vec::new();
        for b in &left {
            let v = one(b)?;
            next.push(self.raw(&v)?);
        }
        // drop everything this round made, except what is carried on
        let held: Vec<usize> = (0..tys.len()).filter(|&i| in_table(tys[i])).collect();
        match held.as_slice() {
            [] => self.release(mark),
            [a] => next[*a] = self.release_keep(mark, next[*a]),
            [a, b] => {
                let first = self.call1("rt_release_keep2", &[mark, next[*a], next[*b]]);
                next[*a] = first;
                next[*b] = self.b.ins().iadd_imm(first, 1);
            }
            many => {
                for &i in many {
                    self.call_rt("rt_keep_push", &[next[i]]);
                }
                let first = self.call1("rt_keep_commit", &[mark]);
                for (n, &i) in many.iter().enumerate() {
                    next[i] = self.b.ins().iadd_imm(first, n as i64);
                }
            }
        }
        self.env = saved;
        let k2 = self.b.ins().iadd_imm(k, 1);
        let mut again = vec![k2];
        again.extend(&next);
        self.b.ins().jump(head, &again);
        self.b.switch_to_block(done);
        let out = match &chosen {
            Some(n) => match names.iter().position(|x| x == n) {
                Some(i) => i,
                None => return unsup("/carry\\ result is not a carried name"),
            },
            None => names.len() - 1,
        };
        Ok(vec![blk(JV::of(tys[out], p[out + 1]))])
    }

    fn lower_repeat<'i>(&mut self, c: &Command, pend: Vec<Blk<'i>>) -> R<Vec<Blk<'i>>> {
        let n = match one(&pend[0])? {
            JV::Int(v) => v,
            _ => return unsup("repeat"),
        };
        let var = c.name[7..].to_string();
        let head = self.b.create_block();
        let body_b = self.b.create_block();
        let done = self.b.create_block();
        self.b.append_block_param(head, types::I64);
        let zero = self.iconst(0);
        self.b.ins().jump(head, &[zero]);
        self.b.switch_to_block(head);
        let k = self.b.block_params(head)[0];
        let cond = self.b.ins().icmp(IntCC::SignedLessThan, k, n);
        self.b.ins().brif(cond, body_b, &[], done, &[]);
        self.b.switch_to_block(body_b);
        let saved = self.env.clone();
        self.env.insert(var, JV::Int(k));
        let mark = self.mark();
        self.lower_body(c)?;
        self.release(mark);
        self.env = saved;
        let k2 = self.b.ins().iadd_imm(k, 1);
        self.b.ins().jump(head, &[k2]);
        self.b.switch_to_block(done);
        Ok(vec![])
    }

    fn lower_each<'i>(&mut self, c: &Command, pend: Vec<Blk<'i>>) -> R<Vec<Blk<'i>>> {
        let (et, count, src) = self.source(one(&pend[0])?)?;
        let var = c.name[5..].to_string();
        let head = self.b.create_block();
        let body_b = self.b.create_block();
        let done = self.b.create_block();
        self.b.append_block_param(head, types::I64);
        let zero = self.iconst(0);
        self.b.ins().jump(head, &[zero]);
        self.b.switch_to_block(head);
        let k = self.b.block_params(head)[0];
        let cond = self.b.ins().icmp(IntCC::SignedLessThan, k, count);
        self.b.ins().brif(cond, body_b, &[], done, &[]);
        self.b.switch_to_block(body_b);
        let saved = self.env.clone();
        let mark = self.mark();
        let x = self.item(et, &src, k)?;
        self.env.insert(var, x);
        self.lower_body(c)?;
        self.release(mark);
        self.env = saved;
        let k2 = self.b.ins().iadd_imm(k, 1);
        self.b.ins().jump(head, &[k2]);
        self.b.switch_to_block(done);
        Ok(vec![])
    }

    fn lower_fold<'i>(&mut self, c: &Command, pend: Vec<Blk<'i>>) -> R<Vec<Blk<'i>>> {
        let (et, count, src) = self.source(one(&pend[0])?)?;
        let start = one(&pend[1])?;
        let t = match start.ty() {
            Some(t) => t,
            None => return unsup("fold without a start value"),
        };
        let parts: Vec<String> = c.name[5..].split(':').map(|s| s.to_string()).collect();
        let head = self.b.create_block();
        let body_b = self.b.create_block();
        let done = self.b.create_block();
        self.b.append_block_param(head, types::I64);
        self.b.append_block_param(head, clif_ty(t));
        let zero = self.iconst(0);
        let sv = self.raw(&start)?;
        let mark = self.mark();
        self.b.ins().jump(head, &[zero, sv]);
        self.b.switch_to_block(head);
        let k = self.b.block_params(head)[0];
        let acc = self.b.block_params(head)[1];
        let cond = self.b.ins().icmp(IntCC::SignedLessThan, k, count);
        self.b.ins().brif(cond, body_b, &[], done, &[]);
        self.b.switch_to_block(body_b);
        let x = self.item(et, &src, k)?;
        let saved = self.env.clone();
        let saved_out = self.out.take();
        self.env.insert(parts[0].clone(), JV::of(t, acc));
        self.env.insert(parts[1].clone(), x);
        self.lower_body(c)?;
        let new_acc = match self.out.take() {
            Some(v) if v.ty() == Some(t) => self.raw(&v)?,
            _ => return unsup("a fold body without a usable /out\\"),
        };
        let new_acc = if !matches!(t, T::One(Base::Int | Base::Float | Base::Bool)) {
            self.release_keep(mark, new_acc)
        } else {
            self.release(mark);
            new_acc
        };
        self.out = saved_out;
        self.env = saved;
        let k2 = self.b.ins().iadd_imm(k, 1);
        self.b.ins().jump(head, &[k2, new_acc]);
        self.b.switch_to_block(done);
        Ok(vec![blk(JV::of(t, acc))])
    }

    fn lower_call<'i>(&mut self, c: &Command, pend: Vec<Blk<'i>>) -> R<Vec<Blk<'i>>> {
        let info = match self.funcs.get(c.name.as_str()) {
            Some(i) => i.clone(),
            None => return unsup("a function that is not compiled"),
        };
        let mut args: Vec<Value> = Vec::new();
        for (i, b) in pend.iter().enumerate() {
            let v = one(b)?;
            if v.ty() != Some(info.params[i]) {
                return unsup("a function argument of another type");
            }
            args.push(self.raw(&v)?);
        }
        // at most 3 functions inside each other, so the code cannot blow up
        if let Some((names, body)) = info.inline.as_ref().filter(|_| INLINED.load(Ordering::Relaxed) < 3) {
            // a function sees only its parameters, here too
            let env = names.iter().cloned().zip(info.params.iter().zip(&args).map(|(t, a)| JV::of(*t, *a))).collect();
            let saved_env = std::mem::replace(&mut self.env, env);
            let saved_out = self.out.take();
            let saved_depth = std::mem::replace(&mut self.cond_depth, 0);
            INLINED.fetch_add(1, Ordering::Relaxed);
            self.lower_items(body)?;
            INLINED.fetch_sub(1, Ordering::Relaxed);
            let v = self.out.take();
            self.env = saved_env;
            self.out = saved_out;
            self.cond_depth = saved_depth;
            return match v {
                Some(v) if v.ty() == Some(info.ret) => {
                    let x = self.raw(&v)?;
                    Ok(vec![blk(JV::of(info.ret, x))])
                }
                _ => unsup("a function result of another type"),
            };
        }
        let fr = self.module.declare_func_in_func(info.id, self.b.func);
        let inst = self.b.ins().call(fr, &args);
        let r = self.b.inst_results(inst)[0];
        Ok(vec![blk(JV::of(info.ret, r))])
    }
}

// ------------------------------------------------------------------
// driver
// ------------------------------------------------------------------

pub struct Compiled {
    _module: JITModule,
    main: *const u8,
}

impl Compiled {
    /// Runs the program. Output goes to stdout (or is kept, in capture mode).
    pub fn run(&self) {
        let f: extern "C" fn() = unsafe { std::mem::transmute(self.main) };
        f();
        flush_out();
    }
}

/// Runs a program in capture mode and returns what it printed (used by tests).
pub fn run_to_string(items: &[Item]) -> R<String> {
    CAPTURE.with(|c| *c.borrow_mut() = true);
    OUT.with(|o| o.borrow_mut().clear());
    let compiled = compile(items, "program.cqs", &[]);
    let result = match compiled {
        Ok(c) => {
            c.run();
            let out = OUT.with(|o| String::from_utf8_lossy(&o.borrow()).to_string());
            Ok(out)
        }
        Err(e) => Err(e),
    };
    CAPTURE.with(|c| *c.borrow_mut() = false);
    result
}

fn literal_type(db: &DataBlock) -> Option<T> {
    match &db.block {
        Block::Atoms(atoms) if atoms.len() == 1 => atom_type(&atoms[0].atom),
        _ => None,
    }
}

const RT: &[(&str, &[ir::Type], Option<ir::Type>)] = &[
    ("rt_print_int", &[types::I64], None),
    ("rt_print_float", &[types::F64], None),
    ("rt_print_bool", &[types::I64], None),
    ("rt_nl", &[], None),
    ("rt_keep_push", &[types::I64], None),
    ("rt_keep_commit", &[types::I64], Some(types::I64)),
    ("rt_still_used", &[types::I64], None),
    ("rt_drop_text", &[types::I64], None),
    ("rt_list_part", &[types::I64, types::I64, types::I64, types::I64], Some(types::I64)),
    ("rt_text_len", &[types::I64], Some(types::I64)),
    ("rt_forever", &[types::I64], None),
    ("rt_skip", &[types::I64, types::I64, types::I64, types::I64], Some(types::I64)),
    ("rt_open", &[types::I64, types::I64], Some(types::I64)),
    ("rt_next_line", &[types::I64, types::I64], Some(types::I64)),
    ("rt_release_keep2", &[types::I64, types::I64, types::I64], Some(types::I64)),
    ("rt_at", &[types::I64, types::I64, types::I64], Some(types::I64)),
    ("rt_add_int", &[types::I64, types::I64], Some(types::I64)),
    ("rt_add_table", &[types::I64, types::I64], Some(types::I64)),
    ("rt_part", &[types::I64, types::I64, types::I64, types::I64], Some(types::I64)),
    ("rt_text_eq", &[types::I64, types::I64], Some(types::I64)),
    ("rt_has", &[types::I64, types::I64], Some(types::I64)),
    ("rt_enter", &[types::I64, types::I64], None),
    ("rt_leave", &[types::I64], None),
    ("rt_make_record", &[], Some(types::I64)),
    ("rt_make_variant", &[types::I64], Some(types::I64)),
    ("rt_field", &[types::I64, types::I64], Some(types::I64)),
    ("rt_tag", &[types::I64], Some(types::I64)),
    ("rt_payload", &[types::I64], Some(types::I64)),
    ("rt_range", &[types::I64, types::I64, types::I64, types::I64, types::I64], Some(types::I64)),
    ("rt_print_value", &[types::I64], None),
    ("rt_list_len", &[types::I64], Some(types::I64)),
    ("rt_list_get", &[types::I64, types::I64], Some(types::I64)),
    ("rt_arg", &[], None),
    ("rt_push_int", &[types::I64], None),
    ("rt_push_float", &[types::F64], None),
    ("rt_push_bool", &[types::I64], None),
    ("rt_push_table", &[types::I64], None),
    ("rt_builtin", &[types::I64], Some(types::I64)),
    ("rt_mark", &[], Some(types::I64)),
    ("rt_release", &[types::I64], None),
    ("rt_release_keep", &[types::I64, types::I64], Some(types::I64)),
    ("rt_fail", &[types::I64, types::I64, types::I64, types::I64], None),
    ("rt_pow_int", &[types::I64, types::I64, types::I64, types::I64, types::I64], Some(types::I64)),
    ("rt_pow_float", &[types::F64, types::F64, types::I64, types::I64, types::I64], Some(types::F64)),
    ("rt_sqrt", &[types::F64, types::I64, types::I64, types::I64], Some(types::F64)),
    ("rt_abs_int", &[types::I64, types::I64, types::I64, types::I64], Some(types::I64)),
    ("rt_range_check", &[types::I64, types::I64, types::I64, types::I64, types::I64], None),
];

pub fn compile(items: &[Item], file: &str, lines: &[String]) -> R<Compiled> {
    SRC.with(|s| *s.borrow_mut() = Some((file.to_string(), lines.to_vec())));
    let attempt = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| compile_inner(items)));
    match attempt {
        Ok(r) => r,
        Err(_) => Err(JitError::Internal("the JIT could not start on this system".to_string())),
    }
}

fn compile_inner(items: &[Item]) -> R<Compiled> {
    declare(items)?;
    TOP_DROPS.with(|d| {
        *d.borrow_mut() = items.iter().filter_map(|i| match i {
            Item::Cmd(c) if c.name == "drop" => Some(c as *const Command as usize),
            _ => None,
        }).collect();
    });
    TABLE.with(|t| {
        let mut t = t.borrow_mut();
        t.clear();
        t.extend((0..128u8).map(|b| Val::Text((b as char).to_string().into())));
        TOP.store(128, Ordering::Relaxed);
        forget_view_from(0);
    });
    ARGS.with(|a| a.borrow_mut().clear());
    DEPTH.with(|d| d.borrow_mut().clear());
    FILES.with(|f| f.borrow_mut().clear());
    INLINED.store(0, Ordering::Relaxed);
    let mut flags = settings::builder();
    flags.set("opt_level", "speed").map_err(|e| JitError::Internal(e.to_string()))?;
    if !cfg!(debug_assertions) {
        flags.set("enable_verifier", "false").map_err(|e| JitError::Internal(e.to_string()))?;
    }
    let isa = cranelift_native::builder()
        .map_err(|e| JitError::Internal(e.to_string()))?
        .finish(settings::Flags::new(flags))
        .map_err(|e| JitError::Internal(e.to_string()))?;
    let mut jb = JITBuilder::with_isa(isa, cranelift_module::default_libcall_names());
    jb.symbol("rt_print_int", rt_print_int as *const u8);
    jb.symbol("rt_print_float", rt_print_float as *const u8);
    jb.symbol("rt_print_bool", rt_print_bool as *const u8);
    jb.symbol("rt_nl", rt_nl as *const u8);
    jb.symbol("rt_keep_push", rt_keep_push as *const u8);
    jb.symbol("rt_keep_commit", rt_keep_commit as *const u8);
    jb.symbol("rt_still_used", rt_still_used as *const u8);
    jb.symbol("rt_drop_text", rt_drop_text as *const u8);
    jb.symbol("rt_list_part", rt_list_part as *const u8);
    jb.symbol("rt_text_len", rt_text_len as *const u8);
    jb.symbol("rt_forever", rt_forever as *const u8);
    jb.symbol("rt_skip", rt_skip as *const u8);
    jb.symbol("rt_open", rt_open as *const u8);
    jb.symbol("rt_next_line", rt_next_line as *const u8);
    jb.symbol("rt_release_keep2", rt_release_keep2 as *const u8);
    jb.symbol("rt_at", rt_at as *const u8);
    jb.symbol("rt_add_int", rt_add_int as *const u8);
    jb.symbol("rt_add_table", rt_add_table as *const u8);
    jb.symbol("rt_part", rt_part as *const u8);
    jb.symbol("rt_text_eq", rt_text_eq as *const u8);
    jb.symbol("rt_has", rt_has as *const u8);
    jb.symbol("rt_enter", rt_enter as *const u8);
    jb.symbol("rt_leave", rt_leave as *const u8);
    jb.symbol("rt_make_record", rt_make_record as *const u8);
    jb.symbol("rt_make_variant", rt_make_variant as *const u8);
    jb.symbol("rt_field", rt_field as *const u8);
    jb.symbol("rt_tag", rt_tag as *const u8);
    jb.symbol("rt_payload", rt_payload as *const u8);
    jb.symbol("rt_range", rt_range as *const u8);
    jb.symbol("rt_print_value", rt_print_value as *const u8);
    jb.symbol("rt_list_len", rt_list_len as *const u8);
    jb.symbol("rt_list_get", rt_list_get as *const u8);
    jb.symbol("rt_arg", rt_arg as *const u8);
    jb.symbol("rt_push_int", rt_push_int as *const u8);
    jb.symbol("rt_push_float", rt_push_float as *const u8);
    jb.symbol("rt_push_bool", rt_push_bool as *const u8);
    jb.symbol("rt_push_table", rt_push_table as *const u8);
    jb.symbol("rt_builtin", rt_builtin as *const u8);
    jb.symbol("rt_mark", rt_mark as *const u8);
    jb.symbol("rt_release", rt_release as *const u8);
    jb.symbol("rt_release_keep", rt_release_keep as *const u8);
    jb.symbol("rt_fail", rt_fail as *const u8);
    jb.symbol("rt_pow_int", rt_pow_int as *const u8);
    jb.symbol("rt_pow_float", rt_pow_float as *const u8);
    jb.symbol("rt_sqrt", rt_sqrt as *const u8);
    jb.symbol("rt_abs_int", rt_abs_int as *const u8);
    jb.symbol("rt_range_check", rt_range_check as *const u8);
    let mut module = JITModule::new(jb);

    let mut rt: HashMap<&'static str, FuncId> = HashMap::new();
    for (name, params, ret) in RT {
        let mut sig = module.make_signature();
        for p in params.iter() {
            sig.params.push(AbiParam::new(*p));
        }
        if let Some(r) = ret {
            sig.returns.push(AbiParam::new(*r));
        }
        let id = module
            .declare_function(name, Linkage::Import, &sig)
            .map_err(|e| JitError::Internal(e.to_string()))?;
        rt.insert(name, id);
    }

    // functions first, in the order they are written
    let mut funcs: HashMap<String, FuncInfo> = HashMap::new();
    let mut last_cmd: isize = -1;
    for (idx, it) in items.iter().enumerate() {
        if let Item::Cmd(c) = it {
            if c.name.starts_with("def:") {
                let (fname, limit) = match c.name[4..].split_once(':') {
                    Some((n, l)) => (n.to_string(), l.trim_end_matches('^').parse::<i64>().ok()),
                    None => (c.name[4..].to_string(), None),
                };
                let mut params: Vec<(String, T)> = Vec::new();
                for p in &items[(last_cmd + 1) as usize..idx] {
                    if let Item::Data(db) = p {
                        if let Block::Atoms(atoms) = &db.block {
                            if atoms.len() == 2 {
                                if let Atom::Name(n) = &atoms[0].atom {
                                    let shape = match &atoms[1].atom {
                                        Atom::Name(s) => decl_id(&s[1..]).map(|id| T::One(Base::Named(id))),
                                        _ => None,
                                    };
                                    let t = match shape.or_else(|| atom_type(&atoms[1].atom)) {
                                        Some(t) => t,
                                        None => return unsup("a function parameter without a type"),
                                    };
                                    params.push((n.clone(), t));
                                    continue;
                                }
                            }
                        }
                    }
                    return unsup("an unusual function parameter");
                }
                let body = body_of(c);
                let ret = match (body.len().checked_sub(2).map(|i| &body[i]), body.last()) {
                    (Some(Item::Data(ex)), Some(Item::Cmd(o))) if o.name == "out" => match literal_type(ex) {
                        Some(t) => t,
                        None => return unsup("a function without a result type"),
                    },
                    _ => return unsup("a function body without /out\\"),
                };
                let mut sig = module.make_signature();
                for (_, t) in &params {
                    sig.params.push(AbiParam::new(clif_ty(*t)));
                }
                sig.returns.push(AbiParam::new(clif_ty(ret)));
                let id = module
                    .declare_function(&format!("couqs_fn_{}", funcs.len()), Linkage::Local, &sig)
                    .map_err(|e| JitError::Internal(e.to_string()))?;
                // known before its body is compiled, so that it can call itself
                let inline = match limit {
                    None => Some((params.iter().map(|p| p.0.clone()).collect(), std::rc::Rc::new(body.to_vec()))),
                    Some(_) => None,
                };
                funcs.insert(format!("`{}", &fname[1..]), FuncInfo { id, params: params.iter().map(|p| p.1).collect(), ret, inline });
                let guard: Option<(*const Command, i64)> = limit.map(|l| {
                    let cmd = Box::leak(Box::new(Command { name: fname.clone(), span: c.span.clone(), body: None }));
                    (cmd as *const Command, l)
                });
                let mut ctx = module.make_context();
                ctx.func.signature = sig.clone();
                let mut fbc = FunctionBuilderContext::new();
                {
                    let mut b = FunctionBuilder::new(&mut ctx.func, &mut fbc);
                    let entry = b.create_block();
                    b.append_block_params_for_function_params(entry);
                    b.switch_to_block(entry);
                    let mut env = HashMap::new();
                    for (i, (n, t)) in params.iter().enumerate() {
                        let v = b.block_params(entry)[i];
                        env.insert(n.clone(), JV::of(*t, v));
                    }
                    let mut lw = Lower { b, module: &mut module, rt: &rt, funcs: &funcs, env, out: None, cond_depth: 0 };
                    if let Some((cmd, l)) = guard {
                        let p = lw.iconst(cmd as i64);
                        let l = lw.iconst(l);
                        lw.call_rt("rt_enter", &[p, l]);
                    }
                    let left = lw.lower_items(body)?;
                    if !left.is_empty() {
                        return unsup("unused data in a function");
                    }
                    let v = match lw.out.take() {
                        Some(v) if v.ty() == Some(ret) => lw.raw(&v)?,
                        _ => return unsup("a function result of another type"),
                    };
                    if let Some((cmd, _)) = guard {
                        let p = lw.iconst(cmd as i64);
                        lw.call_rt("rt_leave", &[p]);
                    }
                    lw.b.ins().return_(&[v]);
                    lw.b.seal_all_blocks();
                    lw.b.finalize();
                }
                module
                    .define_function(id, &mut ctx)
                    .map_err(|e| JitError::Internal(e.to_string()))?;
                module.clear_context(&mut ctx);
            }
            last_cmd = idx as isize;
        }
    }

    // main
    let sig = module.make_signature();
    let main_id = module
        .declare_function("couqs_main", Linkage::Export, &sig)
        .map_err(|e| JitError::Internal(e.to_string()))?;
    let mut ctx = module.make_context();
    ctx.func.signature = sig.clone();
    let mut fbc = FunctionBuilderContext::new();
    {
        let mut b = FunctionBuilder::new(&mut ctx.func, &mut fbc);
        let entry = b.create_block();
        b.switch_to_block(entry);
        let mut lw = Lower { b, module: &mut module, rt: &rt, funcs: &funcs, env: HashMap::new(), out: None, cond_depth: 0 };
        let left = lw.lower_items(items)?;
        if !left.is_empty() {
            return unsup("unused data at the top level");
        }
        lw.b.ins().return_(&[]);
        lw.b.seal_all_blocks();
        lw.b.finalize();
    }
    module
        .define_function(main_id, &mut ctx)
        .map_err(|e| JitError::Internal(e.to_string()))?;
    module.clear_context(&mut ctx);
    module.finalize_definitions().map_err(|e| JitError::Internal(e.to_string()))?;
    let main = module.get_finalized_function(main_id);
    // everything in the table so far was written in the program and stays
    FIXED.store(TOP.load(Ordering::Relaxed), Ordering::Relaxed);
    Ok(Compiled { _module: module, main })
}
