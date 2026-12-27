//! PDF files placed in the book: the print master of a drawing, and a figure
//! that is a PDF itself. The first page goes in as a form with its own fonts,
//! inks and layers.
//!
//! These files come from anywhere. One that cannot be read, or that the
//! target does not take, leaves its place to the drawing, and a warning says
//! why.
mod content;
mod copy;
mod filters;
mod inspect;
mod object;
mod source;

use super::{ColorSpace, Output, images::Shape};
use crate::{Color, Diagnostic, Error, Result, color::ink_key};
use copy::{Rules, copy};
use inspect::{Facts, Problem};
use source::{Fault, Leaf, Source};
use std::collections::BTreeMap;

/// The masters of the book by the drawing that each stands for, and the
/// files read so far.
#[derive(Default)]
pub(super) struct Placed {
    masters: Option<BTreeMap<String, String>>,
    /// Apart for the masters, which can give way to their drawings.
    done: BTreeMap<(bool, String), Option<(super::file::Ref, Shape)>>,
}

/// What a file holds that the target forbids, and whether it can be mended.
type Problems = Vec<(Problem, bool)>;

impl Problem {
    fn say(self, facts: &Facts) -> String {
        let text = match self {
            Self::Encrypted => "encryption",
            Self::Font => {
                let names = facts.fonts.iter().map(String::as_str).collect::<Vec<_>>().join(", ");
                return format!("font{} not embedded ({names})", if facts.fonts.len() > 1 { "s" } else { "" });
            }
            Self::Rgb => "DeviceRGB colour under a CMYK output intent",
            Self::Cmyk => "DeviceCMYK colour under an RGB output intent",
            Self::Transparency => "transparency (PDF/A-1 has none)",
            Self::Jpx => "a JPEG 2000 picture (PDF/A-1 is PDF 1.4)",
            Self::Profile => "a colour profile newer than PDF/A-1 reads",
            Self::Subset => "part of a font without a list of its characters",
            Self::Lzw => "LZW-compressed streams",
            Self::Layers => "optional content (PDF/A-1 has no layers)",
            Self::Controls => "transfer functions, halftones, OPI or interpolated pictures",
            Self::Postscript => "PostScript",
        };
        text.into()
    }
}

