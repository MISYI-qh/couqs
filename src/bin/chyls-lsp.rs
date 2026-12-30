// chyls-lsp: a minimal Language Server for couqs (.cqs), std only.
//
// It speaks LSP over stdin/stdout and publishes the couqs errors of every
// open file as diagnostics (full document sync). Works with any editor that
// has an LSP client: VS Code, Neovim, Helix, Emacs, Sublime Text, Kate, Zed...

use couqs::{analyze_at, error};
use std::io::{self, BufRead, Write};
use std::process;

#[derive(Clone, Debug)]
enum J {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<J>),
    Obj(Vec<(String, J)>),
}

struct P<'a> {
    s: &'a [u8],
    i: usize,
}

impl<'a> P<'a> {
    fn peek(&self) -> Option<u8> {
        self.s.get(self.i).copied()
    }

    fn ws(&mut self) {
        while let Some(c) = self.peek() {
            if c == b' ' || c == b'\n' || c == b'\r' || c == b'\t' {
                self.i += 1;
            } else {
                break;
            }
        }
    }

    fn lit(&mut self, word: &str, v: J) -> Option<J> {
        if self.s[self.i..].starts_with(word.as_bytes()) {
            self.i += word.len();
            Some(v)
        } else {
            None
        }
    }

    fn hex4(&mut self) -> Option<u32> {
        if self.i + 4 > self.s.len() {
            return None;
        }
        let t = std::str::from_utf8(&self.s[self.i..self.i + 4]).ok()?;
        let v = u32::from_str_radix(t, 16).ok()?;
        self.i += 4;
        Some(v)
    }

    fn string(&mut self) -> Option<String> {
        if self.peek()? != b'"' {
            return None;
        }
        self.i += 1;
        let mut out: Vec<u8> = Vec::new();
        loop {
            let c = self.peek()?;
            self.i += 1;
            match c {
                b'"' => break,
                b'\\' => {
                    let e = self.peek()?;
                    self.i += 1;
                    match e {
                        b'"' => out.push(b'"'),
                        b'\\' => out.push(b'\\'),
                        b'/' => out.push(b'/'),
                        b'b' => out.push(8),
                        b'f' => out.push(12),
                        b'n' => out.push(b'\n'),
                        b'r' => out.push(b'\r'),
                        b't' => out.push(b'\t'),
                        b'u' => {
                            let mut cp = self.hex4()?;
                            if (0xD800..0xDC00).contains(&cp) && self.s[self.i..].starts_with(b"\\u") {
                                self.i += 2;
                                let lo = self.hex4()?;
                                cp = 0x10000 + ((cp - 0xD800) << 10) + lo.wrapping_sub(0xDC00);
                            }
                            let ch = char::from_u32(cp).unwrap_or('\u{FFFD}');
                            let mut buf = [0u8; 4];
                            out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                        }
                        _ => return None,
                    }
                }
                _ => out.push(c),
            }
        }
        Some(String::from_utf8_lossy(&out).to_string())
    }

