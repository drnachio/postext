//! The title and the tab of a frame of a composed page. The frame has them
//! and not its text, so they are read with the first thing that it holds.
//! A box whose design sets its words is a drawing, such as the letters to
//! trace on their lines.
use super::{Reader, Xml, assets::Picture, opening::Piece};
use crate::{
    Fragment, Result,
    vdt::{ComposedFrame, FramePanel, Location},
};
use std::{collections::BTreeSet, fmt::Write};

/// The frames whose titles have been read.
pub(super) type Titled = BTreeSet<(usize, usize)>;

/// The words that the design of a box sets, a line for each text.
fn drawn(f: &Fragment) -> Option<&str> {
    let words = &f.callout.as_ref()?.art.as_ref()?.printed;
    (!words.is_empty()).then_some(words)
}

/// Whether a box is a drawing: its design sets what it holds, also when that
/// is nothing but the lines to trace.
pub(super) fn drawing(view: &crate::Snapshot, f: &Fragment) -> bool {
    let Some(frame) = f.callout.as_ref().filter(|c| c.art.as_ref().is_some_and(|art| !art.elements.is_empty())) else {
        return false;
    };
    let styles = crate::style::array(&view.styles().settings["calloutStyles"]);
    let design = styles.iter().find(|s| s["id"] == *frame.style).map(|s| &s["design"]);
    drawn(f).is_some() || design.is_some_and(|d| d["setsContent"] == true && d["enabled"] != false)
}

impl Reader<'_> {
    pub(super) fn drawn_box(&self, out: &mut String, i: usize) -> Result<bool> {
        let Some(&n) = self.assets.images.get(&Picture::Drawn(i)) else { return Ok(false) };
        let f = self.book.items[i].read.first;
        let Some(frame) = f.callout.as_ref() else { return Ok(false) };
        let mut said: Vec<&str> = vec![];
        let titles = frame.header.iter().map(|l| l.text()).chain(frame.label.iter().map(|tab| tab.line.text()));
        for text in drawn(f).into_iter().flat_map(str::lines).chain(titles) {
            // A word to trace is repeated along its line.
            if !text.trim().is_empty() && !said.contains(&text.trim()) {
                said.push(text.trim());
            }
        }
        out.push_str(r#"<img class="pt-callout-drawing" style="display:block;width:100%" "#);
        self.source(out, n, &said.join(" · "))?;
        out.push('\n');
        Ok(true)
    }

    /// The frame that a fragment stands in, the first time it is asked for.
    fn opened(&self, at: Location, done: &mut Titled) -> Option<(&ComposedFrame, &FramePanel)> {
        let composed = self.book.view.page(at.page)?.composed.as_ref()?;
        let holds = |f: &ComposedFrame| f.facing.is_none() && f.fragments.contains(&at.fragment);
        let n = composed.frames.iter().position(holds)?;
        let frame = &composed.frames[n];
        let panel = frame.panel.as_deref()?;
        done.insert((at.page, n)).then_some((frame, panel))
    }

    pub(super) fn frame_title(&self, out: &mut String, at: Location, done: &mut Titled) -> Result<()> {
        let Some((_, panel)) = self.opened(at, done) else { return Ok(()) };
        let told = if panel.repeated { 0 } else { panel.title.len() };
        let title: String = (0..told).filter_map(|n| panel.exchange_title_text(n)).collect();
        if !title.trim().is_empty() {
            writeln!(out, r#"<p class="pt-callout-title">{}</p>"#, Xml(title.trim()))?;
        }
        if let Some(label) = panel.label.as_ref().filter(|l| !l.text().trim().is_empty()) {
            writeln!(out, r#"<p class="pt-callout-label">{}</p>"#, Xml(label.text()))?;
        }
        Ok(())
    }

    /// The same over a page, line by line where the frame shows them.
    pub(super) fn frame_pieces(&self, at: Location, done: &mut Titled) -> Vec<Piece<'_>> {
        let Some((frame, panel)) = self.opened(at, done) else { return vec![] };
        let place = |line| {
            let piece = Piece::from(line);
            Piece { bounds: frame.content_transform.bounds(piece.bounds), ..piece }
        };
        let title = panel.title.iter().filter(|_| !panel.repeated);
        title.chain(&panel.label).map(place).collect()
    }
}
