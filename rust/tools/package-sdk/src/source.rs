//! Only the namespace of an internal crate changes in the standalone package.
//! Use token spans rather than text substitution so literals, macro input
//! strings and comments retain their exact bytes. The documentation is text:
//! its links and the paths of its examples follow the namespace.
use proc_macro2::{TokenStream, TokenTree};
use std::collections::BTreeSet;
use std::ops::Range;

type Change = (Range<usize>, String);

fn edits(tokens: TokenStream, name: &str, internal: &BTreeSet<String>, changes: &mut Vec<Change>) {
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
                    changes.push((range.end..range.end, format!("::{name}")))
                } else if internal.contains(&word) {
                    changes.push((range.start..range.start, "crate::".into()))
                }
            }
            _ => (),
        }
    }
}

/// The links to items and the imports of the examples of the public module.
fn documentation(text: &str, name: &str, changes: &mut Vec<Change>) {
    let own = format!("postext_{name}::");
    let mut start = 0;
    for line in text.split_inclusive('\n') {
        if line.trim_start().starts_with("///") || line.trim_start().starts_with("//!") {
            for link in ["(crate::", "[crate::", "[`crate::"] {
                let ends = line.match_indices(link).map(|(at, _)| start + at + link.len());
                changes.extend(ends.map(|at| (at..at, format!("{name}::"))));
            }
            if name == "engine" {
                let paths = line.match_indices(&own).map(|(at, _)| start + at);
                changes.extend(paths.map(|at| (at..at + own.len(), format!("postext::{name}::"))));
            }
        }
        start += line.len();
    }
}

pub fn relocate(text: &str, name: &str, internal: &BTreeSet<String>) -> Result<String, proc_macro2::LexError> {
    let mut changes = vec![];
    edits(text.parse()?, name, internal, &mut changes);
    documentation(text, name, &mut changes);
    changes.sort_by_key(|(at, _)| at.start);
    let mut out = String::with_capacity(text.len() + changes.len() * 12);
    let mut start = 0;
    for (at, value) in changes {
        out.push_str(&text[start..at.start]);
        out.push_str(&value);
        start = at.end;
    }
    out.push_str(&text[start..]);
    Ok(out)
}

#[test]
fn edits_paths_only() {
    let input = r##"//! Unicode 🧭 and crate:: in comments
use crate::layout::Page;
/// See [crate::layout] and [`Page`](crate::layout::Page).
/// use postext_engine::Page;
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
        .replace("[crate::", "[crate::engine::")
        .replace("(crate::", "(crate::engine::")
        .replace("postext_engine::", "postext::engine::")
        .replace("in crate::", "in crate::engine::")
        .replace("call!(postext_parse", "call!(crate::postext_parse");
    assert_eq!(result, expected);
}
