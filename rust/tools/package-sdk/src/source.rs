//! Only the namespace of an internal crate changes in the standalone package.
//! Use token spans rather than text substitution so literals, macro input
//! strings and comments retain their exact bytes.
use proc_macro2::{TokenStream, TokenTree};
use std::collections::BTreeSet;

fn edits(tokens: TokenStream, name: &str, internal: &BTreeSet<String>, changes: &mut Vec<(usize, String)>) {
    let mut tokens = tokens.into_iter().peekable();
    while let Some(tok) = tokens.next() {
        match tok {
            TokenTree::Group(g) => edits(g.stream(), name, internal, changes),
            TokenTree::Ident(ident) if matches!(tokens.peek(),Some(TokenTree::Punct(p)) if p.as_char()==':') => {
                let word = ident.to_string();
                let range = ident.span().byte_range();
                // Only an actual path, never a field binding or a type annotation.
                let mut rest = tokens.clone();
                rest.next();
                if !matches!(rest.next(),Some(TokenTree::Punct(p)) if p.as_char()==':') {
                    continue;
                }
                if word == "crate" {
                    changes.push((range.end, format!("::{name}")))
                } else if internal.contains(&word) {
                    changes.push((range.start, "crate::".into()))
                }
            }
            _ => (),
        }
    }
}

pub fn relocate(text: &str, name: &str, internal: &BTreeSet<String>) -> Result<String, proc_macro2::LexError> {
    let mut changes = vec![];
    edits(text.parse()?, name, internal, &mut changes);
    let mut out = String::with_capacity(text.len() + changes.len() * 12);
    let mut start = 0;
    for (at, value) in changes {
        out.push_str(&text[start..at]);
        out.push_str(&value);
        start = at;
    }
    out.push_str(&text[start..]);
    Ok(out)
}

#[test]
fn edits_paths_only() {
    let input = r##"//! Unicode 🧭 and crate:: in comments
use crate::layout::Page;
pub(in crate::layout) fn work() {
    let a="crate::layout";
    let b=r#"postext_parse::work"#;
    call!(postext_parse::work, other::work);
    // crate::work()
}
"##;
    let names = BTreeSet::from(["postext_parse".to_owned()]);
    let result = relocate(input, "engine", &names).unwrap();
    let expected = input
        .replace("use crate::", "use crate::engine::")
        .replace("in crate::", "in crate::engine::")
        .replace("call!(postext_parse", "call!(crate::postext_parse");
    assert_eq!(result, expected);
}
