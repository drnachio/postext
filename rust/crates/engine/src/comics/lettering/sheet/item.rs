//! Convert one parsed item to a solver input, preserving fence-local spans.
use super::super::{
    BodyKind, Catalogue, LetterText, Style,
    panel::{ItemOptions, Join, JoinMode, LetterItem, Voice},
    placement::{PanelSide, Position},
};
use crate::{
    Color, Point, Result,
    comics::{Edge, PanelBox, Placement, Role, Utterance},
};

fn page_point(panel: &PanelBox, p: Point) -> Point {
    if let Some(art) = &panel.art {
        return art.placement.point(p);
    }
    let r = panel.bounds;
    Point::new(r.x + p.x * r.width, r.y + p.y * r.height)
}

fn voice(line: &Utterance, panel: &PanelBox) -> Voice {
    let side = line.tail();
    if side == Some("none") {
        return Voice::Silent;
    }
    if let Some(p) = line.target() {
        return Voice::At(page_point(panel, p));
    }
    let mirror = panel.art.as_ref().is_some_and(|p| p.placement.mirrored);
    Voice::Side(match side {
        Some("start") => PanelSide::Start,
        Some("end") => PanelSide::End,
        Some("top") => PanelSide::Edge(Edge::Top),
        Some("bottom") => PanelSide::Edge(Edge::Bottom),
        Some("left") => PanelSide::Edge(if mirror { Edge::Right } else { Edge::Left }),
        Some("right") => PanelSide::Edge(if mirror { Edge::Left } else { Edge::Right }),
        _ => return Voice::Speaker,
    })
}

fn halo(style: &mut Style) {
    if style.outline.shape != BodyKind::None || style.halo_color.is_some() || style.outline.halo != 0. {
        return;
    }
    let code = style.color.as_ref();
    // Five-digit shorthands in old project palettes used the first
    // three nibbles for the halo even when an alpha byte followed.
    let color = if code.len() == 6 && code.starts_with('#') {
        code.get(..4).and_then(Color::from_hex)
    } else if code == "transparent" {
        None
    } else {
        Color::from_hex(code)
    };
    let dark = color.is_some_and(|c| {
        0.2126 * (c.r as f64 / 255.) + 0.7152 * (c.g as f64 / 255.) + 0.0722 * (c.b as f64 / 255.) < 0.5
    });
    style.outline.halo = (0.12 * style.size).max(1.);
    style.halo_color = Some(if dark { "#ffffff" } else { "#000000" }.into());
}

impl Catalogue {
    /// Resolve a parsed line against a panel in page coordinates. This
    /// step applies the cast, sound effect, halo, caption edge, anchor
    /// and writing overrides without measuring the text. The item and
    /// its source map still use UTF-16 offsets from the opening fence.
    pub fn item(&self, panel: &PanelBox, order: usize, line: &Utterance) -> Result<LetterItem> {
        let mut style = self.select(line.into());
        let (pin, position) = match line.placement() {
            Some(Placement::At(p)) => (Some(page_point(panel, p)), None),
            Some(Placement::Keyword(v)) => (None, Position::keyword(v)),
            None => (None, None),
        };
        if line.role == Role::Sound {
            style.max_column_chars = style.max_column_chars.min(5)
        }
        halo(&mut style);
        let border = super::border(panel);
        if style.butt
            && style.outline.shape != BodyKind::None
            && (position.is_some() || style.position.is_some())
            && border > 0.
            && style.stroke_width > 0.
        {
            style.stroke_width = border;
        }
        let options = ItemOptions {
            speaker: line.speaker().map(Into::into),
            join: match line.properties.flag("join") {
                Some(true) => Join::Always,
                Some(false) => Join::Mode(JoinMode::Separate),
                None => Join::Auto,
            },
            voice: voice(line, panel),
            pin,
            position,
            break_border: line.properties.flag("break") == Some(true),
            rotate: line.rotation(),
            skew: line.skew(),
            scale: line.size(),
            writing: line.writing(),
        };
        Ok(LetterItem {
            id: format!("{}:{order}", panel.index).into(),
            order,
            role: line.role,
            text: LetterText::read(line)?,
            mapped: true,
            source: line.source(),
            style,
            options,
        })
    }
}