    fn value(&mut self) -> Option<J> {
        self.ws();
        let c = self.peek()?;
        match c {
            b'{' => {
                self.i += 1;
                let mut v: Vec<(String, J)> = Vec::new();
                loop {
                    self.ws();
                    if self.peek()? == b'}' {
                        self.i += 1;
                        break;
                    }
                    let k = self.string()?;
                    self.ws();
                    if self.peek()? != b':' {
                        return None;
                    }
                    self.i += 1;
                    let val = self.value()?;
                    v.push((k, val));
                    self.ws();
                    match self.peek()? {
                        b',' => {
                            self.i += 1;
                        }
                        b'}' => {
                            self.i += 1;
                            break;
                        }
                        _ => return None,
                    }
                }
                Some(J::Obj(v))
            }
            b'[' => {
                self.i += 1;
                let mut v: Vec<J> = Vec::new();
                loop {
                    self.ws();
                    if self.peek()? == b']' {
                        self.i += 1;
                        break;
                    }
                    let val = self.value()?;
                    v.push(val);
                    self.ws();
                    match self.peek()? {
                        b',' => {
                            self.i += 1;
                        }
                        b']' => {
                            self.i += 1;
                            break;
                        }
                        _ => return None,
                    }
                }
                Some(J::Arr(v))
            }
            b'"' => Some(J::Str(self.string()?)),
            b't' => self.lit("true", J::Bool(true)),
            b'f' => self.lit("false", J::Bool(false)),
            b'n' => self.lit("null", J::Null),
            _ => {
                let st = self.i;
                while let Some(d) = self.peek() {
                    if d == b'-' || d == b'+' || d == b'.' || d == b'e' || d == b'E' || d.is_ascii_digit() {
                        self.i += 1;
                    } else {
                        break;
                    }
                }
                let t = std::str::from_utf8(&self.s[st..self.i]).ok()?;
                t.parse::<f64>().ok().map(J::Num)
            }
        }
    }
}

