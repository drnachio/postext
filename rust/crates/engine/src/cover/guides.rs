//! The guides that a printer draws on the template of a cover, and the
//! parts of a composed cover.
use super::{Cover, Panel};
use crate::{Point, Rect, Snapshot};
use std::collections::BTreeSet;

/// What a line of a proof shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Guide {
    /// Edge of the sheet, where its bleed or turn-in ends.
    Bleed,
    /// Edge of the finished piece.
    Trim,
    /// Folds and edges of the panels.
    Folds,
    /// Safe areas.
    Safe,
    /// Box that a printer keeps for its barcode.
    Barcode,
}

impl Guide {
    /// Its colour, as in the proofs of 1.x.
    pub fn color(self) -> [u8; 3] {
        match self {
            Self::Bleed => [0x30, 0xa4, 0x6c],
            Self::Trim => [0xe5, 0x48, 0x4d],
            Self::Folds => [0xd6, 0x3a, 0x8a],
            Self::Safe => [0x2b, 0x9f, 0xd6],
            Self::Barcode => [0xf5, 0xa5, 0x24],
        }
    }
}

/// A guide in millimetres from the corner of the sheet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GuideShape {
    /// A line.
    Line(Point, Point),
    /// A box.
    Box(Rect),
}

impl Cover {
    /// The guides of the sheet, from its edge inward.
    pub fn guides(&self) -> Vec<(Guide, GuideShape)> {
        let sheet = &self.sheet;
        let t = sheet.trim;
        let mut out = Vec::new();
        if sheet.bleed > 0. {
            out.push((Guide::Bleed, GuideShape::Box(sheet.whole())));
        }
        out.push((Guide::Trim, GuideShape::Box(t)));
        let edges = sheet.zones.iter().flat_map(|zone| [zone.rect.x, zone.rect.right()]);
        let mut seen = BTreeSet::new();
        for x in sheet.lines.iter().map(|line| line.0).chain(edges) {
            let x = super::read::n3(x);
            if x > t.x + 0.01 && x < t.right() - 0.01 && seen.insert(x.to_bits()) {
                out.push((Guide::Folds, GuideShape::Line(Point::new(x, t.y), Point::new(x, t.bottom()))));
            }
        }
        out.extend(sheet.zones.iter().map(|zone| (Guide::Safe, GuideShape::Box(zone.safe))));
        out.extend(self.barcode_box.map(|area| (Guide::Barcode, GuideShape::Box(area))));
        out
    }

    /// A part of the sheet in the units of its composed page. Give it as
    /// the region of an export to publish that part alone.
    pub fn region(&self, view: &Snapshot, area: Rect) -> Option<Rect> {
        let trim = view.page(0)?.trim;
        let k = view.styles().page.dpi / 25.4;
        let (x, y) = (area.x - self.sheet.trim.x, area.y - self.sheet.trim.y);
        Some(Rect::new(trim.x + x * k, trim.y + y * k, area.width * k, area.height * k))
    }

    /// [Self::region] for a picture at `dpi`. It starts at a whole pixel of
    /// the sheet, so a panel has the pixels of its size wherever it stands.
    pub fn picture(&self, view: &Snapshot, area: Rect, dpi: f64) -> Option<Rect> {
        let region = self.region(view, area)?;
        let scale = dpi / view.styles().page.dpi;
        if !scale.is_finite() || scale <= 0. {
            return Some(region);
        }
        let whole = |v: f64| (v * scale).round() / scale;
        Some(Rect::new(whole(region.x), whole(region.y), region.width, region.height))
    }

    /// [Self::region] of a panel, if the sheet has it.
    pub fn panel(&self, view: &Snapshot, panel: Panel) -> Option<Rect> {
        self.region(view, self.sheet.zone(panel)?.rect)
    }

    /// The whole sheet, without the room of its marks, with the guides over
    /// it: a proof to check against the template of a printer. The edge of
    /// the bleed is drawn when `edge` asks for it. `options` say the
    /// resolution and whether the colours are those of the print.
    #[cfg(feature = "raster")]
    pub fn proof(
        &self,
        view: &Snapshot,
        options: &crate::publication::ExportOptions,
        edge: bool,
        cancel: &crate::CancellationToken,
    ) -> crate::Result<crate::publication::Bitmap> {
        use crate::publication::{ExportOptions, Rasterizer};
        let region = self.region(view, self.sheet.whole());
        let options = ExportOptions { region, ..options.clone() };
        let mut out = Rasterizer::new(view).render(&options, cancel)?;
        let mut guides = self.guides();
        guides.retain(|(guide, _)| edge || *guide != Guide::Bleed);
        out.guides(&guides, options.dpi / 25.4)?;
        Ok(out)
    }
}
