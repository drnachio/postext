//! The flat sheets of a bound book, in millimetres. Each one is a row of
//! panels with the folds between them, the area kept clear in each and the
//! bleed or turn-in round it. A design hangs from the panels, so another
//! binding moves it with them.
use super::binding::Measures;
use crate::Rect;

/// A part of a sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Panel {
    /// Flap of the back cover.
    FlapBack,
    /// Back cover.
    Back,
    /// Joint between the back board and the spine.
    JointBack,
    /// Spine.
    Spine,
    /// Joint between the spine and the front board.
    JointFront,
    /// Front cover.
    Front,
    /// Flap of the front cover.
    FlapFront,
    /// Half of an endpaper glued to the board.
    Pastedown,
    /// Free half of an endpaper.
    Flyleaf,
    /// Strip on both sides of the fold of an endpaper.
    Hinge,
}

impl Panel {
    /// Those that text can fill, in the order of the frames.
    pub(super) const FILLED: [Self; 7] =
        [Self::FlapBack, Self::Back, Self::Spine, Self::Front, Self::FlapFront, Self::Pastedown, Self::Flyleaf];

    /// Its name in a design and in the text of a cover.
    pub fn name(self) -> &'static str {
        match self {
            Self::FlapBack => "flapBack",
            Self::Back => "back",
            Self::JointBack => "jointBack",
            Self::Spine => "spine",
            Self::JointFront => "jointFront",
            Self::Front => "front",
            Self::FlapFront => "flapFront",
            Self::Pastedown => "pastedown",
            Self::Flyleaf => "flyleaf",
            Self::Hinge => "hinge",
        }
    }
}

/// A panel on its sheet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zone {
    /// Which one.
    pub panel: Panel,
    /// Its place.
    pub rect: Rect,
    /// Where text and what cannot be cut or folded can go.
    pub safe: Rect,
}

/// What a line across a sheet is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Crease {
    /// Fold of a spine, a flap or a turn-in.
    Fold,
    /// Score at the hinge of a softcover.
    Score,
    /// Joint of a case.
    Joint,
    /// Edge of the glue of an endpaper.
    Glue,
}

/// How a sheet is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SheetForm {
    /// Cover of a softcover.
    Softcover,
    /// Covering of the boards.
    Case,
    /// Dust jacket.
    Jacket,
    /// Endpaper.
    Endpaper,
}

/// A flat sheet, in millimetres from its top left corner.
#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    /// How it is made.
    pub form: SheetForm,
    /// Width with its bleed or turn-in.
    pub width: f64,
    /// Height with its bleed or turn-in.
    pub height: f64,
    /// The finished piece.
    pub trim: Rect,
    /// Bleed past the trim, or the turn-in of a case.
    pub bleed: f64,
    /// Panels from left to right.
    pub zones: Vec<Zone>,
    /// Horizontal places of the vertical lines.
    pub lines: Vec<(f64, Crease)>,
    /// Width of the spine, or zero on an endpaper.
    pub spine: f64,
}

impl Sheet {
    /// A panel of the sheet.
    pub fn zone(&self, panel: Panel) -> Option<&Zone> {
        self.zones.iter().find(|zone| zone.panel == panel)
    }

    pub(super) fn named(&self, name: &str) -> Option<&Zone> {
        self.zones.iter().find(|zone| zone.panel.name() == name)
    }

    /// The panel with a name, or the board beside a flap or joint that the
    /// sheet does not have.
    pub(super) fn standing(&self, name: &str) -> Option<&Zone> {
        self.named(name).or_else(|| {
            self.named(match name {
                "flapFront" | "jointFront" => "front",
                "flapBack" | "jointBack" => "back",
                _ => return None,
            })
        })
    }

    pub(super) fn whole(&self) -> Rect {
        Rect::new(0., 0., self.width, self.height)
    }
}

#[derive(Clone, Copy, Default)]
struct Part {
    width: f64,
    /// Kept clear at the left and right, past the safe margin.
    clear: [f64; 2],
    /// Safe margin at the sides, when it is not that of the sheet.
    side: Option<f64>,
}

fn row(parts: &[(Panel, Part)], from: f64, height: f64, safe: f64, clear: f64) -> Vec<Zone> {
    let mut x = from;
    let zone = |&(panel, part): &(Panel, Part)| {
        let rect = Rect::new(x, from, part.width, height);
        x += part.width;
        let side = part.side.unwrap_or(safe);
        let (left, right, end) = (side + part.clear[0], side + part.clear[1], safe + clear);
        let inner = Rect::new(
            rect.x + left,
            rect.y + end,
            (rect.width - left - right).max(0.),
            (rect.height - end - end).max(0.),
        );
        Zone { panel, rect, safe: inner }
    };
    parts.iter().map(zone).collect()
}

/// A spine is too narrow for the margin of the sheet.
fn spine_margin(spine: f64) -> f64 {
    if spine > 9. { 2. } else { 1. }
}

fn spine(width: f64, m: &Measures) -> (Panel, Part) {
    let side = Some(m.maybe("spineSafe").unwrap_or_else(|| spine_margin(width)));
    (Panel::Spine, Part { width, side, ..Part::default() })
}

fn assemble(form: SheetForm, parts: &[(Panel, Part)], bleed: f64, height: f64, spine: f64, clear: (f64, f64)) -> Sheet {
    let width = parts.iter().map(|(_, part)| part.width).sum::<f64>();
    Sheet {
        form,
        width: width + 2. * bleed,
        height: height + 2. * bleed,
        trim: Rect::new(bleed, bleed, width, height),
        bleed,
        zones: row(parts, bleed, height, clear.0, clear.1),
        lines: Vec::new(),
        spine,
    }
}

