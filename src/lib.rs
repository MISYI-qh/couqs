// couqs library: everything the `chyls` command and the language server share.

pub mod checker;
pub mod error;
pub mod interp;
#[cfg(feature = "jit")]
pub mod jit;
pub mod lexer;
pub mod parser;

use error::CqsError;
use parser::Item;

fn sorted(mut e: Vec<CqsError>) -> Vec<CqsError> {
    e.sort_by(|a, b| (a.span.line, a.span.col).cmp(&(b.span.line, b.span.col)));
    e
}

/// Runs every check phase on a source text.
/// Returns all errors found in the first phase that has any, or the program.
pub fn analyze(src: &str) -> (Vec<CqsError>, Option<Vec<Item>>) {
    // phase 1: characters, tokens, indentation
    let lx = lexer::lex(src);
    let mut errs: Vec<CqsError> = lx.errors.clone();
    errs.extend(lexer::check_indent(&lx.tokens, &lx.comment_lines));
    if !errs.is_empty() {
        return (sorted(errs), None);
    }
    // phase 2: structure
    let (items, perrs) = parser::parse(lx.tokens.clone());
    if !perrs.is_empty() {
        return (sorted(perrs), None);
    }
    // phase 3: types and names
    match items {
        Some(items) => {
            let cerrs = checker::check(&items);
            if cerrs.is_empty() {
                (Vec::new(), Some(items))
            } else {
                (sorted(cerrs), None)
            }
        }
        None => (Vec::new(), None),
    }
}
