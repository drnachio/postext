//! A comic page as objects that can be edited one by one: the art of each
//! panel, outlines and lettering, in the order in which they are painted.
//! Word and InDesign have all of these, but neither has a comic.
use super::{media::Asset, svg::contours, xml::Number as N};
use crate::{
    Color, Error, PathElement, Point, Rect, Result, Snapshot, Transform, Winding,
    comics::{
        PanelBox, PlacedPicture, Role,
        lettering::{LetterBlock, LetterLine, panel::Balloon, sheet::PlacedBalloon},
    },
    paint::{Blend, Cap, Ink, Join, Pen, Shape},
    vdt::{Comic, FramePanel, Image},
};
use std::fmt::Write;
use std::sync::Arc;

pub(super) enum Part<'a> {
    Shape(Shape),
    /// The box round the Markdown of a text panel, and its axes.
    Frame(&'a FramePanel, Transform),
    Picture(Box<Image>),
    Text(Lettering<'a>),
}

/// The text of a balloon, or a reading over it.
#[derive(Clone, Copy)]
pub(super) struct Lettering<'a> {
    pub placed: PlacedBalloon<'a>,
    pub block: &'a LetterBlock,
}
impl<'a> Lettering<'a> {
    pub fn balloon(&self) -> &'a Balloon {
        self.placed.balloon
    }
    /// The box of the text on the page, before it is turned.
    pub fn bounds(&self) -> Rect {
        self.block.bounds.translate(self.placed.offset)
    }
    /// Distance of a baseline from the edge of [Self::bounds] where the
    /// lines begin: the top, or the right side in vertical text.
    pub fn baseline(&self, line: &LetterLine) -> f64 {
        if self.block.vertical.is_some() { line.baseline } else { line.baseline - self.block.bounds.y }
    }
    /// The turn of the balloon. A lean has no equal in these formats.
    pub fn turn(&self) -> Transform {
        self.placed.effect()
    }
    pub fn color(&self) -> Result<Color> {
        colour(&self.block.color)
    }
    /// The ground behind letters without a balloon, and its width.
    pub fn halo(&self) -> Result<Option<(Color, f64)>> {
        let style = &self.balloon().style;
        if style.outline.halo <= 0. {
            return Ok(None);
        }
        Ok(Some((colour(style.halo_color.as_deref().unwrap_or("#ffffff"))?, style.outline.halo)))
    }
    pub fn lines(&self) -> impl Iterator<Item = &'a LetterLine> {
        self.block.lines.iter().filter(|line| !line.text.trim().is_empty())
    }
}

fn colour(value: &str) -> Result<Color> {
    Color::from_hex(value).ok_or_else(|| Error::Layout(format!("invalid comic ink {value}")))
}

fn outline(path: &Arc<[PathElement]>, color: Color, width: f64, dash: Arc<[f64]>) -> Shape {
    let pen = Pen { color, width, dash, cap: Cap::Butt, join: Join::Round };
    Shape {
        path: path.clone(),
        fill: None,
        winding: Winding::NonZero,
        pen: Some(pen),
        opacity: 1.,
        blend: Blend::Normal,
    }
}

/// A picture in its place. The part that a straight panel shows is a crop
/// of the file, which can be moved later. Any other shape is cut in a
/// drawing around it.
fn picture(
    view: &Snapshot,
    art: &PlacedPicture,
    image: &Image,
    panel: Option<(&PanelBox, &[PathElement])>,
) -> Result<Option<Image>> {
    let whole = art.placement.bounds;
    let area = match panel {
        Some((p, _)) => match whole.intersection(p.bounds) {
            Some(area) => area,
            None => return Ok(None),
        },
        None => whole,
    };
    if area.width <= 0. || area.height <= 0. {
        return Ok(None);
    }
    let straight = panel.is_none_or(|(p, _)| p.radius <= 0. && !p.needs_polygon());
    if straight && !art.placement.mirrored {
        let crop = Rect::new(
            (area.x - whole.x) / whole.width,
            (area.y - whole.y) / whole.height,
            area.width / whole.width,
            area.height / whole.height,
        );
        let crop = (area != whole).then_some(crop);
        return Ok(Some(Image { bounds: area, crop, ..image.clone() }));
    }
    let asset = match Asset::read(view.document(), image, view.styles().figure_ink()) {
        Ok(asset) => asset,
        // The output tells that the file is missing.
        Err(Error::Resource(_)) => return Ok(Some(Image { bounds: area, ..image.clone() })),
        Err(e) => return Err(e),
    };
    let mut svg = String::new();
    write!(
        svg,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}" viewBox="{} {} {} {}">"#,
        N(area.width),
        N(area.height),
        N(area.x),
        N(area.y),
        N(area.width),
        N(area.height)
    )?;
    if let Some((_, clip)) = panel {
        svg.push_str("<clipPath id=\"cut\"><path d=\"");
        contours(&mut svg, clip)?;
        svg.push_str("\"/></clipPath><g clip-path=\"url(#cut)\">");
    } else {
        svg.push_str("<g>");
    }
    let (a, e) = if art.placement.mirrored { (-1., whole.right()) } else { (1., whole.x) };
    write!(
        svg,
        r#"<image transform="matrix({a} 0 0 1 {} {})" width="{}" height="{}" preserveAspectRatio="none" href=""#,
        N(e),
        N(whole.y),
        N(whole.width),
        N(whole.height)
    )?;
    asset.append_url(&mut svg);
    svg.push_str("\"/></g></svg>");
    Ok(Some(Image { alt: image.alt.clone(), decorative: image.decorative, ..Image::drawing(svg.into(), area) }))
}

