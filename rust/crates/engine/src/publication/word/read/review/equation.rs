//! Treat layout changes and authored equation changes independently.
//! Reuse the native formula parser after an Office Math fingerprint
//! changes. The tag and label in the source are outside the Office run.
use super::{ChangeKind, Edit};
use crate::math::{Formula, Node};
use std::ops::Range;

fn effective(mut node: &Node) -> &Node {
    while node.name() == "mrow"
        && node.attributes().next().is_none()
        && let [one] = node.children()
    {
        node = one;
    }
    node
}
fn equivalent(a: &Node, b: &Node) -> bool {
    let (a, b) = (effective(a), effective(b));
    a.name() == b.name()
        && a.text() == b.text()
        && a.attributes().eq(b.attributes())
        && a.children().len() == b.children().len()
        && a.children().iter().zip(b.children()).all(|(l, r)| equivalent(l, r))
}
fn metadata(tex: &str) -> (String, Vec<&str>) {
    let mut body = String::new();
    let mut kept = vec![];
    let mut rest = tex;
    while let Some((head, tail)) = rest.split_once('\\') {
        body.push_str(head);
        let tag = ["tag*", "tag", "label"]
            .into_iter()
            .find(|k| tail.strip_prefix(k).is_some_and(|s| s.trim_start().starts_with('{')));
        if let Some(name) = tag {
            let inner = tail[name.len()..].trim_start();
            let mut depth = 0;
            let mut escaped = false;
            let close = inner.char_indices().find_map(|(i, c)| {
                if escaped {
                    escaped = false;
                    return None;
                }
                if c == '\\' {
                    escaped = true;
                }
                if c == '{' {
                    depth += 1;
                }
                if c == '}' {
                    depth -= 1;
                    if depth == 0 {
                        return Some(i + 1);
                    }
                }
                None
            });
            if let Some(end) = close {
                let len = 1 + tail.len() - inner.len() + end;
                kept.push(&rest[head.len()..head.len() + len]);
                rest = &inner[end..];
                continue;
            }
        }
        body.push('\\');
        rest = tail;
        if let Some(t) = tail.strip_prefix('\\') {
            body.push('\\');
            rest = t;
        }
    }
    body.push_str(rest);
    (body, kept)
}
pub(super) fn contribution(at: Range<usize>, source: &str, tex: &str) -> Option<Edit> {
    let s = source.trim();
    let parts = [("$$", "$$", true), (r"\[", r"\]", true), (r"\(", r"\)", false), ("$", "$", false)];
    let reject = || {
        Some(Edit {
            at: at.clone(),
            text: tex.into(),
            kind: ChangeKind::Text,
            citation: None,
            issue: Some(super::Issue::Rejected("unsupported-math", source.into())),
        })
    };
    let Some((inner, display)) = parts
        .into_iter()
        .find_map(|(open, close, display)| Some((s.strip_prefix(open)?.strip_suffix(close)?, display)))
    else {
        return reject();
    };
    let (body, kept) = metadata(inner);
    if body.trim() == tex.trim() {
        return None;
    }
    if tex.trim().is_empty() || tex.contains('$') {
        return reject();
    }
    let Ok(next) = Formula::parse(tex, display) else {
        return reject();
    };
    if let Ok(original) = Formula::parse(&body, display)
        && equivalent(original.root(), next.root())
    {
        return None;
    }
    let fence = if display { "$$" } else { "$" };
    let mut text = format!("{fence}{}", tex.trim_end());
    for part in kept {
        text.push(' ');
        text.push_str(part);
    }
    text.push_str(fence);
    Some(Edit { at, text, kind: ChangeKind::Text, citation: None, issue: None })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn properties_alone_preserve_tex_and_replacements_keep_authored_numbers() {
        assert!(contribution(0..10, "$x^2 + 1$", "x^{2}+1").is_none());
        let next = contribution(0..10, r"\[ x^2 \tag*{A_{1}}\label{key}\]", "x^{3}").unwrap();
        assert_eq!(next.text, r"$$x^{3} \tag*{A_{1}} \label{key}$$");
        assert!(contribution(0..10, "$x$", "a$b").unwrap().issue.is_some());
    }
}
