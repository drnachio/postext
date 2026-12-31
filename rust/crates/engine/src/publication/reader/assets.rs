use super::super::{ExportOptions, book::Book, media::Asset, svg, xml::Number as N};
use crate::style::links::LinkLook;
use crate::{Diagnostic, Error, Result, WritingMode, vdt::Object};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::sync::Arc;
pub(super) struct Resource {
    pub path: String,
    pub asset: Asset,
}
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Picture {
    Block(usize),
    Section(usize, usize),
    Heading(usize, usize),
    Cell(usize, usize, usize),
    /// The art of a comic panel, or its cut-out.
    Panel(usize, usize, bool),
    /// A box whose design sets its words.
    Drawn(usize),
}
pub(super) struct Assets {
    pub css: String,
    pub files: Vec<Resource>,
    pub images: BTreeMap<Picture, usize>,
    /// Pictures set in lines of text, by file or by source.
    pub symbols: BTreeMap<String, usize>,
    /// The panel of a comic that shows each picture first.
    pub first_panel: BTreeMap<usize, Picture>,
    pub has_pictures: bool,
    pub has_alt: bool,
    /// The book shows films of any service.
    pub has_films: bool,
    pub has_fields: bool,
    /// The links of the text have a look of their own.
    pub has_links: bool,
    pub labels: super::objects::Names,
    pub figures: super::figures::Figures,
    pub directives: super::directives::Directives,
    pub outline: super::outline::Outline,
    pub verse: super::verse::Numbers,
    /// The names of the parts without a page, once a row asks for one.
    pub parts: std::sync::OnceLock<BTreeSet<String>>,
}
pub(super) fn family(s: &str) -> String {
    // A quoted CSS string must not be able to close an HTML style tag.
    let mut out = String::new();
    for c in s.chars() {
        if c.is_ascii_control() || matches!(c, '"' | '\'' | '\\' | '<' | '>' | '&') {
            write!(out, "\\{:x} ", c as u32).unwrap()
        } else {
            out.push(c)
        }
    }
    out
}
fn link_rule(css: &mut String, look: &LinkLook) -> Result<()> {
    let color = look.color.map_or("inherit".to_owned(), |c| c.hex());
    write!(css, "a.link{{color:{color};text-decoration:")?;
    if let Some(line) = look.line {
        write!(css, "underline {}", line.css())?;
        if let Some(c) = look.line_color() {
            writeln!(css, " {}", c.hex())?;
        }
        write!(css, ";text-decoration-thickness:{}em;text-underline-offset:{}em}}", LinkLook::STROKE, LinkLook::UNDER)?;
    } else {
        css.push_str("none}\n");
    }
    Ok(())
}
pub(in crate::publication) fn suffix(mime: &str) -> Result<&'static str> {
    match mime {
        "image/png" => Ok("png"),
        "image/jpeg" => Ok("jpg"),
        "image/webp" => Ok("webp"),
        "image/gif" => Ok("gif"),
        "image/svg+xml" => Ok("svg"),
        _ => Err(Error::Unsupported(format!("image type {mime}"))),
    }
}
impl Assets {
    /// Write the pictures again as the settings ask.
    pub fn lighten(&mut self, lighter: &super::lighten::Lighter) -> Result<()> {
        let workers = crate::parallel::workers();
        let made = crate::parallel::map(&self.files, workers, || (), |(), file| lighter.picture(&file.asset));
        for (file, made) in self.files.iter_mut().zip(made) {
            let Some(asset) = made else { continue };
            if asset.mime != file.asset.mime {
                let stem = file.path.rsplit_once('.').map_or(&*file.path, |(stem, _)| stem);
                file.path = format!("{stem}.{}", suffix(asset.mime)?);
            }
            file.asset = asset;
        }
        Ok(())
    }
    pub fn new(
        book: &Book<'_>,
        medium: crate::Medium,
        fixed: bool,
        options: &ExportOptions,
        diagnostics: &mut Vec<Diagnostic>,
        cancel: &crate::CancellationToken,
    ) -> Result<Self> {
        Self::selected(book, medium, fixed, options, diagnostics, cancel, None)
    }
    pub fn selected(
        book: &Book<'_>,
        medium: crate::Medium,
        fixed: bool,
        options: &ExportOptions,
        diagnostics: &mut Vec<Diagnostic>,
        cancel: &crate::CancellationToken,
        included: Option<&BTreeSet<usize>>,
    ) -> Result<Self> {
        let epub = medium != crate::Medium::Html;
        let mut selected = if !fixed && medium == crate::Medium::Scorm {
            super::super::missing::Pictures::new(book.view)
        } else {
            None
        };
        let link = LinkLook::read(&book.view.styles().settings, medium).filter(|_| !fixed);
        let mut files = vec![];
        let mut images = BTreeMap::new();
        let mut shared = BTreeMap::new();
        let mut symbols = BTreeMap::new();
        let mut heading_files = BTreeSet::new();
        let mut unnamed = vec![];
        let mut has_pictures = false;
        let mut has_alt = true;
        let mut has_films = false;
        let mut has_fields = false;
        let mut has_objects = false;
        let mut labels = super::objects::Names::default();
        let mut directives = super::directives::Directives::default();
        let mut outline = super::outline::Outline::default();
        let mut boxes = super::boxes::Boxes::default();
        let mut figures = super::figures::Figures::default();
        let mut passages = super::text::Passages::default();
        let mut apparatus = super::apparatus::Apparatus::default();
        let mut marks = super::marks::Marks::default();
        let mut previous = None;
        for (i, item) in book.items.iter().enumerate() {
            cancel.check()?;
            if included.is_some_and(|set| !set.contains(&i)) {
                continue;
            }
            if !fixed {
                directives.record(book, i, previous);
                outline.record(book, i);
                boxes.record(book, i);
                passages.record(book, i);
                figures.record(book, i);
                apparatus.record(book, i);
                previous = Some(i);
            }
            has_fields |= !fixed && !has_fields && super::fields::any(book, i);
            let obj = item.read.first.object.as_deref();
            if !fixed {
                let cells = match obj {
                    Some(Object::Table(t)) => &t.entire().cells[..],
                    _ => &[],
                };
                let texts =
                    [item.read.text, item.read.first.caption.as_deref(), item.read.first.resource_note.as_deref()];
                let texts = texts.into_iter().flatten().chain(cells.iter().filter_map(|c| c.rich_text.as_deref()));
                let texts: Vec<_> = texts.collect();
                for text in &texts {
                    marks.record(book, i, text)?;
                }
                let palette = &book.view.styles().body.palette;
                let icon = item.read.first.callout.as_ref().and_then(|frame| super::boxes::picture(frame));
                for img in texts.into_iter().flat_map(|t| super::symbols::pictures(t, palette)).chain(icon.cloned()) {
                    let key = super::symbols::key(&img);
                    if symbols.contains_key(&*key) {
                        continue;
                    }
                    let asset = Asset::read(book.view.document(), &img, book.view.styles().figure_ink())?;
                    let asset = asset.lettered(book.view);
                    if asset.bytes.len() > options.max_bytes {
                        return Err(Error::Limit("publication bytes"));
                    }
                    if epub {
                        asset.check_local()?;
                    }
                    symbols.insert(key.into_owned(), files.len());
                    let path = format!("images/figure-{}.{}", files.len() + 1, suffix(asset.mime)?);
                    files.push(Resource { path, asset });
                }
            }
            if !fixed && !has_objects {
                has_objects =
                    [item.read.text, item.read.first.caption.as_deref(), item.read.first.resource_note.as_deref()]
                        .into_iter()
                        .flatten()
                        .any(super::objects::any);
            }
            let first = item.read.first;
            if !fixed && super::frames::drawing(book.view, first) {
                let at = (item.read.location.page, item.read.location.fragment);
                let (area, name) = (first.transform.bounds(first.bounds), format!("box{i}"));
                let mut own = svg::Definitions::default();
                let drawing = svg::part(book.view, at, area, &name, options.max_bytes, &mut own, cancel)?;
                images.insert(Picture::Drawn(i), files.len());
                let path = format!("images/figure-{}.svg", files.len() + 1);
                files.push(Resource { path, asset: Asset::new("image/svg+xml", drawing.into_bytes().into()) });
            }
            let mut add = |slot: Picture, picture: Option<&crate::vdt::Image>| -> Result<()> {
                cancel.check()?;
                has_pictures = true;
                has_films |= picture.is_some_and(|img| img.video.is_some());
                let (key, asset) = if let Some(img) = picture {
                    if let Some(checks) = &mut selected {
                        checks.check(img, item.read.location.page, diagnostics);
                    }
                    let key = img.file.as_deref().unwrap_or(&img.id);
                    if !img.decorative && book.alternative(img).trim().is_empty() {
                        diagnostics
                            .push(Diagnostic::warning("missing-alt", format!("Image {} has no description", img.id)));
                        has_alt = false;
                    }
                    if fixed {
                        return Ok(());
                    }
                    if img.file.is_some() && super::video::address(book.view.document(), img, medium).is_some() {
                        ("", Asset::read(book.view.document(), img, None)?)
                    } else if img.video.is_some() {
                        // A shared still can carry different links, crops or controls.
                        ("", Asset::artwork(book.view.document(), img, None, options.max_bytes)?)
                    } else if let Some(&j) = shared.get(key) {
                        images.insert(slot, j);
                        return Ok(());
                    } else {
                        let asset = Asset::read(book.view.document(), img, book.view.styles().figure_ink())?;
                        (key, asset.lettered(book.view))
                    }
                } else if let Some(Object::Vector { svg, alt, .. }) = obj {
                    if alt.trim().is_empty() {
                        diagnostics.push(Diagnostic::warning(
                            "missing-alt",
                            format!("Figure {} has no description", item.key),
                        ));
                        has_alt = false;
                    }
                    if fixed {
                        return Ok(());
                    }
                    (item.key.as_str(), Asset::svg(svg).lettered(book.view))
                } else {
                    return Err(Error::InvalidPosition);
                };
                if asset.bytes.len() > options.max_bytes {
                    return Err(Error::Limit("publication bytes"));
                }
                if epub {
                    asset.check_local()?;
                }
                let j = files.len();
                // Generated vector labels and document file keys are separate namespaces.
                if picture.is_some_and(|img| img.video.is_none()) {
                    shared.insert(key.to_owned(), j);
                }
                images.insert(slot, j);
                let path = format!("images/figure-{}.{}", j + 1, suffix(asset.mime)?);
                files.push(Resource { path, asset });
                Ok(())
            };
            if let Some(band) = book.heading(i) {
                for (index, el) in band.elements.iter().enumerate() {
                    let crate::vdt::HeadingContent::Image(img) = &el.content else { continue };
                    // A picture of a design that nobody describes is there
                    // for the eye only, but its author hears of it.
                    if book.alternative(img).trim().is_empty() {
                        if !img.decorative {
                            unnamed.push(format!("Image {} has no description", img.id));
                        }
                        continue;
                    }
                    // One full plate in reflow, even across a gutter.
                    let file = img.file.as_deref().unwrap_or(&img.id);
                    if fixed || heading_files.insert(file) {
                        add(Picture::Heading(i, index), Some(img))?;
                    }
                }
            }
            if let Some(page) = book.section_page(i) {
                for (element, _) in page.section_content() {
                    let index = element.decorations.start;
                    if let crate::vdt::Decoration::Image(img) = &page.decorations[index]
                        && !book.alternative(img).trim().is_empty()
                    {
                        add(Picture::Section(i, index), Some(img))?;
                    }
                }
            }
            let Some(obj) = obj else { continue };
            match obj {
                Object::Comic(board) => {
                    let (sheet, drawings) = board.whole()?;
                    for (panel, drawing) in sheet.panels.iter().zip(&drawings) {
                        for (image, over) in [(&drawing.art, false), (&drawing.overlay, true)] {
                            if let Some(image) = image {
                                add(Picture::Panel(i, panel.index, over), Some(image))?;
                            }
                        }
                    }
                }
                Object::Image(img) => add(Picture::Block(i), Some(img))?,
                Object::Vector { .. } => add(Picture::Block(i), None)?,
                Object::Table(t) => {
                    for cell in t.entire().cells.iter() {
                        if !fixed && !has_objects {
                            has_objects = cell.rich_text.as_deref().is_some_and(super::objects::any)
                        }
                        if let Some(img) = cell.image.as_deref() {
                            add(Picture::Cell(i, cell.row, cell.column), Some(img))?;
                        }
                    }
                }
            }
        }
        let mut first_panel = BTreeMap::new();
        for (&slot, &file) in images.iter().filter(|(slot, _)| matches!(slot, Picture::Panel(..))) {
            first_panel.entry(file).or_insert(slot);
        }
        diagnostics.extend(unnamed.into_iter().map(|text| Diagnostic::warning("missing-alt", text)));
        let styles = book.view.styles();
        let mut css = String::new();
        let verse = if fixed { Default::default() } else { super::verse::Numbers::new(book) };
        if fixed {
            css.push_str(include_str!("fixed.css"));
            if !epub {
                css.push_str(include_str!("web.css"));
            }
        } else {
            if options.embed_fonts {
                let mut used = BTreeSet::new();
                let mut variable = BTreeSet::new();
                for page in book.view.pages() {
                    for f in page.fragments.iter() {
                        for l in f.positioned_lines() {
                            for run in l.line.runs.iter() {
                                used.insert(run.font);
                                if let Some(label) = run.chip.as_ref().and_then(|chip| chip.label.as_ref()) {
                                    used.extend(label.line.runs.iter().map(|r| r.font));
                                }
                            }
                        }
                    }
                }
                for id in used {
                    cancel.check()?;
                    let face = book.view.fonts().get(id).ok_or_else(|| Error::InvalidFont("reading output".into()))?;
                    let desc = face.descriptor();
                    // One file serves every weight, size and family of its axes.
                    let name = crate::font::instances::base_family(&desc.family);
                    let ((least, most), key) = (face.weights(), (name.to_owned(), desc.italic, face.bytes().as_ptr()));
                    if least != most && !variable.insert(key) {
                        continue;
                    }
                    let id = book.view.fonts().registered(id);
                    if !desc.redistributable || !face.embedding().outlines || face.bytes().starts_with(b"ttcf") {
                        diagnostics.push(
                            Diagnostic::warning(
                                "font-withheld",
                                format!("{} {} omitted from publication", desc.family, desc.weight),
                            )
                            .with("family", desc.family.as_ref())
                            .with("weight", desc.weight),
                        );
                        continue;
                    }
                    let ext = if face.bytes().starts_with(b"OTTO") { "otf" } else { "ttf" };
                    let mime = if ext == "otf" { "font/otf" } else { "font/ttf" };
                    let asset = Asset::new(mime, Arc::clone(face.bytes()));
                    let path = format!("fonts/f{}.{}", id.index(), ext);
                    write!(
                        css,
                        "@font-face{{font-family:\"{}\";font-weight:{}{};font-style:{};src:url(\"",
                        family(name),
                        least,
                        if least == most { String::new() } else { format!(" {most}") },
                        if desc.italic { "italic" } else { "normal" }
                    )?;
                    if epub {
                        write!(css, "../{path}")?;
                        files.push(Resource { path, asset })
                    } else {
                        if asset.bytes.len() > options.max_bytes {
                            return Err(Error::Limit("publication bytes"));
                        }
                        asset.append_url(&mut css)
                    }
                    css.push_str("\")}\n");
                    book.validate_size(css.len(), options)?;
                }
            }
            passages.base(&mut css, book)?;
            css.push_str(include_str!("flow.css"));
            if let Some(link) = &link {
                link_rule(&mut css, link)?;
            }
            directives.css(&mut css, &styles.body)?;
            if has_objects {
                labels.write(&mut css, &styles.body)?;
                book.validate_size(css.len(), options)?;
            }
            if has_fields {
                css.push_str(include_str!("fields.css"));
            }
            if book.items.iter().any(|item| item.read.initial().is_some()) {
                css.push_str(include_str!("opening.css"));
                // A span can hold several letters, a quote and an anchor.
                // Some readers parse initial-letter but apply it only to
                // ::first-letter. Use one float for the exact shaped range.
                let raised = book
                    .items
                    .iter()
                    .filter_map(|item| item.read.initial())
                    .filter(|cap| cap.lines > cap.sink)
                    .map(|cap| (cap.lines, cap.sink))
                    .collect::<BTreeSet<_>>();
                for (lines, sink) in raised {
                    // The fallback occupies .85 em plus a .05 em top inset.
                    let lift = (lines - sink) as f64 * 0.9;
                    writeln!(
                        css,
                        ".pt-rise-{lines}-{sink}{{padding-top:{}em}}.pt-rise-{lines}-{sink} .pt-dropcap{{margin-top:{}em}}",
                        N(lift * 1.25),
                        N(0.05 - lift / lines as f64)
                    )?;
                }
            }
            if book.items.iter().any(|item| super::comic::drawn(item.read.first.object.as_deref())) {
                css.push_str(include_str!("comic.css"));
            }
            if book.items.iter().any(|item| super::labels::drawn(item.read.first.object.as_deref())) {
                css.push_str(include_str!("labels.css"));
            }
            outline.css(&mut css, book, options, cancel)?;
            boxes.css(&mut css, book, options, cancel)?;
            figures.css(&mut css, book)?;
            apparatus.css(&mut css, book)?;
            passages.named(&mut css, book)?;
            marks.css(&mut css, book, medium)?;
            verse.css(&mut css, book)?;
            book.validate_size(css.len(), options)?;
            let writing = match styles.page.writing {
                WritingMode::Horizontal => "horizontal-tb",
                WritingMode::VerticalRl => "vertical-rl",
                WritingMode::VerticalLr => "vertical-lr",
            };
            writeln!(css, "html{{writing-mode:{writing}}}")?;
            css = super::css::axes(&css, book.view.fonts());
        }
        super::diagrams::css(&mut css, book, medium, fixed)?;
        Ok(Self {
            css,
            files,
            images,
            first_panel,
            symbols,
            has_pictures,
            has_alt,
            has_films,
            verse,
            parts: Default::default(),
            has_fields,
            has_links: link.is_some(),
            labels,
            figures,
            directives,
            outline,
        })
    }
}
