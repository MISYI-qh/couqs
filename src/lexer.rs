// couqs lexer: turns source text into tokens, and checks indentation.

use crate::error::{mk, CqsError, Span};
use std::collections::HashSet;

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Start,
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Cmd(String),
    Int(i64),
    Float(f64),
    Bool(bool),
    Text(String),
    Name(String),
}

#[derive(Clone, Debug)]
pub struct Token {
    pub tok: Tok,
    pub span: Span,
}

pub struct LexOut {
    pub tokens: Vec<Token>,
    pub errors: Vec<CqsError>,
    pub comment_lines: HashSet<usize>,
}

struct Lx {
    c: Vec<char>,
    i: usize,
    line: usize,
    col: usize,
}

impl Lx {
    fn peek(&self, k: usize) -> Option<char> {
        self.c.get(self.i + k).copied()
    }

    fn bump(&mut self) {
        if let Some(x) = self.c.get(self.i).copied() {
            self.i += 1;
            if x == '\n' {
                self.line += 1;
                self.col = 1;
            } else {
                self.col += 1;
            }
        }
    }
}

fn is_digit_at(lx: &Lx, k: usize) -> bool {
    match lx.peek(k) {
        Some(d) => d.is_ascii_digit(),
        None => false,
    }
}

pub fn lex(src: &str) -> LexOut {
    let mut errors: Vec<CqsError> = Vec::new();
    let mut tokens: Vec<Token> = Vec::new();
    let mut comment_lines: HashSet<usize> = HashSet::new();

    // Line-level rules: no tabs, no trailing spaces.
    for (idx, raw) in src.lines().enumerate() {
        let ln = idx + 1;
        let chars: Vec<char> = raw.chars().collect();
        if let Some(p) = chars.iter().position(|c| *c == '\t') {
            errors.push(mk(
                "E001",
                &Span::new(ln, p + 1, 1),
                "a tab character",
                "couqs forbids tabs; indentation is exactly 4 spaces per level",
                "spaces instead of the tab",
                "replace the tab with spaces (4 per nesting level)",
            ));
        }
        let kept = raw.trim_end_matches(' ').chars().count();
        let total = chars.len();
        if kept < total {
            errors.push(mk(
                "E002",
                &Span::new(ln, kept + 1, total - kept),
                "spaces left at the end of the line",
                "couqs does not allow trailing spaces",
                "nothing after the last visible character",
                "delete the spaces at the end of this line",
            ));
        }
    }

    let mut lx = Lx {
        c: src.chars().collect(),
        i: 0,
        line: 1,
        col: 1,
    };

    while let Some(ch) = lx.peek(0) {
        let sl = lx.line;
        let sc = lx.col;
        match ch {
            ' ' | '\n' | '\r' | '\t' => {
                lx.bump();
            }
            '(' => {
                lx.bump();
                tokens.push(Token { tok: Tok::LParen, span: Span::new(sl, sc, 1) });
            }
            ')' => {
                lx.bump();
                tokens.push(Token { tok: Tok::RParen, span: Span::new(sl, sc, 1) });
            }
            '{' => {
                lx.bump();
                tokens.push(Token { tok: Tok::LBrace, span: Span::new(sl, sc, 1) });
            }
            '}' => {
                lx.bump();
                tokens.push(Token { tok: Tok::RBrace, span: Span::new(sl, sc, 1) });
            }
            '[' => {
                lx.bump();
                tokens.push(Token { tok: Tok::LBracket, span: Span::new(sl, sc, 1) });
            }
            ']' => {
                lx.bump();
                tokens.push(Token { tok: Tok::RBracket, span: Span::new(sl, sc, 1) });
            }
            '\'' => {
                if lx.peek(1) == Some(';') && lx.peek(2) == Some('\'') {
                    lx.bump();
                    lx.bump();
                    lx.bump();
                    tokens.push(Token { tok: Tok::Start, span: Span::new(sl, sc, 3) });
                } else if lx.peek(1) == Some('#') && lx.peek(2) == Some('\'') {
                    lx.bump();
                    lx.bump();
                    lx.bump();
                    comment_lines.insert(sl);
                    let mut closed = false;
                    while lx.peek(0).is_some() {
                        if lx.peek(0) == Some('\'')
                            && lx.peek(1) == Some('#')
                            && lx.peek(2) == Some('\'')
                        {
                            lx.bump();
                            lx.bump();
                            lx.bump();
                            closed = true;
                            break;
                        }
                        comment_lines.insert(lx.line);
                        lx.bump();
                    }
                    comment_lines.insert(lx.line);
                    if !closed {
                        errors.push(mk(
                            "E005",
                            &Span::new(sl, sc, 3),
                            "a comment is never closed",
                            "a comment starts with '#' and must end with another '#'",
                            "the closing '#'",
                            "add '#' where the comment should end",
                        ));
                    }
                } else {
                    lx.bump();
                    errors.push(mk(
                        "E006",
                        &Span::new(sl, sc, 1),
                        "a lone single quote",
                        "single quotes are only used in the markers ';' and '#'",
                        "a complete marker: ';' or '#'",
                        "use ';' at the start of the file or '#' around comments",
                    ));
                }
            }
            '"' => {
                lx.bump();
                let mut s = String::new();
                let mut closed = false;
                while let Some(c) = lx.peek(0) {
                    if c == '"' {
                        lx.bump();
                        closed = true;
                        break;
                    }
                    if c == '\n' {
                        break;
                    }
                    s.push(c);
                    lx.bump();
                }
                if closed {
                    let len = s.chars().count() + 2;
                    tokens.push(Token { tok: Tok::Text(s), span: Span::new(sl, sc, len) });
                } else {
                    errors.push(mk(
                        "E007",
                        &Span::new(sl, sc, 1),
                        "a text is never closed",
                        "a text starts and ends with a double quote on the same line",
                        "the closing double quote",
                        "add \" at the end of the text",
                    ));
                }
            }
            '/' => {
                lx.bump();
                let mut s = String::new();
                let mut closed = false;
                while let Some(c) = lx.peek(0) {
                    if c == '\\' {
                        lx.bump();
                        closed = true;
                        break;
                    }
                    if c.is_whitespace() {
                        break;
                    }
                    s.push(c);
                    lx.bump();
                }
                if !closed {
                    errors.push(mk(
                        "E008",
                        &Span::new(sl, sc, s.chars().count() + 1),
                        "a command is not closed with a backslash",
                        "a command is written /name\\ (slash before, backslash after, no spaces inside)",
                        "the closing backslash",
                        "add \\ right after the command name",
                    ));
                } else if s.is_empty() {
                    errors.push(mk(
                        "E008",
                        &Span::new(sl, sc, 2),
                        "a command with no name",
                        "a command needs a name between / and \\",
                        "a command name such as print",
                        "write a name, for example /print\\",
                    ));
                } else {
                    let len = s.chars().count() + 2;
                    tokens.push(Token { tok: Tok::Cmd(s), span: Span::new(sl, sc, len) });
                }
            }
            '`' => {
                lx.bump();
                let mut s = String::from("`");
                while let Some(c) = lx.peek(0) {
                    if c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' {
                        s.push(c);
                        lx.bump();
                    } else {
                        break;
                    }
                }
                let first_ok = match s.chars().nth(1) {
                    Some(c) => c.is_ascii_lowercase(),
                    None => false,
                };
                let len = s.chars().count();
                if first_ok {
                    tokens.push(Token { tok: Tok::Name(s), span: Span::new(sl, sc, len) });
                } else {
                    errors.push(mk(
                        "E009",
                        &Span::new(sl, sc, len),
                        "an invalid name",
                        "a name starts with a backtick, then a lowercase letter, then lowercase letters, digits or _",
                        "a name like `age",
                        "write the name as `age (lowercase, no spaces)",
                    ));
                }
            }
            '?' => {
                lx.bump();
                match lx.peek(0) {
                    Some('1') => {
                        lx.bump();
                        tokens.push(Token { tok: Tok::Bool(true), span: Span::new(sl, sc, 2) });
                    }
                    Some('0') => {
                        lx.bump();
                        tokens.push(Token { tok: Tok::Bool(false), span: Span::new(sl, sc, 2) });
                    }
                    _ => {
                        errors.push(mk(
                            "E010",
                            &Span::new(sl, sc, 1),
                            "a lone question mark",
                            "booleans are written ?1 (true) and ?0 (false)",
                            "1 or 0 right after the question mark",
                            "write ?1 or ?0",
                        ));
                    }
                }
            }
            c if c.is_ascii_digit() || (c == '-' && is_digit_at(&lx, 1)) => {
                let mut s = String::new();
                if c == '-' {
                    s.push('-');
                    lx.bump();
                }
                while let Some(d) = lx.peek(0) {
                    if d.is_ascii_digit() {
                        s.push(d);
                        lx.bump();
                    } else {
                        break;
                    }
                }
                let mut has_dot = false;
                if lx.peek(0) == Some('.') && is_digit_at(&lx, 1) {
                    has_dot = true;
                    s.push('.');
                    lx.bump();
                    while let Some(d) = lx.peek(0) {
                        if d.is_ascii_digit() {
                            s.push(d);
                            lx.bump();
                        } else {
                            break;
                        }
                    }
                }
                let mut carets = 0usize;
                while lx.peek(0) == Some('^') {
                    carets += 1;
                    lx.bump();
                }
                let len = s.chars().count() + carets;
                let span = Span::new(sl, sc, len);
                if has_dot && carets == 2 {
                    match s.parse::<f64>() {
                        Ok(v) => tokens.push(Token { tok: Tok::Float(v), span }),
                        Err(_) => errors.push(mk(
                            "E011",
                            &span,
                            "a decimal number that cannot be read",
                            "the number is not valid",
                            "a valid decimal such as 5.0^^",
                            "rewrite the number",
                        )),
                    }
                } else if !has_dot && carets == 1 {
                    match s.parse::<i64>() {
                        Ok(v) => tokens.push(Token { tok: Tok::Int(v), span }),
                        Err(_) => errors.push(mk(
                            "E011",
                            &span,
                            "a whole number that is too big",
                            "whole numbers must fit in 64 bits",
                            "a smaller number",
                            "use a smaller number",
                        )),
                    }
                } else {
                    errors.push(mk(
                        "E011",
                        &span,
                        "a number without its type mark",
                        "every number carries its type: 5^ is a whole number, 5.0^^ is a decimal",
                        "^ after a whole number, or ^^ after a decimal",
                        "write 5^ for whole numbers and 5.0^^ for decimals",
                    ));
                }
            }
            other => {
                lx.bump();
                errors.push(mk(
                    "E006",
                    &Span::new(sl, sc, 1),
                    &format!("unexpected character '{}'", other),
                    "this character is not part of couqs syntax (a double quote inside a text is also not allowed)",
                    "a valid token: ( ) { } [ ] /command\\ \"text\" 5^ 5.0^^ ?1 ?0 `name",
                    "remove the character",
                ));
            }
        }
    }

    LexOut { tokens, errors, comment_lines }
}

