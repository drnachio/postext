//! Comic pages, spreads and strips as text. A reflowable book shows each
//! panel as it is cut in print, with its words below. A fixed page has the
//! words over its drawing, and an EPUB lists its panels as regions.
use super::super::svg::contours;
use super::{N, Reader, Xml, assets::Picture};
use crate::{
    Color, Error, Page, Rect, Result,
    comics::{
        PanelBox, PlacedPicture, Role, Sheet,
        lettering::{panel::Balloon, sheet::PlacedBalloon},
    },
    vdt::{Comic, ComicReading, Fragment, Object, PanelDrawing},
};
use std::collections::BTreeMap;
use std::fmt::Write;

/// What a balloon is to a reader. Words without a speaker are narration.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Speech,
    Caption,
    Sound,
}
impl Kind {
    fn of(b: &Balloon) -> Self {
        match b.role {
            Role::Sound => Self::Sound,
            Role::Speech if b.speaker.is_some() => Self::Speech,
            _ => Self::Caption,
        }
    }
    fn class(self) -> &'static str {
        match self {
            Self::Speech => "pt-comic-line",
            Self::Caption => "pt-comic-caption",
            Self::Sound => "pt-comic-sfx",
        }
    }
    /// The class and the kind of a balloon over its page in HTML.
    fn web(self) -> (&'static str, &'static str) {
        match self {
            Self::Speech => ("pt-comic-balloon", "speech"),
            Self::Caption => ("pt-comic-caption", "caption"),
            Self::Sound => ("pt-comic-sfx", "sfx"),
        }
    }
    /// The term for a region of an EPUB.
    fn region(self) -> &'static str {
        match self {
            Self::Speech => "balloon",
            Self::Caption => "text-area",
            Self::Sound => "sound-area",
        }
    }
}

fn colour(value: &str) -> Result<Color> {
    Color::from_hex(value).ok_or_else(|| Error::Layout(format!("invalid comic ink {value}")))
}

/// The box of a panel or a balloon in percent of the page. What is past the
/// edge of the page does not count.
pub(super) fn share(b: Rect, page: Rect) -> Option<Rect> {
    let b = Rect { x: b.x - page.x, y: b.y - page.y, ..b };
    let cut = |v: f64, all: f64| (100. * v / all).clamp(0., 100.);
    let (x, y) = (cut(b.x, page.width), cut(b.y, page.height));
    let (w, h) = (cut(b.right(), page.width) - x, cut(b.bottom(), page.height) - y);
    (w > 0. && h > 0.).then_some(Rect { x, y, width: w, height: h })
}

/// That box as an address.
fn region(b: Rect, page: Rect) -> Option<String> {
    let r = share(b, page)?;
    let n = |v: f64| N((v * 100.).round() / 100.);
    Some(format!("#xywh=percent:{},{},{},{}", n(r.x), n(r.y), n(r.width), n(r.height)))
}

/// The direction in which most of the comic pages are read.
pub(super) fn direction(view: &crate::Snapshot) -> Option<crate::comics::Direction> {
    use crate::comics::Direction::Rtl;
    let mut pages = view.pages().filter_map(|p| Some(p.comic()?.sheet().direction));
    let first = pages.next()?;
    let (mut same, mut other) = (1, 0);
    for direction in pages {
        if direction == first { same += 1 } else { other += 1 }
    }
    let right = (first == Rtl) == (same >= other);
    Some(if right { Rtl } else { crate::comics::Direction::Ltr })
}

