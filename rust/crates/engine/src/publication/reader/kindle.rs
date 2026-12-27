//! The panel view of Kindle for the comic pages of a fixed EPUB: an area to
//! touch over each panel, and a copy of the comic that shows the panel as
//! large as the page. Other reading systems have the regions of the comic,
//! and nothing here shows in them.
use super::super::svg;
use super::{N, Reader, Xml, comic::share};
use crate::{
    CancellationToken, Rect, Result,
    comics::{Direction, PanelBox, Sheet, Side},
};
use std::fmt::Write;

pub(super) const CSS: &str = ".target-mag-parent{display:none}\n";

/// Whether the panel started on the page of the spread that is read first.
fn continues(sheet: &Sheet, panel: &PanelBox) -> bool {
    let (frame, b) = (sheet.frame, panel.bounds);
    let crosses = match sheet.side {
        Some(Side::Left) => b.right() > frame.right() + 0.25,
        Some(Side::Right) => b.x < frame.x - 0.25,
        None => return false,
    };
    let first = if sheet.direction == Direction::Rtl { Side::Right } else { Side::Left };
    crosses && sheet.side != Some(first)
}

fn two(v: f64) -> N {
    N((v * 100.).round() / 100.)
}

impl Reader<'_> {
    /// Whether the book has the panel view: it was asked for, and some page
    /// is a comic.
    pub(super) fn enlarges(&self) -> bool {
        self.fixed && self.epub && self.options.kindle_panel_view && self.book.view.pages().any(|p| p.comic().is_some())
    }

    /// What Kindle has to know of such a book.
    pub(super) fn comic_metadata(&self, out: &mut String) -> Result<()> {
        if let Some(first) = self.book.view.page(0).filter(|_| self.enlarges()) {
            let (width, height) = self.viewport(first);
            write!(
                out,
                r#"<meta name="book-type" content="comic"/><meta name="fixed-layout" content="true"/><meta name="original-resolution" content="{}x{}"/><meta name="RegionMagnification" content="true"/>"#,
                N(width),
                N(height)
            )?;
        }
        Ok(())
    }

    /// The areas and the copies take their places from the body.
    pub(super) fn enlarged_body(&self, out: &mut String, n: usize) -> Result<()> {
        if let Some(page) = self.book.view.page(n).filter(|p| self.enlarges() && p.comic().is_some()) {
            let (width, height) = self.viewport(page);
            write!(out, r#" style="position:relative;width:{}px;height:{}px""#, N(width), N(height))?;
        }
        Ok(())
    }

    /// The panels of a page, in the order in which they are read.
    pub(super) fn enlarged_panels(
        &self,
        out: &mut String,
        n: usize,
        shared: &mut svg::Definitions,
        cancel: &CancellationToken,
    ) -> Result<()> {
        let Some(page) = self.book.view.page(n).filter(|_| self.enlarges()) else { return Ok(()) };
        let Some(comic) = page.comic() else { return Ok(()) };
        let sheet = comic.sheet();
        let b = self.leaf(page);
        let mut ordinal = 0;
        for panel in sheet.panels.iter().filter(|p| !continues(sheet, p)) {
            let Some(r) = share(panel.bounds, b) else { continue };
            ordinal += 1;
            let id = format!("mag-{n}-{}", panel.index);
            let target = format!(r#"{{"targetId":"{id}-target","ordinal":{ordinal}}}"#);
            write!(
                out,
                r#"<div class="pt-mag-tap" style="position:absolute;left:{}%;top:{}%;width:{}%;height:{}%;z-index:9;"><a class="app-amzn-magnify" data-app-amzn-magnify="{}"></a></div>"#,
                two(r.x),
                two(r.y),
                two(r.width),
                two(r.height),
                Xml(&target)
            )?;
            // The page from the corner of the panel, as much of it as fits
            // when the panel has the width or the height of the page.
            let part = r.width.max(r.height) / 100.;
            let corner = (b.x + r.x * b.width / 100., b.y + r.y * b.height / 100.);
            let area = Rect::new(corner.0, corner.1, b.width * part, b.height * part);
            write!(
                out,
                r#"<div id="{id}-target" class="target-mag-parent" aria-hidden="true"><div class="target-mag" style="position:absolute;left:0;top:0;width:100%;height:100%;overflow:hidden;">"#
            )?;
            out.push_str(&svg::part(self.book.view, (n, 0), area, &id, self.options.max_bytes, shared, cancel)?);
            out.push_str("</div></div>");
        }
        Ok(())
    }
}
