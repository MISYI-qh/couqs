// couqs JIT compiler: turns a checked program into machine code (Cranelift).
//
// Stage 1 covers the numeric core: whole numbers, decimals and booleans,
// arithmetic, comparisons, names, /if\, /repeat, /each and /fold over ranges,
// functions, /print\ and /nl\. A program that uses anything else (texts that
// are built at run time, lists, input, files...) is reported as `Unsupported`
// and the caller runs it with the interpreter instead.

use crate::error::{mk, render, Span};
use crate::parser::{Atom, Block, Command, DataBlock, Item};
use cranelift_codegen::ir::condcodes::{FloatCC, IntCC};
use cranelift_codegen::ir::{self, types, AbiParam, InstBuilder, Value};
use cranelift_codegen::settings::{self, Configurable};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
use cranelift_jit::{JITBuilder, JITModule};
use cranelift_module::{FuncId, Linkage, Module};
use std::cell::RefCell;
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

// Texts live in a table and the generated code passes their positions around.
// Loops cut the table back after every round, so memory does not pile up.
thread_local! {
    static TEXTS: RefCell<Vec<String>> = RefCell::new(Vec::new());
}

fn keep(s: String) -> i64 {
    TEXTS.with(|t| {
        let mut t = t.borrow_mut();
        t.push(s);
        (t.len() - 1) as i64
    })
}

fn text(h: i64) -> String {
    TEXTS.with(|t| t.borrow()[h as usize].clone())
}

extern "C" fn rt_text_lit(ptr: i64, len: i64) -> i64 {
    let bytes = unsafe { std::slice::from_raw_parts(ptr as *const u8, len as usize) };
    keep(String::from_utf8_lossy(bytes).into_owned())
}

extern "C" fn rt_print_text(h: i64) {
    TEXTS.with(|t| emit(t.borrow()[h as usize].as_bytes()));
}

extern "C" fn rt_join2(a: i64, b: i64) -> i64 {
    keep(text(a) + &text(b))
}

extern "C" fn rt_text_eq(a: i64, b: i64) -> i64 {
    TEXTS.with(|t| {
        let t = t.borrow();
        (t[a as usize] == t[b as usize]) as i64
    })
}

extern "C" fn rt_has(a: i64, b: i64) -> i64 {
    text(a).contains(text(b).as_str()) as i64
}

extern "C" fn rt_len(h: i64) -> i64 {
    TEXTS.with(|t| t.borrow()[h as usize].chars().count() as i64)
}

extern "C" fn rt_up(h: i64) -> i64 {
    keep(text(h).to_uppercase())
}

extern "C" fn rt_low(h: i64) -> i64 {
    keep(text(h).to_lowercase())
}

extern "C" fn rt_trim(h: i64) -> i64 {
    keep(text(h).trim().to_string())
}

extern "C" fn rt_int_text(v: i64) -> i64 {
    keep(v.to_string())
}

extern "C" fn rt_float_text(v: f64) -> i64 {
    keep(format!("{:?}", v))
}

extern "C" fn rt_bool_text(v: i64) -> i64 {
    keep(if v != 0 { "?1" } else { "?0" }.to_string())
}

extern "C" fn rt_mark() -> i64 {
    TEXTS.with(|t| t.borrow().len() as i64)
}

extern "C" fn rt_release(mark: i64) {
    TEXTS.with(|t| t.borrow_mut().truncate(mark as usize));
}

// like rt_release, but the text carried by /fold survives
extern "C" fn rt_release_keep(mark: i64, h: i64) -> i64 {
    let s = text(h);
    rt_release(mark);
    keep(s)
}

extern "C" fn rt_nl() {
    emit(b"\n");
}