fn esc(s: &str) -> String {
    let mut o = String::from("\"");
    for ch in s.chars() {
        match ch {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

fn ser(j: &J) -> String {
    match j {
        J::Null => "null".to_string(),
        J::Bool(b) => b.to_string(),
        J::Num(n) => {
            if n.fract() == 0.0 && n.abs() < 1e15 {
                format!("{}", *n as i64)
            } else {
                format!("{}", n)
            }
        }
        J::Str(s) => esc(s),
        J::Arr(a) => {
            let parts: Vec<String> = a.iter().map(ser).collect();
            format!("[{}]", parts.join(","))
        }
        J::Obj(o) => {
            let parts: Vec<String> = o.iter().map(|(k, v)| format!("{}:{}", esc(k), ser(v))).collect();
            format!("{{{}}}", parts.join(","))
        }
    }
}

fn get<'a>(j: &'a J, k: &str) -> Option<&'a J> {
    if let J::Obj(o) = j {
        for (kk, v) in o {
            if kk == k {
                return Some(v);
            }
        }
    }
    None
}

fn as_str(j: &J) -> Option<&str> {
    if let J::Str(s) = j {
        Some(s.as_str())
    } else {
        None
    }
}

fn obj(v: Vec<(&str, J)>) -> J {
    J::Obj(v.into_iter().map(|(k, x)| (k.to_string(), x)).collect())
}

fn text(s: &str) -> J {
    J::Str(s.to_string())
}

fn pos(line: usize, ch: usize) -> J {
    obj(vec![("line", J::Num(line as f64)), ("character", J::Num(ch as f64))])
}

fn send(body: &str) {
    let out = io::stdout();
    let mut o = out.lock();
    let _ = write!(o, "Content-Length: {}\r\n\r\n{}", body.len(), body);
    let _ = o.flush();
}

fn respond(id: &J, result: J) {
    let m = obj(vec![("jsonrpc", text("2.0")), ("id", id.clone()), ("result", result)]);
    send(&ser(&m));
}

fn respond_err(id: &J, code: i32, msg: &str) {
    let e = obj(vec![("code", J::Num(code as f64)), ("message", text(msg))]);
    let m = obj(vec![("jsonrpc", text("2.0")), ("id", id.clone()), ("error", e)]);
    send(&ser(&m));
}

fn publish_list(uri: &str, diags: Vec<J>) {
    let m = obj(vec![
        ("jsonrpc", text("2.0")),
        ("method", text("textDocument/publishDiagnostics")),
        ("params", obj(vec![("uri", text(uri)), ("diagnostics", J::Arr(diags))])),
    ]);
    send(&ser(&m));
}

fn publish(uri: &str, src: &str) {
    // a file:// address gives the folder that /join.file\\ looks in
    let path = uri.strip_prefix("file://").map(|p| std::path::PathBuf::from(p.replace("%20", " ")));
    let (errs, _) = analyze_at(path.as_deref(), src);
    let diags: Vec<J> = errs
        .iter()
        .map(|e| {
            // a mistake inside a joined file is shown at the top of this one
            let theirs = error::joined_line(e.span.line);
            let line = if theirs.is_some() { 0 } else { e.span.line.saturating_sub(1) };
            let c0 = e.span.col.saturating_sub(1);
            let c1 = c0 + e.span.len.max(1);
            let msg = format!(
                "{}\nWHY: {}\nMISSING: {}\nFIX: {}",
                e.wrong, e.why, e.missing, e.fix
            );
            let msg = match &theirs {
                Some((name, _, at)) => format!("in {} line {}: {}", name, at, msg),
                None => msg,
            };
            obj(vec![
                ("range", obj(vec![("start", pos(line, c0)), ("end", pos(line, c1))])),
                ("severity", J::Num(1.0)),
                ("code", text(&e.code)),
                ("source", text("couqs")),
                ("message", text(&msg)),
            ])
        })
        .collect();
    publish_list(uri, diags);
}

fn read_msg(r: &mut impl BufRead) -> Option<String> {
    let mut len: usize = 0;
    loop {
        let mut line = String::new();
        if r.read_line(&mut line).ok()? == 0 {
            return None;
        }
        let l = line.trim().to_ascii_lowercase();
        if l.is_empty() {
            break;
        }
        if let Some(v) = l.strip_prefix("content-length:") {
            len = v.trim().parse().ok()?;
        }
    }
    let mut buf = vec![0u8; len];
    r.read_exact(&mut buf).ok()?;
    String::from_utf8(buf).ok()
}

fn main() {
    let stdin = io::stdin();
    let mut r = stdin.lock();
    let mut shutdown = false;

    while let Some(body) = read_msg(&mut r) {
        let mut p = P { s: body.as_bytes(), i: 0 };
        let msg = match p.value() {
            Some(m) => m,
            None => continue,
        };
        let method = get(&msg, "method").and_then(as_str).unwrap_or("").to_string();
        let id = get(&msg, "id").cloned();
        let params = get(&msg, "params").cloned().unwrap_or(J::Null);

        match method.as_str() {
            "initialize" => {
                if let Some(id) = &id {
                    let caps = obj(vec![("textDocumentSync", J::Num(1.0))]);
                    let info = obj(vec![
                        ("name", text("chyls-lsp")),
                        ("version", text(env!("CARGO_PKG_VERSION"))),
                    ]);
                    respond(id, obj(vec![("capabilities", caps), ("serverInfo", info)]));
                }
            }
            "initialized" => {}
            "textDocument/didOpen" => {
                if let Some(td) = get(&params, "textDocument") {
                    let uri = get(td, "uri").and_then(as_str).unwrap_or("").to_string();
                    let src = get(td, "text").and_then(as_str).unwrap_or("").to_string();
                    publish(&uri, &src);
                }
            }
            "textDocument/didChange" => {
                if let Some(td) = get(&params, "textDocument") {
                    let uri = get(td, "uri").and_then(as_str).unwrap_or("").to_string();
                    if let Some(J::Arr(changes)) = get(&params, "contentChanges") {
                        if let Some(last) = changes.last() {
                            let src = get(last, "text").and_then(as_str).unwrap_or("").to_string();
                            publish(&uri, &src);
                        }
                    }
                }
            }
            "textDocument/didClose" => {
                if let Some(td) = get(&params, "textDocument") {
                    let uri = get(td, "uri").and_then(as_str).unwrap_or("").to_string();
                    publish_list(&uri, Vec::new());
                }
            }
            "shutdown" => {
                shutdown = true;
                if let Some(id) = &id {
                    respond(id, J::Null);
                }
            }
            "exit" => {
                process::exit(if shutdown { 0 } else { 1 });
            }
            _ => {
                if let Some(id) = &id {
                    respond_err(id, -32601, "method not found");
                }
            }
        }
    }
}
