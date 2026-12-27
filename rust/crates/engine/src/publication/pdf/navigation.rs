//! Page labels and the outline tree use the same physical page array as
//! links. Each heading is a single logical item, even when it spans pages.
use super::{
    Output,
    file::{Ref, string},
};
use crate::{Page, Result, math::numbering::heading_style, publication::book::Book};
use std::fmt::Write;

fn code(p: &Page) -> Option<&'static str> {
    if p.has_explicit_label() || p.number <= 0 || p.number > i64::from(i32::MAX) {
        return None;
    }
    match &*p.number_format {
        "decimal" => Some("D"),
        "upper-roman" | "roman-upper" | "Roman" if p.number < 1_000_000 => Some("R"),
        "lower-roman" | "roman-lower" | "roman" if p.number < 1_000_000 => Some("r"),
        // PDF spells the 28th label BB. Postext uses AB.
        "upper-alpha" if p.number <= 26 => Some("A"),
        "lower-alpha" if p.number <= 26 => Some("a"),
        _ => None,
    }
}
/// Preserve ideographic separators inside a heading.
fn title(s: &str) -> String {
    let mut out = String::new();
    let mut space = false;
    for c in s.trim().chars() {
        if c != '\u{3000}' && c.is_whitespace() {
            space = true;
            continue;
        }
        if space {
            out.push(' ');
            space = false
        }
        out.push(c)
    }
    out
}
struct Entry {
    id: Ref,
    parent: usize,
    level: u8,
    children: Vec<usize>,
    count: usize,
    data: String,
}
impl Output<'_> {
    pub(super) fn navigation(&mut self) -> Result<String> {
        let mut result = String::from(" /PageLabels << /Nums [");
        let mut previous = None;
        for page in self.book.view.pages() {
            self.cancel.check()?;
            if let Some(style) = code(page) {
                if previous != Some((style, page.number)) {
                    write!(result, "{} << /S /{style}", page.index)?;
                    if page.number != 1 {
                        write!(result, " /St {}", page.number)?
                    }
                    result.push_str(" >> ");
                }
                previous = Some((style, page.number + 1))
            } else {
                write!(result, "{} << /P {} >> ", page.index, string(&page.label))?;
                previous = None
            }
        }
        result.push_str("] >>");
        if !self
            .options
            .pdf
            .outlines
            .or_else(|| self.book.view.document().config()["pdfGeneration"]["outlines"].as_bool())
            .unwrap_or(true)
        {
            return Ok(result);
        }
        let mut tree: Vec<Entry> = Vec::new();
        let mut stack = vec![0];
        let styles = &self.book.view.styles().settings;
        for (i, item) in self.book.items.iter().enumerate() {
            self.cancel.check()?;
            let read = item.read;
            let Some(level) = item.outline_level() else { continue };
            if level == 1
                && let Some((_, s)) = heading_style(read.block, styles)
                && s["runningChapter"] == false
                && s["toc"] == false
            {
                continue;
            }
            let Some(text) = read.text else { continue };
            let text = title(&text.value);
            if text.is_empty() {
                continue;
            }
            if tree.is_empty() {
                tree.push(Entry {
                    id: self.file.reserve(),
                    parent: 0,
                    level: 0,
                    children: vec![],
                    count: 0,
                    data: "/Type /Outlines".into(),
                })
            }
            while stack.len() > 1 && tree[*stack.last().unwrap()].level >= level {
                stack.pop();
            }
            let parent = *stack.last().unwrap();
            let index = tree.len();
            tree[parent].children.push(index);
            for &n in &stack {
                tree[n].count += 1;
            }
            let data = format!("/Title {}{}", string(&text), self.goto(i, true));
            tree.push(Entry { id: self.file.reserve(), parent, level, children: vec![], count: 0, data });
            stack.push(index)
        }
        if tree.is_empty() {
            return Ok(result);
        }
        write!(result, " /Outlines {} /PageMode /UseOutlines", tree[0].id)?;
        for (index, entry) in tree.iter().enumerate() {
            self.cancel.check()?;
            let mut s = format!("<< {}", entry.data);
            if index != 0 {
                let p = &tree[entry.parent];
                write!(s, " /Parent {}", p.id)?;
                let k = p.children.partition_point(|&c| c < index);
                if k > 0 {
                    write!(s, " /Prev {}", tree[p.children[k - 1]].id)?
                }
                if let Some(&next) = p.children.get(k + 1) {
                    write!(s, " /Next {}", tree[next].id)?
                }
            }
            if let (Some(&first), Some(&last)) = (entry.children.first(), entry.children.last()) {
                let sign = if index == 0 { "" } else { "-" };
                write!(s, " /First {} /Last {} /Count {sign}{}", tree[first].id, tree[last].id, entry.count)?;
            }
            s.push_str(" >>");
            self.file.write(entry.id, &s)?;
        }
        Ok(result)
    }
}

/// Where a row of a list goes. The head of a group in a list of figures or
/// tables goes to its chapter.
pub(super) fn contents_target(book: &Book<'_>, i: usize) -> Option<usize> {
    book.contents_target(i).or_else(|| {
        let entry = book.items[i].read.first.contents_entry().filter(|e| e.resource.is_none())?;
        let at = *book.view.locations(entry.target).first()?;
        book.locate(book.view.fragment(at)?, at).filter(|&target| target != i)
    })
}
