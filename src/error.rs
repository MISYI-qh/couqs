// couqs error type and the /ERROR ... \END/ renderer.

#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    pub line: usize,
    pub col: usize,
    pub len: usize,
}

impl Span {
    pub fn new(line: usize, col: usize, len: usize) -> Span {
        Span { line, col, len }
    }
}

#[derive(Clone, Debug)]
pub struct CqsError {
    pub code: String,
    pub span: Span,
    pub wrong: String,
    pub why: String,
    pub missing: String,
    pub fix: String,
}

pub fn mk(
    code: &str,
    span: &Span,
    wrong: &str,
    why: &str,
    missing: &str,
    fix: &str,
) -> CqsError {
    CqsError {
        code: code.to_string(),
        span: span.clone(),
        wrong: wrong.to_string(),
        why: why.to_string(),
        missing: missing.to_string(),
        fix: fix.to_string(),
    }
}

// Sources of joined files. File number n uses line numbers from n * FILE_SPAN.
const FILE_SPAN: usize = 1_000_000;

thread_local! {
    static JOINED: std::cell::RefCell<Vec<(String, Vec<String>)>> = std::cell::RefCell::new(Vec::new());
}

pub fn clear_sources() {
    JOINED.with(|j| j.borrow_mut().clear());
}

/// Remembers a joined file and returns the number to add to its line numbers.
pub fn add_source(name: &str, src: &str) -> usize {
    JOINED.with(|j| {
        let mut j = j.borrow_mut();
        j.push((name.to_string(), src.lines().map(|l| l.to_string()).collect()));
        j.len() * FILE_SPAN
    })
}

/// The joined file a line belongs to, and the line inside it. None: the main file.
pub fn joined_line(line: usize) -> Option<(String, Vec<String>, usize)> {
    JOINED.with(|j| {
        let n = line / FILE_SPAN;
        j.borrow().get(n.checked_sub(1)?).map(|(f, l)| (f.clone(), l.clone(), line % FILE_SPAN))
    })
}

pub fn render(file: &str, lines: &[String], e: &CqsError) -> String {
    if let Some((name, theirs, line)) = joined_line(e.span.line) {
        let mut own = e.clone();
        own.span.line = line;
        return render(&name, &theirs, &own);
    }
    let mut out = String::new();
    out.push_str(&format!(
        "/ERROR {}\\ {} {}:{}\n",
        e.code, file, e.span.line, e.span.col
    ));
    let text = if e.span.line >= 1 && e.span.line <= lines.len() {
        lines[e.span.line - 1].clone()
    } else {
        String::new()
    };
    let num = e.span.line.to_string();
    out.push_str(&format!("  {} | {}\n", num, text));
    let pad = " ".repeat(2 + num.len() + 3 + e.span.col.saturating_sub(1));
    out.push_str(&format!("{}{}\n", pad, "^".repeat(e.span.len.max(1))));
    out.push_str(&format!(
        "WHERE   : line {}, column {}\n",
        e.span.line, e.span.col
    ));
    out.push_str(&format!("WRONG   : {}\n", e.wrong));
    out.push_str(&format!("WHY     : {}\n", e.why));
    out.push_str(&format!("MISSING : {}\n", e.missing));
    out.push_str(&format!("FIX     : {}\n", e.fix));
    out.push_str("\\END/\n");
    out
}