impl Reader<'_> {
    fn speaker<'a>(&'a self, b: &'a Balloon) -> Option<&'a str> {
        let id = b.speaker.as_deref().filter(|_| Kind::of(b) == Kind::Speech)?;
        let cast = self.book.view.styles().settings["comics"]["cast"].as_array();
        let name = cast.and_then(|all| all.iter().find(|c| c["id"] == id)?["name"].as_str());
        Some(name.map(str::trim).filter(|s| !s.is_empty()).unwrap_or(id))
    }

    /// A comic in the text of a chapter.
    pub(super) fn comic(&self, out: &mut String, i: usize, board: &Comic) -> Result<()> {
        let item = &self.book.items[i];
        let strip = board.strip();
        let above = strip.is_some_and(|s| s.caption_above);
        let tag = if strip.is_some() { "figure" } else { "section" };
        write!(out, r#"<{tag} id="{}""#, item.key)?;
        self.assets.directives.at(i).attribute(out, "pt-comic")?;
        if strip.is_none() {
            // The comic is a group, and each of its panels a figure.
            out.push_str(" role=\"group\"");
        }
        out.push('>');
        if above {
            self.figcaption(out, i, false)?;
        }
        for &(_, page) in &item.breaks {
            self.page_mark(out, page)?
        }
        let (sheet, drawings) = board.whole()?;
        let mut words: BTreeMap<usize, Vec<&Balloon>> = BTreeMap::new();
        for panel in board.text().panels() {
            words.entry(panel.index()).or_default().extend(panel.balloons());
        }
        for (panel, drawing) in sheet.panels.iter().zip(&drawings) {
            self.panel(out, i, &sheet, panel, drawing)?;
            for b in words.remove(&panel.index).into_iter().flatten() {
                self.words(out, b)?;
            }
        }
        if above {
            self.resource_note(out, i)?;
        } else {
            self.figcaption(out, i, true)?;
        }
        writeln!(out, "</{tag}>")?;
        Ok(())
    }

    fn words(&self, out: &mut String, b: &Balloon) -> Result<()> {
        let text = b.plain_text();
        if text.is_empty() {
            return Ok(());
        }
        let kind = Kind::of(b);
        write!(out, r#"<p class="{}">"#, kind.class())?;
        if let Some(name) = self.speaker(b) {
            write!(out, "<b>{}</b>: ", Xml(name))?;
        }
        if kind == Kind::Sound {
            write!(out, "<i>{}</i>", Xml(&text))?;
        } else {
            write!(out, "{}", Xml(&text))?;
        }
        out.push_str("</p>\n");
        Ok(())
    }

    /// A panel cut to its outline, with its border and its cut-out. The
    /// units of the drawing are those of the sheet.
    fn panel(&self, out: &mut String, i: usize, sheet: &Sheet, panel: &PanelBox, drawing: &PanelDrawing) -> Result<()> {
        if panel.art.is_none() && panel.overlay.is_none() && panel.background.is_none() {
            return Ok(());
        }
        let b = panel.bounds.expand(if drawing.paths.border.is_some() { panel.border_width / 2. } else { 0. });
        let key = &self.book.items[i].key;
        let css = 96. / sheet.dpi;
        write!(
            out,
            r#"<div class="pt-comic-panel" id="{key}p{}"><svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{}" height="{}" viewBox="{} {} {} {}""#,
            panel.index + 1,
            N(b.width * css),
            N(b.height * css),
            N(b.x),
            N(b.y),
            N(b.width),
            N(b.height)
        )?;
        if panel.art.is_some() || panel.overlay.is_some() {
            write!(out, r#" role="img" aria-label="{}""#, Xml(&panel.alternative()))?;
        } else {
            out.push_str(r#" aria-hidden="true""#);
        }
        write!(out, r#" focusable="false"><defs><clipPath id="{key}p{}c"><path d=""#, panel.index + 1)?;
        contours(out, &drawing.paths.clip)?;
        write!(out, r##""/></clipPath></defs><g clip-path="url(#{key}p{}c)">"##, panel.index + 1)?;
        if let Some(fill) = panel.background.as_deref() {
            let r = panel.bounds;
            write!(
                out,
                r#"<rect x="{}" y="{}" width="{}" height="{}" fill="{}"/>"#,
                N(r.x),
                N(r.y),
                N(r.width),
                N(r.height),
                colour(fill)?.hex()
            )?;
        }
        if let Some(art) = &panel.art {
            self.placed(out, Picture::Panel(i, panel.index, false), art)?;
        }
        out.push_str("</g>");
        if let Some(border) = &drawing.paths.border {
            out.push_str("<path d=\"");
            contours(out, border)?;
            write!(
                out,
                r#"" fill="none" stroke="{}" stroke-width="{}" stroke-linejoin="round"/>"#,
                colour(&panel.border_color)?.hex(),
                N(panel.border_width)
            )?;
        }
        if let Some(art) = &panel.overlay {
            self.placed(out, Picture::Panel(i, panel.index, true), art)?;
        }
        out.push_str("</svg></div>\n");
        Ok(())
    }

    /// A whole picture where the panel needs it. In a page of HTML, which
    /// has its pictures inside, later panels point to the first use.
    fn placed(&self, out: &mut String, slot: Picture, art: &PlacedPicture) -> Result<()> {
        let b = art.placement.bounds;
        if b.width <= 0. || b.height <= 0. {
            return Ok(());
        }
        let file = self.assets.images[&slot];
        let (sx, x) = if art.placement.mirrored { (-b.width, b.right()) } else { (b.width, b.x) };
        // One picture of 1000 units, set to its place by the group.
        write!(out, r#"<g transform="matrix({} 0 0 {} {} {})">"#, N(sx / 1000.), N(b.height / 1000.), N(x), N(b.y))?;
        let size = r#"width="1000" height="1000" preserveAspectRatio="none""#;
        let resource = &self.assets.files[file];
        if self.epub {
            write!(out, r#"<image {size} xlink:href="../{}"/>"#, resource.path)?;
        } else if self.assets.first_panel.get(&file) == Some(&slot) {
            write!(out, r#"<image id="pt-art-{file}" {size} href=""#)?;
            resource.asset.append_url(out);
            out.push_str("\"/>");
        } else {
            write!(out, r##"<use href="#pt-art-{file}"/>"##)?;
        }
        out.push_str("</g>");
        Ok(())
    }

    /// The words of a comic over the drawing of its page.
    pub(super) fn comic_copy(&self, out: &mut String, page: &Page, board: &Comic) -> Result<()> {
        for entry in board.reading_order() {
            match entry {
                ComicReading::Illustration(panel) => {
                    out.push_str("<span");
                    if self.web.is_some() {
                        write!(out, r#" class="pt-comic-panel" data-panel="{}""#, panel.index)?;
                    }
                    write!(out, r#" role="img" aria-label="{}"></span>"#, Xml(&panel.alternative()))?
                }
                ComicReading::Balloon(placed, _) => self.balloon(out, page, placed)?,
            }
        }
        Ok(())
    }

    fn balloon(&self, out: &mut String, page: &Page, placed: PlacedBalloon<'_>) -> Result<()> {
        let b = placed.balloon;
        let own = placed.bounds();
        if b.plain_text().is_empty() || own.width <= 0. || own.height <= 0. {
            return Ok(());
        }
        let mut who = "pt-who";
        if self.web.is_some() {
            who = "pt-who pt-comic-speaker";
            let (class, kind) = Kind::of(b).web();
            write!(out, r#"<p class="{class}" data-balloon="{}" data-kind="{kind}""#, Xml(&b.id))?;
            if let Some(id) = b.speaker.as_deref() {
                write!(out, " data-speaker=\"{}\"", Xml(id))?;
            }
            out.push('>');
        } else {
            out.push_str("<p>");
        }
        if let Some(name) = self.speaker(b) {
            write!(out, r#"<span class="{who}">{}: </span>"#, Xml(name))?;
        }
        let share = |v: f64, all: f64| N(100. * v / all);
        write!(
            out,
            r#"<span class="line" style="left:{}%;top:{}%;width:{}%;height:{}%"#,
            share(own.x, page.bounds.width),
            share(own.y, page.bounds.height),
            share(own.width, page.bounds.width),
            share(own.height, page.bounds.height)
        )?;
        if b.rotate != 0. || b.skew != 0. {
            let [a, c, d, e, ..] = placed.effect().0.map(N);
            write!(out, ";transform-origin:center;transform:matrix({a},{c},{d},{e},0,0)")?;
        }
        out.push_str("\">");
        let blocks = std::iter::once(&b.text.block).chain(b.text.readings.iter().map(|r| &r.block));
        let mut ink = b.text.ink.iter();
        for block in blocks {
            for line in block.lines.iter().filter(|line| !line.text.trim().is_empty()) {
                let Some(&area) = ink.next() else { break };
                let r = area.translate(placed.offset);
                let size = if self.epub {
                    format!("{}px", N(self.zoom(page) * block.face.size))
                } else {
                    format!("{}cqw", share(block.face.size, page.bounds.width))
                };
                write!(
                    out,
                    r#"<span class="line" dir="{}" style="left:{}%;top:{}%;width:{}%;height:{}%;font-size:{size}{}">{} </span>"#,
                    if block.rtl { "rtl" } else { "ltr" },
                    share(r.x - own.x, own.width),
                    share(r.y - own.y, own.height),
                    share(r.width, own.width),
                    share(r.height, own.height),
                    if block.vertical.is_some() { ";writing-mode:vertical-rl" } else { "" },
                    Xml(line.text.trim())
                )?;
            }
        }
        out.push_str("</span></p>");
        Ok(())
    }

    /// The panels of the fixed pages of an EPUB, in their reading order,
    /// with the balloons of each one. A panel across the spine of a spread
    /// has a region on both pages.
    pub(super) fn regions(&self) -> Result<Option<String>> {
        let view = self.book.view;
        let all = |n: usize| view.page(n).into_iter().flat_map(|p| p.fragments.iter()).filter_map(Fragment::comic);
        let mut list = String::new();
        for n in 0..self.count() {
            for board in all(n) {
                let mut leaves = vec![(n, board)];
                if let Some(pair) = board.spread() {
                    let mate = |at: usize| {
                        all(at).find(|b| b.spread().is_some_and(|s| std::ptr::eq(s, pair))).map(|b| (at, b))
                    };
                    if n.checked_sub(1).and_then(mate).is_some() {
                        // It went with the page before.
                        continue;
                    }
                    leaves.extend(mate(n + 1));
                }
                self.panels(&mut list, &leaves)?;
            }
        }
        if list.is_empty() {
            return Ok(None);
        }
        let mut s = self.root(&self.book.meta.title);
        write!(
            s,
            "</head><body><nav epub:type=\"region-based\" id=\"regions\">\n<ol>\n{list}</ol>\n</nav></body></html>\n"
        )?;
        Ok(Some(s))
    }

    /// The page as high as its document, which has whole pixels.
    pub(super) fn leaf(&self, page: &Page) -> Rect {
        let (width, height) = self.viewport(page);
        let area = self.shown(page);
        Rect { height: area.width * height / width, ..area }
    }

    fn panels(&self, out: &mut String, leaves: &[(usize, &Comic)]) -> Result<()> {
        let area = |n: usize, b: Rect| {
            let part = region(b, self.leaf(self.book.view.page(n)?))?;
            Some(format!(r#"<a href="{}{part}"></a>"#, self.path(n)))
        };
        let count = leaves.iter().flat_map(|(_, b)| &b.sheet().panels).map(|p| p.index + 1).max().unwrap_or(0);
        for index in 0..count {
            let places: Vec<_> = leaves
                .iter()
                .filter_map(|&(n, board)| area(n, board.sheet().panels.iter().find(|p| p.index == index)?.bounds))
                .collect();
            if places.is_empty() {
                continue;
            }
            out.push_str("<li epub:type=\"panel\">");
            match &places[..] {
                [one] => out.push_str(one),
                more => write!(out, "<span>{}</span>", more.concat())?,
            }
            let mut words: Vec<_> = leaves
                .iter()
                .flat_map(|&(n, board)| board.balloons().map(move |(placed, _)| (n, placed)))
                .filter(|(_, placed)| placed.panel.index() == index && !placed.balloon.plain_text().is_empty())
                .collect();
            words.sort_by_key(|(_, placed)| placed.balloon.order);
            let words: Vec<_> = words
                .iter()
                .filter_map(|&(n, placed)| Some((Kind::of(placed.balloon), area(n, placed.bounds())?)))
                .collect();
            if !words.is_empty() {
                out.push_str("\n<ol>\n");
                for (kind, link) in words {
                    writeln!(out, r#"<li epub:type="{}">{link}</li>"#, kind.region())?;
                }
                out.push_str("</ol>\n");
            }
            out.push_str("</li>\n");
        }
        Ok(())
    }
}

/// Whether a comic of this object draws panels in the text.
pub(super) fn drawn(object: Option<&Object>) -> bool {
    matches!(object, Some(Object::Comic(_)))
}