/// The balloon behind the text, in the layers of the painter.
fn balloon(out: &mut Vec<Part<'_>>, placed: PlacedBalloon<'_>) -> Result<()> {
    let b = placed.balloon;
    let s = &b.style;
    let Some(shape) = &b.shape else { return Ok(()) };
    let path: Arc<[PathElement]> = shape.path.as_slice().into();
    let fill = (!s.fill.is_empty()).then(|| colour(&s.fill)).transpose()?;
    let mut layers = vec![];
    let w = s.stroke_width;
    if w > 0. && !s.stroke.is_empty() {
        let stroke = colour(&s.stroke)?;
        let none = Arc::<[f64]>::default;
        if let Some(gap) = shape.double_gap {
            layers.push(outline(&path, stroke, 2. * (2. * w + gap), none()));
            layers.extend(fill.map(|fill| outline(&path, fill, 2. * (w + gap), none())));
        }
        if let Some(dash) = shape.dash.as_deref().filter(|d| !d.is_empty()) {
            layers.extend(fill.map(|fill| outline(&path, fill, 3. * w, none())));
            let mut dash: Vec<_> = dash.iter().map(|d| d * 2.).collect();
            if dash.len() % 2 == 1 {
                dash.extend_from_within(..);
            }
            layers.push(outline(&path, stroke, 2. * w, dash.into()));
        } else {
            layers.push(outline(&path, stroke, 2. * w, none()));
        }
    }
    layers.extend(fill.map(|fill| Shape::filled(path.to_vec(), Ink::Solid(fill), Winding::NonZero)));
    let place = placed.transform();
    out.extend(layers.iter().map(|shape| Part::Shape(shape.transformed(place))));
    Ok(())
}

pub(super) fn parts<'a>(view: &Snapshot, board: &'a Comic) -> Result<Vec<Part<'a>>> {
    let mut out = vec![];
    let drawings = board.drawings()?;
    let panels = &board.sheet().panels;
    for (panel, drawing) in panels.iter().zip(drawings) {
        let clip = &drawing.paths.clip;
        if let Some(ground) = panel.background.as_deref() {
            out.push(Part::Shape(Shape::filled(clip.to_vec(), Ink::Solid(colour(ground)?), Winding::NonZero)));
        }
        if let (Some(art), Some(image)) = (&panel.art, &drawing.art) {
            out.extend(picture(view, art, image, Some((panel, clip)))?.map(|i| Part::Picture(i.into())));
        }
        if let Some(border) = &drawing.paths.border {
            out.push(Part::Shape(outline(border, colour(&panel.border_color)?, panel.border_width, Arc::default())));
        }
    }
    if let Some(text) = board.panel_text() {
        let by = Transform::translation(board.strip().map_or(Point::ZERO, |s| s.offset));
        let boxed = text.frames.iter().filter_map(|f| Some(Part::Frame(f.panel.as_deref()?, f.transform.then(by))));
        out.extend(boxed);
    }
    for (panel, drawing) in panels.iter().zip(drawings) {
        if let (Some(art), Some(image)) = (&panel.overlay, &drawing.overlay) {
            out.extend(picture(view, art, image, None)?.map(|i| Part::Picture(i.into())));
        }
    }
    for sound in [false, true] {
        for (placed, _) in board.balloons().filter(|(p, _)| (p.balloon.role == Role::Sound) == sound) {
            balloon(&mut out, placed)?;
            let text = &placed.balloon.text;
            let blocks = std::iter::once(&text.block).chain(text.readings.iter().map(|r| &r.block));
            out.extend(
                blocks.map(|block| Lettering { placed, block }).filter(|t| t.lines().next().is_some()).map(Part::Text),
            );
        }
    }
    Ok(out)
}
