//! Header design destinations use the book's logical anchors even when
//! the text is repeated on several lines or followed by a generated label.
use super::{Book, external, words};
use crate::vdt::{HeadingBand, HeadingContent, HeadingElement, Role, RunningElement};

pub(in crate::publication) enum Destination<'a> {
    Item(usize),
    Url(&'a str),
}

impl<'a> Book<'a> {
    pub fn heading(&self, item: usize) -> Option<&'a HeadingBand> {
        let read = self.items.get(item)?.read;
        if !matches!(read.first.role, Role::Heading(_)) || read.first.hidden {
            return None;
        }
        let at = read.location;
        self.view.page(at.page)?.heading_band(at.fragment).filter(|b| b.advanced)
    }

    /// Whether a heading is the other half of a spread: its design prints no
    /// words, and goes on with the picture of the heading before it, which has
    /// the same title.
    pub fn spread_half(&self, item: usize) -> bool {
        let files = |i| {
            self.heading(i).into_iter().flat_map(|b| b.elements.iter()).filter_map(|el| match &el.content {
                HeadingContent::Image(img) if !img.decorative => img.file.as_deref(),
                _ => None,
            })
        };
        let Some(band) = self.heading(item).filter(|_| files(item).next().is_some()) else { return false };
        if band.elements.iter().any(|el| matches!(el.content, HeadingContent::Text { .. })) {
            return false;
        }
        let title = |i: usize| self.items[i].read.text.map(|t| words(&t.value));
        let headings = |&i: &usize| matches!(self.items[i].read.first.role, Role::Heading(_));
        let Some(before) = (0..item).rev().find(headings) else { return false };
        title(before) == title(item) && files(item).all(|file| files(before).any(|f| f == file))
    }

    pub fn destination<'b>(&self, href: &'b str) -> Option<Destination<'b>> {
        if href.starts_with('#') {
            let written = || unescaped(href).and_then(|key| self.target(&key));
            self.target(href).or_else(written).map(Destination::Item)
        } else {
            external(href).then_some(Destination::Url(href))
        }
    }

    /// Where a picture leads: to what the place that shows it says, or else
    /// its resource. A film leads to its own page.
    pub fn picture_link(&self, place: Option<&'a crate::Block>, img: &'a crate::vdt::Image) -> Option<Destination<'a>> {
        if img.video.is_some() {
            return img.video_link().map(Destination::Url);
        }
        let own = place.filter(|b| matches!(b.kind, crate::BlockKind::Resource(_))).and_then(|b| b.attrs.get("link"));
        let link = own.map(|s| s.as_str()).or_else(|| {
            let spec = self.view.document().resource(&img.id)?.metadata();
            spec["link"].as_str()
        });
        self.destination(link?.trim())
    }

    pub fn heading_action<'b>(&self, el: &'b HeadingElement) -> Option<Destination<'b>> {
        if el.bounds.width <= 0. || el.bounds.height <= 0. {
            return None;
        }
        self.destination(el.href.as_deref()?)
    }

    /// Where a running head, a folio or an ornament of the page leads.
    pub fn running_action<'b>(&self, el: &'b RunningElement) -> Option<Destination<'b>> {
        if el.bounds.width <= 0. || el.bounds.height <= 0. {
            return None;
        }
        self.destination(el.href.as_deref()?)
    }

    pub fn running_label(&self, page: &crate::Page, el: &RunningElement) -> String {
        super::super::svg::label(self.view, page.index, el)
    }

    pub fn heading_label(&self, item: usize, el: &HeadingElement) -> String {
        let label = match &el.content {
            HeadingContent::Text { lines, .. } => self.items[item].read.first.lines[lines.clone()]
                .iter()
                .map(|line| line.line.accessible_text().to_string())
                .collect::<Vec<_>>()
                .join(" "),
            HeadingContent::Image(img) => self.alternative(img).to_owned(),
            _ => String::new(),
        };
        if label.trim().is_empty() { el.href.as_deref().unwrap_or_default().into() } else { label }
    }
}

/// A heading's additional value, ready for a reading format. A simple
/// field can be longer than the visible label. Composites and marked
/// fields retain the displayed rows, including their logical run order.
pub(in crate::publication) struct Field<'a> {
    pub text: String,
    pub styled: Option<&'a [crate::PlacedLine]>,
    pub italic: bool,
}

impl<'a> Book<'a> {
    pub fn heading_fields(&self, item: usize, title: &str, band: &'a HeadingBand) -> Vec<Field<'a>> {
        use crate::vdt::HeadingText;
        use std::collections::BTreeSet;
        let read = self.items[item].read;
        let mut seen = BTreeSet::from([title.trim().to_owned()]);
        let mut fields = Vec::new();
        let mut letter = None;
        for element in band.elements.iter() {
            let HeadingContent::Text { lines, origin, .. } = &element.content else { continue };
            let rows = &read.first.lines[lines.clone()];
            if rows.is_empty() {
                continue;
            }
            let opening = letter.take();
            let (text, styled) = match origin {
                HeadingText::Attribute { key, marked: false } => {
                    let Some(raw) = read.block.attrs.get(&**key) else { continue };
                    (
                        raw.replace("\\n", "\n")
                            .lines()
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .collect::<Vec<_>>()
                            .join(", "),
                        None,
                    )
                }
                HeadingText::Attribute { marked: true, .. } | HeadingText::Composite => {
                    (rows.iter().map(|l| l.text()).collect::<Vec<_>>().join(" ").trim().to_owned(), Some(rows))
                }
                HeadingText::Initial => {
                    letter = Some(rows[0].text());
                    continue;
                }
                HeadingText::Title | HeadingText::Generated => continue,
            };
            // The letter set apart belongs to the first word again. A
            // plain attribute already has it.
            let (text, styled) = match (opening, styled) {
                (Some(letter), Some(_)) => (format!("{letter}{text}"), None),
                _ => (text, styled),
            };
            if !text.is_empty() && seen.insert(text.clone()) {
                let italic = rows[0].line.runs.first().is_some_and(|r| r.italic);
                fields.push(Field { text, styled, italic });
            }
        }
        // A playbill can stack the words of the title in separate
        // attributes. Consume only a contiguous, complete repetition.
        let norm = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
        let target = norm(title);
        let mut start = 0;
        while start < fields.len() {
            let mut tail = target.as_str();
            let mut end = None;
            for (index, field) in fields.iter().enumerate().skip(start) {
                let Some(rest) = tail.strip_prefix(&norm(&field.text)) else { break };
                if rest.is_empty() {
                    end = Some(index + 1);
                    break;
                }
                let Some(rest) = rest.strip_prefix(' ') else { break };
                tail = rest;
            }
            if let Some(end) = end {
                fields.drain(start..end);
            } else {
                start += 1;
            }
        }
        fields
    }
}

/// A place whose letters are written as in an address, `#cap%C3%ADtulo`.
pub(super) fn unescaped(href: &str) -> Option<String> {
    let mut parts = href.split('%');
    let mut out = parts.next()?.as_bytes().to_vec();
    let mut any = false;
    for part in parts {
        let code = part.get(..2).filter(|c| c.bytes().all(|b| b.is_ascii_hexdigit()));
        out.push(u8::from_str_radix(code?, 16).ok()?);
        out.extend_from_slice(&part.as_bytes()[2..]);
        any = true;
    }
    String::from_utf8(out).ok().filter(|_| any)
}
