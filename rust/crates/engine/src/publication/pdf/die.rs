//! The die line and the relief dies. Each has a plate of its own, read by
//! the maker of the die and never inked. It overprints, so no white shows
//! under it.
use super::{
    file::{File, Num, Ref, name, refs, string},
    path,
    settings::Target,
};
use crate::{
    Page, Path, Result, Snapshot,
    color::{Cmyk, printable_ink_name},
    publication::holes::DieLine,
    vdt::Relief,
};
use std::fmt::Write;

const LINE: usize = 0;
const EMBOSS: usize = 1;
const DEBOSS: usize = 2;

/// Graphics state shared by the three plates.
pub(super) const STATE: &str = "/Die << /Type /ExtGState /OP true /op true /OPM 1 >>";

#[derive(Default)]
pub(super) struct Dies {
    /// Entries for the resources of the pages.
    pub spaces: String,
    pub properties: String,
    /// The layers of the file, and those that are off. The plates have
    /// theirs, and so can a placed page.
    groups: Vec<Ref>,
    hidden: Vec<Ref>,
    used: [bool; 3],
    width: f64,
}

fn plates(page: &Page) -> [bool; 3] {
    let relief = |kind| page.plates.iter().any(|p| p.relief == kind && !p.path.is_empty());
    let line = page.die_cut.as_ref().is_some_and(|c| c.outline.is_some() || !c.holes.is_empty());
    [line, relief(Relief::Emboss), relief(Relief::Deboss)]
}

impl Dies {
    pub fn new(file: &mut File, view: &Snapshot, target: Target) -> Result<Self> {
        let styles = view.styles();
        let line = DieLine::read(styles);
        let mut die = Self::default();
        if !line.printed {
            return Ok(die);
        }
        for page in (0..view.page_count()).filter_map(|n| view.page(n)) {
            for (used, here) in die.used.iter_mut().zip(plates(page)) {
                *used |= here
            }
        }
        if die.used == [false; 3] {
            return Ok(die);
        }
        die.width = line.width.max(0.01);
        let all: [(String, &str, Cmyk); 3] = [
            (printable_ink_name(&line.ink), "Die line", line.cmyk),
            ("Emboss".into(), "Emboss", [1., 0., 0., 0.]),
            ("Deboss".into(), "Deboss", [0., 0., 1., 0.]),
        ];
        for (id, (ink, layer, inks)) in all.iter().enumerate().filter(|(id, _)| die.used[*id]) {
            // An archive for the screen has no press intent to give a
            // process colour a meaning.
            let (space, none, full) = if target.part > 0 && target.space != super::ColorSpace::Cmyk {
                let [c, m, y, k] = *inks;
                let full = [c, m, y].map(|n| Num((1. - n) * (1. - k)));
                ("DeviceRGB", "1 1 1", format!("{} {} {}", full[0], full[1], full[2]))
            } else {
                let [c, m, y, k] = inks.map(Num);
                ("DeviceCMYK", "0 0 0 0", format!("{c} {m} {y} {k}"))
            };
            write!(
                die.spaces,
                " /Die{id} [/Separation {} /{space} << /FunctionType 2 /Domain [0 1] /C0 [{none}] /C1 [{full}] /N 1 >>]",
                name(ink)
            )?;
            // Optional content is newer than PDF 1.4.
            if !target.classic() {
                let group = file.add(&format!("<< /Type /OCG /Name {} >>", string(layer)))?;
                write!(die.properties, " /Layer{id} {group}")?;
                die.groups.push(group);
            }
        }
        if !die.groups.is_empty() {
            die.properties = format!(" /Properties <<{} >>", die.properties);
        }
        Ok(die)
    }
    /// A layer of a placed page, as its author left it.
    #[cfg(feature = "raster")]
    pub fn layer(&mut self, id: Ref, hidden: bool) {
        self.groups.push(id);
        if hidden {
            self.hidden.push(id);
        }
    }
    /// Entry for the catalog.
    pub fn layers(&self) -> String {
        if self.groups.is_empty() {
            return String::new();
        }
        let on = self.groups.iter().copied().filter(|g| !self.hidden.contains(g)).collect::<Vec<_>>();
        let off = if self.hidden.is_empty() { "[]".into() } else { refs(&self.hidden) };
        let (all, on) = (refs(&self.groups), refs(&on));
        format!(" /OCProperties << /OCGs {all} /D << /Name (Postext) /Order {all} /ON {on} /OFF {off} >> >>")
    }

    pub fn any(&self) -> bool {
        self.used != [false; 3]
    }

    /// Over everything else on the page, crop marks included.
    pub fn draw(&self, out: &mut String, page: &Page, scale: f64, tagged: bool) -> Result<()> {
        if !self.any() {
            return Ok(());
        }
        let here = plates(page);
        for id in [LINE, EMBOSS, DEBOSS].into_iter().filter(|&id| here[id]) {
            if tagged {
                out.push_str("/Artifact << /Type /Layout >> BDC\n")
            }
            if !self.properties.is_empty() {
                writeln!(out, "/OC /Layer{id} BDC")?
            }
            writeln!(out, "q /Die gs 1 0 0 -1 0 {} cm", Num(page.bounds.height * scale))?;
            if id == LINE {
                writeln!(out, "/Die{id} CS 1 SCN {} w 1 j 1 J", Num(self.width))?;
                if let Some(cut) = &page.die_cut {
                    for contour in cut.holes.iter().map(|h| &h.path).chain(&cut.outline) {
                        path::path(out, Path::Contours(contour), scale)?
                    }
                }
                out.push_str("S Q\n");
            } else {
                let relief = if id == EMBOSS { Relief::Emboss } else { Relief::Deboss };
                writeln!(out, "/Die{id} cs 1 scn")?;
                for plate in page.plates.iter().filter(|p| p.relief == relief) {
                    path::path(out, Path::Contours(&plate.path), scale)?
                }
                out.push_str("f Q\n");
            }
            if !self.properties.is_empty() {
                out.push_str("EMC\n")
            }
            if tagged {
                out.push_str("EMC\n")
            }
        }
        Ok(())
    }
}
