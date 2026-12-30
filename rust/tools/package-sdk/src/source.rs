//! Only the namespace of an internal crate changes in the standalone package.
//! Use token spans rather than text substitution so literals, macro input
//! strings and comments retain their exact bytes. The documentation is text:
//! its links and the paths of its examples follow the namespace.
use proc_macro2::{TokenStream, TokenTree};
use std::collections::BTreeSet;
use std::ops::Range;

type Change = (Range<usize>, String);

/// Where the code of a crate goes in the package.
pub struct Place<'a> {
    pub name: &'a str,
    pub internal: &'a BTreeSet<String>,
    /// What the crates around it turn on. The package has no such features.
    pub features: &'a BTreeSet<String>,
}

fn edits(tokens: TokenStream, place: &Place, changes: &mut Vec<Change>) {
    let mut tokens = tokens.into_iter().peekable();
    while let Some(tok) = tokens.next() {
        match tok {
            TokenTree::Group(g) => edits(g.stream(), place, changes),
            TokenTree::Ident(ident)
                if ident == "feature" && matches!(tokens.peek(),Some(TokenTree::Punct(p)) if p.as_char()=='=') =>
            {
                let Some(TokenTree::Literal(value)) = tokens.clone().nth(1) else { continue };
                if place.features.contains(value.to_string().trim_matches('"')) {
                    // Always true, also in `not` and `any`.
                    changes.push((ident.span().byte_range().start..value.span().byte_range().end, "all()".into()));
                }
            }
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
                    changes.push((range.end..range.end, format!("::{}", place.name)))
                } else if place.internal.contains(&word) {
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

impl Place<'_> {
    pub fn relocate(&self, text: &str) -> Result<String, proc_macro2::LexError> {
        let mut changes = vec![];
        edits(text.parse()?, self, &mut changes);
        documentation(text, self.name, &mut changes);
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
    let place = Place { name: "engine", internal: &names, features: &BTreeSet::new() };
    let result = place.relocate(input).unwrap();
    let expected = input
        .replace("use crate::", "use crate::engine::")
        .replace("[crate::", "[crate::engine::")
        .replace("(crate::", "(crate::engine::")
        .replace("postext_engine::", "postext::engine::")
        .replace("in crate::", "in crate::engine::")
        .replace("call!(postext_parse", "call!(crate::postext_parse");
    assert_eq!(result, expected);
}

#[test]
fn turns_on_what_the_other_crates_ask() {
    let on = BTreeSet::from(["recall".to_owned()]);
    let place = Place { name: "postext_shaping", internal: &BTreeSet::new(), features: &on };
    let input = "#[cfg(feature = \"recall\")]\nmod a;\n#[cfg(not(feature = \"recall\"))]\nmod b;\n#[cfg(feature = \"wide\")]\nmod c;";
    let expected = "#[cfg(all())]\nmod a;\n#[cfg(not(all()))]\nmod b;\n#[cfg(feature = \"wide\")]\nmod c;";
    assert_eq!(place.relocate(input).unwrap(), expected);
}