impl Output<'_> {
    /// The file that prints in place of a drawing.
    fn master_of(&mut self, drawing: &str) -> Option<String> {
        // A job on a few plates sets the drawing on them. The inks of a
        // master would ask for plates of their own.
        if self.inks.job().is_some() {
            return None;
        }
        let doc = self.book.view.document();
        let masters = self.images.placed.masters.get_or_insert_with(|| {
            let mut table = BTreeMap::new();
            for r in doc.resources() {
                let data = r.metadata();
                let master = data["svg"]["pdfFileId"].as_str().or(data["pdfFile"].as_str()).filter(|m| !m.is_empty());
                if let (Some(file), Some(master)) = (r.file(), master) {
                    table.entry(file.to_owned()).or_insert_with(|| master.to_owned());
                }
            }
            table
        });
        masters.get(drawing).cloned()
    }
    pub(super) fn master(&mut self, drawing: &str) -> Result<Option<(super::file::Ref, Shape)>> {
        let Some(file) = self.master_of(drawing) else { return Ok(None) };
        self.place(&file, Some(drawing))
    }
    /// The first page of a file, or `None` when something else has to be
    /// shown. `drawing` is what a master stands for.
    pub(super) fn place(&mut self, file: &str, drawing: Option<&str>) -> Result<Option<(super::file::Ref, Shape)>> {
        let key = (drawing.is_some(), file.to_owned());
        let done = &self.images.placed.done;
        if let Some(done) = done.get(&key) {
            return Ok(*done);
        }
        // A good master is a good figure.
        if let Some(Some(master)) = done.get(&(true, file.to_owned())) {
            return Ok(Some(*master));
        }
        self.cancel.check()?;
        let bytes = self.book.view.document().file(file);
        let read = match &bytes {
            Ok(bytes) => Source::open(bytes),
            Err(_) => Err(Fault::Unreadable("the file is not in the project")),
        };
        let done = match read {
            Ok((source, leaf)) => self.fit(file, drawing, &source, &leaf)?,
            Err(Fault::Encrypted) if self.target.part > 0 => {
                self.forbidden(file, &[(Problem::Encrypted, false)], &Facts::default())?;
                let instead = if drawing.is_some() { "its drawing placed instead" } else { "left out" };
                self.archived(file, &[(Problem::Encrypted, false)], &Facts::default(), false, instead);
                None
            }
            Err(fault) => {
                self.unread(file, drawing, fault);
                None
            }
        };
        self.images.placed.done.insert(key, done);
        Ok(done)
    }
    fn unread(&mut self, file: &str, drawing: Option<&str>, fault: Fault) {
        self.log.push(
            match drawing {
                Some(drawing) => Diagnostic::warning(
                    "printMasterUnreadable",
                    format!("printed {drawing} and not its print master {file}: {fault}"),
                ),
                None => Diagnostic::warning("missingImage", format!("left out the picture {file}: {fault}")),
            }
            .with("fileId", file),
        );
    }

    fn fit(
        &mut self,
        file: &str,
        drawing: Option<&str>,
        source: &Source<'_>,
        leaf: &Leaf,
    ) -> Result<Option<(super::file::Ref, Shape)>> {
        let facts = inspect::inspect(source, leaf);
        let problems = self.problems(&facts);
        let acts = self.target.part > 0 && inspect::acts(source, leaf);
        self.forbidden(file, &problems, &facts)?;
        if drawing.is_some() && problems.iter().any(|p| !p.1) {
            self.archived(file, &problems, &facts, acts, "its drawing placed instead");
            return Ok(None);
        }
        if self.target.classic() && facts.concealed {
            self.unread(file, drawing, Fault::Unreadable("it has hidden layers, and PDF 1.4 cannot hide them"));
            return Ok(None);
        }
        let has = |problem| problems.iter().any(|p| p.0 == problem);
        let paper = has(Problem::Transparency).then(|| self.inks.over_paper(Color { r: 0, g: 0, b: 0, a: 0 }));
        let rules = Rules {
            marks: content::Marks { structure: self.target.tagged, layers: self.target.classic() },
            rgb: if has(Problem::Rgb) { Some(self.rgb_space(None)?) } else { None },
            archive: self.target.part > 0,
            unlisted: self.target.part > 1 || self.target.part == 0 && self.target.ua > 0,
            paper,
        };
        let copied = match copy(source, leaf, &facts, rules, &mut self.file, self.cancel)? {
            Ok(copied) => copied,
            Err(fault) => {
                self.unread(file, drawing, fault);
                return Ok(None);
            }
        };
        for (id, hidden) in copied.layers {
            self.dies.layer(id, hidden);
        }
        self.inks.flattens(copied.flattened)?;
        if !problems.is_empty() || acts {
            let how = if problems.iter().any(|p| !p.1) {
                "placed as it is: the file does not conform"
            } else if has(Problem::Transparency) {
                "fixed in place, without transparency"
            } else if problems.is_empty() {
                "its actions and scripts left out"
            } else {
                "fixed in place"
            };
            self.archived(file, &problems, &facts, acts, how);
        }
        self.review(file, &facts);
        Ok(Some((copied.form, Shape::Up(copied.size.0, copied.size.1))))
    }

    fn problems(&self, facts: &Facts) -> Problems {
        let part = self.target.part;
        if part == 0 {
            return vec![];
        }
        let press = self.target.space == ColorSpace::Cmyk;
        let mut out = vec![];
        for (problem, found, mended) in [
            (Problem::Font, !facts.fonts.is_empty(), false),
            (Problem::Rgb, press && facts.device_rgb, true),
            (Problem::Cmyk, !press && facts.device_cmyk, false),
            (Problem::Transparency, part == 1 && facts.transparency, true),
        ] {
            if found {
                out.push((problem, mended));
            }
        }
        let early = |p: &Problem| matches!(p, Problem::Jpx | Problem::Profile | Problem::Subset | Problem::Layers);
        let others = facts.others.iter().filter(|(p, _)| part == 1 || !early(p));
        out.extend(others.map(|(&p, &mended)| (p, mended)));
        out
    }
    fn label(&self) -> String {
        let level = self.target.level.map(|c| c.to_ascii_lowercase().to_string()).unwrap_or_default();
        format!("PDF/A-{}{level}", self.target.part)
    }
    /// Stop if the book asks for a file with nothing changed.
    fn forbidden(&self, file: &str, problems: &[(Problem, bool)], facts: &Facts) -> Result<()> {
        if !self.target.strict || problems.is_empty() {
            return Ok(());
        }
        let what = problems.iter().map(|p| p.0.say(facts)).collect::<Vec<_>>().join(", ");
        Err(Error::Export(format!("{}: the placed PDF {file} holds {what}, which the part forbids", self.label())))
    }
    fn archived(&mut self, file: &str, problems: &[(Problem, bool)], facts: &Facts, acts: bool, how: &str) {
        let mut what = problems.iter().map(|p| p.0.say(facts)).collect::<Vec<_>>();
        if acts {
            what.push("actions or scripts".into());
        }
        let message = format!("{}: the placed PDF {file} holds {}: {how}", self.label(), what.join(", "));
        self.log.push(Diagnostic::warning("pdfaPlacedPdf", message).with("fileId", file));
    }

    /// What a printer would find in the file. None of it is changed.
    fn review(&mut self, file: &str, facts: &Facts) {
        let styles = self.book.view.styles();
        let checks = &styles.settings["print"]["preflight"];
        if checks["enabled"] == false {
            return;
        }
        let list = |v: &[&String]| v.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ");
        let press = self.inks.press.is_some();
        let print = press || styles.page.cut_lines.is_some() || self.target.ua > 0;
        let mut warn =
            |code: &'static str, message| self.log.push(Diagnostic::warning(code, message).with("fileId", file));
        if print && checks["checkFonts"] != false && !facts.fonts.is_empty() {
            let fonts = list(&facts.fonts.iter().collect::<Vec<_>>());
            warn("masterFonts", format!("the placed PDF {file} uses fonts that it does not embed: {fonts}"));
        }
        if !press {
            return;
        }
        if facts.rgb {
            warn("masterRgb", format!("the placed PDF {file} paints in RGB, which is not separated here"));
        }
        let policy = self.inks.policy;
        if policy.standard == "pdfx1a" && facts.transparency {
            warn("masterTransparency", format!("the placed PDF {file} has transparency, which PDF/X-1a forbids"));
        }
        let (mut renamed, mut unknown) = (vec![], vec![]);
        for ink in &facts.inks {
            let key = ink_key(ink);
            match policy.entry(ink) {
                Some(entry) if entry.process || ink_key(&entry.name) != key => renamed.push(ink),
                Some(_) => (),
                None if policy.spots().any(|(_, s)| ink_key(&s.name) == key) => (),
                None => unknown.push(ink),
            }
        }
        if !renamed.is_empty() {
            let inks = list(&renamed);
            warn("masterInks", format!("the placed PDF {file} prints on plates that the ink table renames: {inks}"));
        }
        if !unknown.is_empty() {
            let inks = list(&unknown);
            warn("masterInks", format!("the placed PDF {file} adds plates that the book does not name: {inks}"));
        }
    }
}