fn fail_with(code: &str, wrong: &str, why: &str, fix: &str, line: i64, col: i64, len: i64) {
    let span = Span::new(line as usize, col as usize, len as usize);
    let err = mk(code, &span, wrong, why, "a valid value", fix);
    flush_out();
    let (file, lines) = SRC.with(|s| s.borrow().clone().unwrap_or((String::from("program.cqs"), Vec::new())));
    eprintln!();
    eprint!("{}", render(&file, &lines, &err));
    std::process::exit(1);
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

extern "C" fn rt_range_check(lo: i64, hi: i64, line: i64, col: i64, len: i64) {
    let size = if lo <= hi { hi as i128 - lo as i128 + 1 } else { 0 };
    if size > 10_000_000 {
        fail_with(
            "E916",
            &format!("a range of {} numbers is too big", size),
            "a range is built in memory, and couqs allows at most 10 million numbers",
            "use a smaller range",
            line,
            col,
            len,
        );
    }
}

// ------------------------------------------------------------------
// lowering
// ------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Debug)]
enum T {
    Int,
    Float,
    Bool,
    Text,
}

#[derive(Clone)]
enum JV {
    Int(Value),
    Float(Value),
    Bool(Value),
    Text(Value),
    /// a name that has no value here (parameter blocks of /def)
    Nothing,
    Range(Value, Value),
}

impl JV {
    fn ty(&self) -> Option<T> {
        match self {
            JV::Int(_) => Some(T::Int),
            JV::Float(_) => Some(T::Float),
            JV::Bool(_) => Some(T::Bool),
            JV::Text(_) => Some(T::Text),
            _ => None,
        }
    }
    fn val(&self) -> Option<Value> {
        match self {
            JV::Int(v) | JV::Float(v) | JV::Bool(v) | JV::Text(v) => Some(*v),
            _ => None,
        }
    }
    fn of(t: T, v: Value) -> JV {
        match t {
            T::Int => JV::Int(v),
            T::Float => JV::Float(v),
            T::Bool => JV::Bool(v),
            T::Text => JV::Text(v),
        }
    }
}

fn clif_ty(t: T) -> ir::Type {
    match t {
        T::Float => types::F64,
        _ => types::I64,
    }
}

struct Blk {
    vals: Vec<JV>,
    names: Vec<Option<String>>,
}

fn blk(v: JV) -> Blk {
    Blk { vals: vec![v], names: vec![None] }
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

    fn literal(&mut self, s: &str) -> Value {
        let leaked: &'static str = Box::leak(s.to_string().into_boxed_str());
        let p = self.iconst(leaked.as_ptr() as i64);
        let l = self.iconst(leaked.len() as i64);
        self.call1("rt_text_lit", &[p, l])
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
            (JV::Text(x), JV::Text(y)) if op == "+" => Ok(JV::Text(self.call1("rt_join2", &[x, y]))),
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
            (JV::Text(x), JV::Text(y)) if op == "=" => {
                return Ok(JV::Bool(self.call1("rt_text_eq", &[x, y])));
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
            JV::Text(h) => {
                self.call_rt("rt_print_text", &[*h]);
            }
            JV::Nothing => return unsup("printing nothing"),
            JV::Range(_, _) => return unsup("printing a range"),
        }
        Ok(())
    }

    fn eval_block(&mut self, db: &DataBlock) -> R<Blk> {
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
                        Atom::ListEx(_) => return unsup("lists"),
                    }
                }
                Ok(Blk { vals, names })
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

    fn lower_items(&mut self, items: &[Item]) -> R<Vec<Blk>> {
        let mut pend: Vec<Blk> = Vec::new();
        for it in items {
            match it {
                Item::Data(db) => {
                    let b = self.eval_block(db)?;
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

    fn lower_cmd(&mut self, c: &Command, pend: Vec<Blk>) -> R<Vec<Blk>> {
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
                Ok(vec![blk(self.arith(name, a, b, &span)?)])
            }
            "=" | ">>" | "<<" => {
                let a = one(&pend[0])?;
                let b = one(&pend[1])?;
                Ok(vec![blk(self.compare(name, a, b)?)])
            }
            "!" => match one(&pend[0])? {
                JV::Bool(v) => {
                    let r = self.b.ins().bxor_imm(v, 1);
                    Ok(vec![blk(JV::Bool(r))])
                }
                _ => unsup("!"),
            },
            "as:int" => match one(&pend[0])? {
                JV::Int(v) => Ok(vec![blk(JV::Int(v))]),
                JV::Float(f) => {
                    let a = self.b.ins().fabs(f);
                    let lim = self.b.ins().f64const(9.2e18);
                    let big = self.b.ins().fcmp(FloatCC::GreaterThanOrEqual, a, lim);
                    let nan = self.b.ins().fcmp(FloatCC::Unordered, f, f);
                    let bad = self.b.ins().bor(big, nan);
                    self.fail_if(bad, 903, &span);
                    let r = self.b.ins().fcvt_to_sint_sat(types::I64, f);
                    Ok(vec![blk(JV::Int(r))])
                }
                _ => unsup("as:int on texts"),
            },
            "as:dec" => match one(&pend[0])? {
                JV::Float(f) => Ok(vec![blk(JV::Float(f))]),
                JV::Int(v) => {
                    let r = self.b.ins().fcvt_from_sint(types::F64, v);
                    Ok(vec![blk(JV::Float(r))])
                }
                _ => unsup("as:dec on texts"),
            },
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
                        Ok(vec![blk(JV::Range(lo, hi))])
                    }
                    _ => unsup("range"),
                }
            }
            "len" | "up" | "low" | "trim" => match one(&pend[0])? {
                JV::Text(h) => {
                    let r = self.call1(&format!("rt_{}", name), &[h]);
                    Ok(vec![blk(if name == "len" { JV::Int(r) } else { JV::Text(r) })])
                }
                _ => unsup(name),
            },
            "has" => match (one(&pend[0])?, one(&pend[1])?) {
                (JV::Text(a), JV::Text(b)) => Ok(vec![blk(JV::Bool(self.call1("rt_has", &[a, b])))]),
                _ => unsup("has"),
            },
            "as:text" => {
                let r = match one(&pend[0])? {
                    JV::Int(v) => self.call1("rt_int_text", &[v]),
                    JV::Float(v) => self.call1("rt_float_text", &[v]),
                    JV::Bool(v) => self.call1("rt_bool_text", &[v]),
                    JV::Text(h) => h,
                    _ => return unsup("as:text"),
                };
                Ok(vec![blk(JV::Text(r))])
            }
            "drop" => {
                for n in pend[0].names.iter().flatten() {
                    self.env.remove(n);
                }
                Ok(vec![])
            }
            "out" => {
                if self.cond_depth > 0 {
                    return unsup("/out\\ inside /if\\");
                }
                let v = one(&pend[0])?;
                if v.ty().is_none() {
                    return unsup("returning a list or range");
                }
                self.out = Some(v);
                Ok(vec![])
            }
            "if" => self.lower_if(c, pend),
            n if n.starts_with("def:") => Ok(vec![]),
            n if n.starts_with("repeat:") => self.lower_repeat(c, pend),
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
        let left = self.lower_items(body_of(c))?;
        if !left.is_empty() {
            return unsup("unused data in a body");
        }
        Ok(())
    }

    fn lower_if(&mut self, c: &Command, pend: Vec<Blk>) -> R<Vec<Blk>> {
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

    fn lower_repeat(&mut self, c: &Command, pend: Vec<Blk>) -> R<Vec<Blk>> {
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
        let mark = self.call1("rt_mark", &[]);
        self.lower_body(c)?;
        self.call_rt("rt_release", &[mark]);
        self.env = saved;
        let k2 = self.b.ins().iadd_imm(k, 1);
        self.b.ins().jump(head, &[k2]);
        self.b.switch_to_block(done);
        Ok(vec![])
    }

    fn lower_each(&mut self, c: &Command, pend: Vec<Blk>) -> R<Vec<Blk>> {
        let (lo, hi) = match one(&pend[0])? {
            JV::Range(lo, hi) => (lo, hi),
            _ => return unsup("each over something that is not a range"),
        };
        let var = c.name[5..].to_string();
        let count = self.count_of_range(lo, hi);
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
        let x = self.b.ins().iadd(lo, k);
        let saved = self.env.clone();
        self.env.insert(var, JV::Int(x));
        let mark = self.call1("rt_mark", &[]);
        self.lower_body(c)?;
        self.call_rt("rt_release", &[mark]);
        self.env = saved;
        let k2 = self.b.ins().iadd_imm(k, 1);
        self.b.ins().jump(head, &[k2]);
        self.b.switch_to_block(done);
        Ok(vec![])
    }

    fn lower_fold(&mut self, c: &Command, pend: Vec<Blk>) -> R<Vec<Blk>> {
        let (lo, hi) = match one(&pend[0])? {
            JV::Range(lo, hi) => (lo, hi),
            _ => return unsup("fold over something that is not a range"),
        };
        let start = one(&pend[1])?;
        let t = match start.ty() {
            Some(t) => t,
            None => return unsup("fold with a start value that is not a number"),
        };
        let parts: Vec<String> = c.name[5..].split(':').map(|s| s.to_string()).collect();
        let count = self.count_of_range(lo, hi);
        let head = self.b.create_block();
        let body_b = self.b.create_block();
        let done = self.b.create_block();
        self.b.append_block_param(head, types::I64);
        self.b.append_block_param(head, clif_ty(t));
        let zero = self.iconst(0);
        let sv = start.val().unwrap();
        let mark = self.call1("rt_mark", &[]);
        self.b.ins().jump(head, &[zero, sv]);
        self.b.switch_to_block(head);
        let k = self.b.block_params(head)[0];
        let acc = self.b.block_params(head)[1];
        let cond = self.b.ins().icmp(IntCC::SignedLessThan, k, count);
        self.b.ins().brif(cond, body_b, &[], done, &[]);
        self.b.switch_to_block(body_b);
        let x = self.b.ins().iadd(lo, k);
        let saved = self.env.clone();
        let saved_out = self.out.take();
        self.env.insert(parts[0].clone(), JV::of(t, acc));
        self.env.insert(parts[1].clone(), JV::Int(x));
        self.lower_body(c)?;
        let new_acc = match self.out.take() {
            Some(v) if v.ty() == Some(t) => v.val().unwrap(),
            _ => return unsup("a fold body without a usable /out\\"),
        };
        let new_acc = if t == T::Text {
            self.call1("rt_release_keep", &[mark, new_acc])
        } else {
            self.call_rt("rt_release", &[mark]);
            new_acc
        };
        self.out = saved_out;
        self.env = saved;
        let k2 = self.b.ins().iadd_imm(k, 1);
        self.b.ins().jump(head, &[k2, new_acc]);
        self.b.switch_to_block(done);
        Ok(vec![blk(JV::of(t, acc))])
    }

    fn lower_call(&mut self, c: &Command, pend: Vec<Blk>) -> R<Vec<Blk>> {
        let info = match self.funcs.get(c.name.as_str()) {
            Some(i) => i.clone(),
            None => return unsup("a function that is not compiled"),
        };
        let mut args: Vec<Value> = Vec::new();
        for (i, b) in pend.iter().enumerate() {
            let v = one(b)?;
            if v.ty() != Some(info.params[i]) {
                return unsup("a function argument that is not a number");
            }
            args.push(v.val().unwrap());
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

/// True when the program has a loop or a fold: only then is the time spent
/// compiling worth it (a tiny program starts faster in the interpreter).
pub fn worth_it(items: &[Item]) -> bool {
    items.iter().any(|it| match it {
        Item::Cmd(c) => {
            c.name.starts_with("repeat:")
                || c.name.starts_with("each:")
                || c.name.starts_with("fold:")
                || c.body.as_ref().map_or(false, |b| worth_it(b))
        }
        _ => false,
    })
}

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
    if let Block::Atoms(atoms) = &db.block {
        if atoms.len() == 1 {
            return match atoms[0].atom {
                Atom::Int(_) => Some(T::Int),
                Atom::Float(_) => Some(T::Float),
                Atom::Bool(_) => Some(T::Bool),
                Atom::Text(_) => Some(T::Text),
                _ => None,
            };
        }
    }
    None
}

const RT: &[(&str, &[ir::Type], Option<ir::Type>)] = &[
    ("rt_print_int", &[types::I64], None),
    ("rt_print_float", &[types::F64], None),
    ("rt_print_bool", &[types::I64], None),
    ("rt_print_text", &[types::I64], None),
    ("rt_nl", &[], None),
    ("rt_text_lit", &[types::I64, types::I64], Some(types::I64)),
    ("rt_join2", &[types::I64, types::I64], Some(types::I64)),
    ("rt_text_eq", &[types::I64, types::I64], Some(types::I64)),
    ("rt_has", &[types::I64, types::I64], Some(types::I64)),
    ("rt_len", &[types::I64], Some(types::I64)),
    ("rt_up", &[types::I64], Some(types::I64)),
    ("rt_low", &[types::I64], Some(types::I64)),
    ("rt_trim", &[types::I64], Some(types::I64)),
    ("rt_int_text", &[types::I64], Some(types::I64)),
    ("rt_bool_text", &[types::I64], Some(types::I64)),
    ("rt_mark", &[], Some(types::I64)),
    ("rt_release", &[types::I64], None),
    ("rt_release_keep", &[types::I64, types::I64], Some(types::I64)),
    ("rt_float_text", &[types::F64], Some(types::I64)),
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
    TEXTS.with(|t| t.borrow_mut().clear());
    let mut flags = settings::builder();
    flags.set("opt_level", "speed").map_err(|e| JitError::Internal(e.to_string()))?;
    let isa = cranelift_native::builder()
        .map_err(|e| JitError::Internal(e.to_string()))?
        .finish(settings::Flags::new(flags))
        .map_err(|e| JitError::Internal(e.to_string()))?;
    let mut jb = JITBuilder::with_isa(isa, cranelift_module::default_libcall_names());
    jb.symbol("rt_print_int", rt_print_int as *const u8);
    jb.symbol("rt_print_float", rt_print_float as *const u8);
    jb.symbol("rt_print_bool", rt_print_bool as *const u8);
    jb.symbol("rt_print_text", rt_print_text as *const u8);
    jb.symbol("rt_nl", rt_nl as *const u8);
    jb.symbol("rt_text_lit", rt_text_lit as *const u8);
    jb.symbol("rt_join2", rt_join2 as *const u8);
    jb.symbol("rt_text_eq", rt_text_eq as *const u8);
    jb.symbol("rt_has", rt_has as *const u8);
    jb.symbol("rt_len", rt_len as *const u8);
    jb.symbol("rt_up", rt_up as *const u8);
    jb.symbol("rt_low", rt_low as *const u8);
    jb.symbol("rt_trim", rt_trim as *const u8);
    jb.symbol("rt_int_text", rt_int_text as *const u8);
    jb.symbol("rt_bool_text", rt_bool_text as *const u8);
    jb.symbol("rt_mark", rt_mark as *const u8);
    jb.symbol("rt_release", rt_release as *const u8);
    jb.symbol("rt_release_keep", rt_release_keep as *const u8);
    jb.symbol("rt_float_text", rt_float_text as *const u8);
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
                let fname = c.name[4..].to_string();
                let mut params: Vec<(String, T)> = Vec::new();
                for p in &items[(last_cmd + 1) as usize..idx] {
                    if let Item::Data(db) = p {
                        if let Block::Atoms(atoms) = &db.block {
                            if atoms.len() == 2 {
                                if let Atom::Name(n) = &atoms[0].atom {
                                    let t = match atoms[1].atom {
                                        Atom::Int(_) => T::Int,
                                        Atom::Float(_) => T::Float,
                                        Atom::Bool(_) => T::Bool,
                                        Atom::Text(_) => T::Text,
                                        _ => return unsup("a function parameter that is not a number"),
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
                        None => return unsup("a function that does not return a number"),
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
                    let left = lw.lower_items(body)?;
                    if !left.is_empty() {
                        return unsup("unused data in a function");
                    }
                    let v = match lw.out.take() {
                        Some(v) if v.ty() == Some(ret) => v.val().unwrap(),
                        _ => return unsup("a function result of another type"),
                    };
                    lw.b.ins().return_(&[v]);
                    lw.b.seal_all_blocks();
                    lw.b.finalize();
                }
                module
                    .define_function(id, &mut ctx)
                    .map_err(|e| JitError::Internal(e.to_string()))?;
                module.clear_context(&mut ctx);
                funcs.insert(format!("`{}", &fname[1..]), FuncInfo { id, params: params.iter().map(|p| p.1).collect(), ret });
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
    Ok(Compiled { _module: module, main })
}
