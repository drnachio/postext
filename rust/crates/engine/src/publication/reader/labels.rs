//! The words that a figure sets on its picture. In a book whose text the
//! reader sets they are drawn over the picture, and written after it for
//! those who do not see them. A fixed page has them in its drawing.
use super::{N, Reader, Xml};
use crate::{
    Page, Point, Result,
    vdt::{Fragment, Image, Object},
};
use std::fmt::Write;

/// Whether an object has words drawn on it.
pub(super) fn drawn(object: Option<&Object>) -> bool {
    matches!(object, Some(Object::Image(img)) if img.labels.as_ref().is_some_and(|l| !l.items.is_empty()))
}

impl Reader<'_> {
    /// Opens the box that holds a picture and its words.
    pub(super) fn open_labels(&self, out: &mut String, img: &Image) {
        // A picture cut to its safe area fills the width it is given.
        let cut = img.crop.is_some() && img.video.is_none();
        out.push_str(if cut { r#"<span class="pt-labelled pt-cut">"# } else { r#"<span class="pt-labelled">"# });
    }

    /// The words over the picture, and the end of its box.
    pub(super) fn close_labels(&self, out: &mut String, i: usize, img: &Image) -> Result<()> {
        if let Some(svg) = super::super::svg::labels(self.book.view, img, i, self.options.max_bytes)? {
            out.push_str(&svg);
        }
        out.push_str("</span>");
        Ok(())
    }

    /// The words of the labels as a list. Those without a place are in the
    /// description of the picture.
    pub(super) fn label_list(&self, out: &mut String, img: &Image) -> Result<()> {
        let words = img.labels.iter().flat_map(|l| l.items.iter()).map(|l| l.reading()).filter(|s| !s.is_empty());
        let mut open = false;
        for text in words {
            if !open {
                out.push_str(r#"<ul class="pt-figure-labels">"#);
                open = true;
            }
            write!(out, "<li>{}</li>", Xml(&text))?;
        }
        if open {
            out.push_str("</ul>");
        }
        Ok(())
    }

    /// The text of the labels over a fixed page, to be read and selected.
    pub(super) fn label_copy(&self, out: &mut String, page: &Page, f: &Fragment, img: &Image) -> Result<()> {
        let sheet = page.bounds;
        let share = |v: f64, all: f64| N(100. * v / all);
        for label in img.labels.iter().flat_map(|l| l.items.iter()) {
            let map = label.placement(img.bounds.origin()).then(f.transform);
            let [a, b, c, d, ..] = map.0.map(N);
            for (line, text) in label.rows() {
                let r = line.bounds;
                let at = map.apply(Point::new(r.x, r.y));
                let size = line.line.runs.first().map_or(line.line.height * 0.8, |r| r.size);
                let size = if self.epub {
                    format!("{}px", N(self.viewport(page).0 * size / sheet.width))
                } else {
                    format!("{}cqw", share(size, sheet.width))
                };
                let class = if self.web.is_some() { "line pt-figure-label" } else { "line" };
                write!(
                    out,
                    r#"<span class="{class}" dir="{}" style="left:{}%;top:{}%;width:{}%;height:{}%;font-size:{size}{}"#,
                    if line.line.rtl { "rtl" } else { "ltr" },
                    share(at.x, sheet.width),
                    share(at.y, sheet.height),
                    share(r.width, sheet.width),
                    share(r.height, sheet.height),
                    if line.line.writing.vertical() { ";writing-mode:vertical-rl" } else { "" },
                )?;
                if label.turn != 0. {
                    write!(out, ";transform:matrix({a},{b},{c},{d},0,0)")?;
                }
                write!(out, "\">{} </span>", Xml(&text))?;
            }
        }
        Ok(())
    }
}