// Indentation rule: each nesting level is exactly 4 spaces.
// Nesting is counted per *line that opened a bracket*, so `';' ( {` opens
// one level, not two. A line that starts with a closing bracket lines up
// with the line that opened it.
pub fn check_indent(tokens: &[Token], comment_lines: &HashSet<usize>) -> Vec<CqsError> {
    let mut errs: Vec<CqsError> = Vec::new();
    let mut stack: Vec<(usize, usize)> = Vec::new(); // (opener line, expected indent of that line)
    let mut i = 0usize;
    while i < tokens.len() {
        let line = tokens[i].span.line;
        let mut j = i;
        while j < tokens.len() && tokens[j].span.line == line {
            j += 1;
        }
        let actual = tokens[i].span.col - 1;
        let is_closer = matches!(tokens[i].tok, Tok::RParen | Tok::RBrace);
        let expected = if is_closer {
            match stack.last() {
                Some(&(_, ind)) => ind,
                None => actual,
            }
        } else {
            let mut ls: Vec<usize> = stack.iter().map(|x| x.0).collect();
            ls.dedup();
            ls.len() * 4
        };
        if actual != expected && !comment_lines.contains(&line) {
            errs.push(mk(
                "E004",
                &Span::new(line, 1, actual.max(1)),
                &format!("this line is indented {} spaces", actual),
                "couqs needs exact indentation: 4 spaces per nesting level, and closing brackets line up with the line that opened them",
                &format!("exactly {} spaces at the start of the line", expected),
                &format!("use exactly {} spaces before the first character", expected),
            ));
        }
        for k in i..j {
            match tokens[k].tok {
                Tok::LParen | Tok::LBrace => stack.push((line, expected)),
                Tok::RParen | Tok::RBrace => {
                    stack.pop();
                }
                _ => {}
            }
        }
        i = j;
    }
    errs
}
