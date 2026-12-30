// couqs library: everything the `chyls` command and the language server share.

pub mod checker;
pub mod error;
pub mod jit;
pub mod join;
pub mod lexer;
pub mod parser;
pub mod runtime;

use error::CqsError;
use parser::Item;

fn sorted(mut e: Vec<CqsError>) -> Vec<CqsError> {
    e.sort_by(|a, b| (a.span.line, a.span.col).cmp(&(b.span.line, b.span.col)));
    e
}

/// Runs every check phase on a source text.
/// Returns all errors found in the first phase that has any, or the program.
pub fn analyze(src: &str) -> (Vec<CqsError>, Option<Vec<Item>>) {
    analyze_at(None, src)
}

/// Like `analyze`, for a source that came from a file, so /join.file\\ can work.
pub fn analyze_at(path: Option<&std::path::Path>, src: &str) -> (Vec<CqsError>, Option<Vec<Item>>) {
    error::clear_sources();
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
    // bring in the definitions of joined files
    let items = match (items, path) {
        (Some(items), Some(path)) => {
            let mut loader = join::Loader::new(path);
            let items = loader.expand(items);
            if !loader.errs.is_empty() {
                return (sorted(loader.errs), None);
            }
            Some(items)
        }
        (items, _) => items,
    };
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