impl Sheet {
    fn after(&self, panel: Panel) -> f64 {
        self.zone(panel).map_or(0., |zone| zone.rect.x + zone.rect.width)
    }

    pub(super) fn softcover((width, height): (f64, f64), back: f64, m: &Measures, flaps: bool) -> Self {
        let score = m.get("hingeScore");
        let hinge = score.max(m.maybe("hingeClear").unwrap_or(0.));
        let panel = if flaps { width - m.get("flapFoldInset") } else { width };
        let flap = Part { width: m.get("flapWidth"), ..Part::default() };
        let mut parts = vec![
            (Panel::Back, Part { width: panel, clear: [0., hinge], side: None }),
            spine(back, m),
            (Panel::Front, Part { width: panel, clear: [hinge, 0.], side: None }),
        ];
        if flaps {
            parts.insert(0, (Panel::FlapBack, flap));
            parts.push((Panel::FlapFront, flap));
        }
        let clear = (m.get("safeMargin"), 0.);
        let mut sheet = assemble(SheetForm::Softcover, &parts, m.get("bleed"), height, back, clear);
        let (left, right) = (sheet.after(Panel::Back), sheet.after(Panel::Spine));
        if flaps {
            sheet.lines.push((sheet.after(Panel::FlapBack), Crease::Fold));
        }
        if score > 0. {
            sheet.lines.push((left - score, Crease::Score));
        }
        sheet.lines.extend([(left, Crease::Fold), (right, Crease::Fold)]);
        if score > 0. {
            sheet.lines.push((right + score, Crease::Score));
        }
        if flaps {
            sheet.lines.push((sheet.after(Panel::Front), Crease::Fold));
        }
        sheet
    }

    pub(super) fn case(trim: (f64, f64), back: f64, m: &Measures) -> Self {
        let (width, height) = m.boards(trim);
        // Text keeps clear of the edge that the material wraps round.
        let (board, hinge) = (m.get("board"), m.maybe("hingeClear").unwrap_or(0.));
        let joint = Part { width: m.get("joint"), ..Part::default() };
        let parts = [
            (Panel::Back, Part { width, clear: [board, hinge], side: None }),
            (Panel::JointBack, joint),
            spine(back, m),
            (Panel::JointFront, joint),
            (Panel::Front, Part { width, clear: [hinge, board], side: None }),
        ];
        let turn = m.get("turnIn");
        let mut sheet = assemble(SheetForm::Case, &parts, turn, height, back, (m.get("safeMargin"), board));
        sheet.lines.push((turn, Crease::Fold));
        for panel in [Panel::Back, Panel::JointBack, Panel::Spine, Panel::JointFront] {
            sheet.lines.push((sheet.after(panel), Crease::Joint));
        }
        sheet.lines.push((turn + sheet.trim.width, Crease::Fold));
        sheet
    }

    /// As tall as the boards. Its panels reach over the joint to the
    /// fore-edge, and past it for the board that the flap folds round.
    pub(super) fn jacket(trim: (f64, f64), back: f64, m: &Measures) -> Self {
        let (width, height) = m.boards(trim);
        let flap = Part { width: m.get("jacketFlapWidth"), ..Part::default() };
        let panel = Part { width: width + m.get("joint") + m.get("jacketFoldAllowance"), ..Part::default() };
        let parts = [
            (Panel::FlapBack, flap),
            (Panel::Back, panel),
            spine(back, m),
            (Panel::Front, panel),
            (Panel::FlapFront, flap),
        ];
        let clear = (m.get("safeMargin"), 0.);
        let mut sheet = assemble(SheetForm::Jacket, &parts, m.get("jacketBleed"), height, back, clear);
        for panel in [Panel::FlapBack, Panel::Back, Panel::Spine, Panel::Front] {
            sheet.lines.push((sheet.after(panel), Crease::Fold));
        }
        sheet
    }

    /// Two pages of the block: one glued to the board and a free one.
    pub(super) fn endpaper((width, height): (f64, f64), m: &Measures, front: bool, rtl: bool) -> Self {
        let bleed = m.get("endpaperBleed");
        let glue = m.get("endpaperGlueStrip");
        // Opening a book bound on the left, the glued half is on the left.
        let glued_left = front != rtl;
        let clear = glue.max(m.get("joint"));
        let sides = if glued_left { [Panel::Pastedown, Panel::Flyleaf] } else { [Panel::Flyleaf, Panel::Pastedown] };
        let parts = [
            (sides[0], Part { width, clear: [0., clear], side: None }),
            (sides[1], Part { width, clear: [clear, 0.], side: None }),
        ];
        let mut sheet = assemble(SheetForm::Endpaper, &parts, bleed, height, 0., (m.get("safeMargin"), 0.));
        let fold = bleed + width;
        sheet.zones.push(Zone {
            panel: Panel::Hinge,
            rect: Rect::new(fold - clear, bleed, 2. * clear, height),
            safe: Rect::new(fold, bleed, 0., 0.),
        });
        sheet.lines = vec![(fold, Crease::Fold), (if glued_left { fold + glue } else { fold - glue }, Crease::Glue)];
        sheet
    }

    /// The same sheet for a book bound on the right.
    pub(super) fn mirrored(mut self) -> Self {
        let width = self.width;
        let flip = |rect: &mut Rect| rect.x = width - rect.x - rect.width;
        flip(&mut self.trim);
        for zone in &mut self.zones {
            flip(&mut zone.rect);
            flip(&mut zone.safe);
        }
        self.zones.sort_by(|a, b| a.rect.x.total_cmp(&b.rect.x));
        self.lines.iter_mut().for_each(|line| line.0 = width - line.0);
        self.lines.sort_by(|a, b| a.0.total_cmp(&b.0));
        self
    }
}
