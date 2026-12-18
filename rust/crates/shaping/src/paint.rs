//! Glyph outlines (`OutlineBuilder`) and colour glyph painting (`COLR` v0/v1,
//! `SVG `, bitmap, or fallback outline) over `ttf-parser`.
//!
//! All coordinates are in font units with y pointing up, matching HarfBuzz's
//! draw and paint callbacks (`harfbuzzPaint.ts`).

use core::f32::consts::PI;

use rustybuzz::ttf_parser::{
    self, GlyphId, OutlineBuilder, RgbaColor,
    colr::{ClipBox, CompositeMode, GradientExtend, Paint, Painter},
};

/// Packed path command opcodes.
pub const PATH_MOVE: u8 = 0;
pub const PATH_LINE: u8 = 1;
pub const PATH_QUAD: u8 = 2;
pub const PATH_CUBIC: u8 = 3;
pub const PATH_CLOSE: u8 = 4;

/// Packed paint opcodes (matching `harfbuzzPaint.ts`).
pub const OP_PUSH_TRANSFORM: u32 = 0;
pub const OP_POP_TRANSFORM: u32 = 1;
pub const OP_PUSH_CLIP_PATH: u32 = 2;
pub const OP_PUSH_CLIP_RECT: u32 = 3;
pub const OP_POP_CLIP: u32 = 4;
pub const OP_SOLID: u32 = 5;
pub const OP_LINEAR: u32 = 6;
pub const OP_RADIAL: u32 = 7;
pub const OP_SWEEP: u32 = 8;
pub const OP_PUSH_GROUP: u32 = 9;
pub const OP_POP_GROUP: u32 = 10;
pub const OP_IMAGE: u32 = 11;

/// Image format codes for [`OP_IMAGE`].
pub const IMG_PNG: u32 = 0;
pub const IMG_SVG: u32 = 1;

/// Reusable output buffers for a single glyph outline.
#[derive(Default)]
pub struct OutlineOutput {
    pub cmds: Vec<u8>,
    pub coords: Vec<f32>,
}

impl OutlineOutput {
    pub fn clear(&mut self) {
        self.cmds.clear();
        self.coords.clear();
    }
}

impl OutlineBuilder for OutlineOutput {
    fn move_to(&mut self, x: f32, y: f32) {
        self.cmds.push(PATH_MOVE);
        self.coords.push(x);
        self.coords.push(y);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.cmds.push(PATH_LINE);
        self.coords.push(x);
        self.coords.push(y);
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.cmds.push(PATH_QUAD);
        self.coords.push(x1);
        self.coords.push(y1);
        self.coords.push(x);
        self.coords.push(y);
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.cmds.push(PATH_CUBIC);
        self.coords.push(x1);
        self.coords.push(y1);
        self.coords.push(x2);
        self.coords.push(y2);
        self.coords.push(x);
        self.coords.push(y);
    }

    fn close(&mut self) {
        self.cmds.push(PATH_CLOSE);
    }
}

/// Outlines `gid` into `out`, clearing any previous commands.
/// Returns the number of commands emitted.
pub fn outline_glyph(face: &ttf_parser::Face<'_>, gid: GlyphId, out: &mut OutlineOutput) -> usize {
    out.clear();
    let _ = face.outline_glyph(gid, out);
    out.cmds.len()
}

/// Reusable packed output buffers for a painted colour glyph.
///
/// Encoding of `ops` (flat `u32` stream):
/// - `OP_PUSH_TRANSFORM`, `float_off` (6 floats: xx, yx, xy, yy, dx, dy)
/// - `OP_POP_TRANSFORM`
/// - `OP_PUSH_CLIP_PATH`, `cmd_off`, `cmd_len`, `coord_off`
/// - `OP_PUSH_CLIP_RECT`, `float_off` (4 floats: x0, y0, x1, y1)
/// - `OP_POP_CLIP`
/// - `OP_SOLID`, `rgba`, `foreground` (0 or 1)
/// - `OP_LINEAR`, `float_off` (6 floats), `extend` (0/1/2), `stop_off`, `stop_len`
/// - `OP_RADIAL`, `float_off` (6 floats), `extend` (0/1/2), `stop_off`, `stop_len`
/// - `OP_SWEEP`, `float_off` (4 floats: cx, cy, start_rad, end_rad), `extend`, `stop_off`, `stop_len`
/// - `OP_PUSH_GROUP`
/// - `OP_POP_GROUP`, `mode`
/// - `OP_IMAGE`, `format` (0=png, 1=svg), `width`, `height`, `blob_off`, `blob_len`
///
/// Each stop at `stop_off + i` occupies 2 `u32`s in `stops`:
/// `[offset.to_bits(), rgba_u32]` where `rgba_u32` is `0xRRGGBBAA`.
#[derive(Default)]
pub struct PaintOutput {
    pub ops: Vec<u32>,
    pub op_count: usize,
    pub floats: Vec<f32>,
    pub stops: Vec<u32>,
    pub path_cmds: Vec<u8>,
    pub path_coords: Vec<f32>,
    pub blobs: Vec<u8>,
}

impl PaintOutput {
    pub fn clear(&mut self) {
        self.ops.clear();
        self.op_count = 0;
        self.floats.clear();
        self.stops.clear();
        self.path_cmds.clear();
        self.path_coords.clear();
        self.blobs.clear();
    }

    fn push_outline_from(&mut self, face: &ttf_parser::Face<'_>, gid: GlyphId) -> (u32, u32, u32) {
        let cmd_off = self.path_cmds.len() as u32;
        let coord_off = self.path_coords.len() as u32;
        struct SubOutline<'a> {
            cmds: &'a mut Vec<u8>,
            coords: &'a mut Vec<f32>,
        }
        impl OutlineBuilder for SubOutline<'_> {
            fn move_to(&mut self, x: f32, y: f32) {
                self.cmds.push(PATH_MOVE);
                self.coords.push(x);
                self.coords.push(y);
            }
            fn line_to(&mut self, x: f32, y: f32) {
                self.cmds.push(PATH_LINE);
                self.coords.push(x);
                self.coords.push(y);
            }
            fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
                self.cmds.push(PATH_QUAD);
                self.coords.push(x1);
                self.coords.push(y1);
                self.coords.push(x);
                self.coords.push(y);
            }
            fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
                self.cmds.push(PATH_CUBIC);
                self.coords.push(x1);
                self.coords.push(y1);
                self.coords.push(x2);
                self.coords.push(y2);
                self.coords.push(x);
                self.coords.push(y);
            }
            fn close(&mut self) {
                self.cmds.push(PATH_CLOSE);
            }
        }
        let mut sub = SubOutline { cmds: &mut self.path_cmds, coords: &mut self.path_coords };
        let _ = face.outline_glyph(gid, &mut sub);
        let cmd_len = (self.path_cmds.len() as u32) - cmd_off;
        (cmd_off, cmd_len, coord_off)
    }
}

fn rgba_u32(c: RgbaColor) -> u32 {
    ((c.red as u32) << 24) | ((c.green as u32) << 16) | ((c.blue as u32) << 8) | (c.alpha as u32)
}

fn extend_code(e: GradientExtend) -> u32 {
    match e {
        GradientExtend::Pad => 0,
        GradientExtend::Repeat => 1,
        GradientExtend::Reflect => 2,
    }
}

fn composite_mode_code(m: CompositeMode) -> u32 {
    match m {
        CompositeMode::Clear => 0,
        CompositeMode::Source => 1,
        CompositeMode::Destination => 2,
        CompositeMode::SourceOver => 3,
        CompositeMode::DestinationOver => 4,
        CompositeMode::SourceIn => 5,
        CompositeMode::DestinationIn => 6,
        CompositeMode::SourceOut => 7,
        CompositeMode::DestinationOut => 8,
        CompositeMode::SourceAtop => 9,
        CompositeMode::DestinationAtop => 10,
        CompositeMode::Xor => 11,
        CompositeMode::Plus => 12,
        CompositeMode::Screen => 13,
        CompositeMode::Overlay => 14,
        CompositeMode::Darken => 15,
        CompositeMode::Lighten => 16,
        CompositeMode::ColorDodge => 17,
        CompositeMode::ColorBurn => 18,
        CompositeMode::HardLight => 19,
        CompositeMode::SoftLight => 20,
        CompositeMode::Difference => 21,
        CompositeMode::Exclusion => 22,
        CompositeMode::Multiply => 23,
        CompositeMode::Hue => 24,
        CompositeMode::Saturation => 25,
        CompositeMode::Color => 26,
        CompositeMode::Luminosity => 27,
    }
}

struct ColrRecorder<'a, 'b> {
    face: &'a ttf_parser::Face<'a>,
    palette: u16,
    out: &'b mut PaintOutput,
    pending_outline: Option<GlyphId>,
    layer_modes: Vec<u32>,
}

impl<'a> Painter<'a> for ColrRecorder<'a, '_> {
    fn outline_glyph(&mut self, glyph_id: GlyphId) {
        self.pending_outline = Some(glyph_id);
    }

    fn paint(&mut self, paint: Paint<'a>) {
        // COLRv0 emits `outline_glyph(gid)` immediately followed by `paint(Solid)`,
        // without calling `push_clip()` / `pop_clip()`. Wrap it to match HarfBuzz.
        let v0_clip = self.pending_outline.take();
        if let Some(gid) = v0_clip {
            let (cmd_off, cmd_len, coord_off) = self.out.push_outline_from(self.face, gid);
            self.out.ops.extend_from_slice(&[OP_PUSH_CLIP_PATH, cmd_off, cmd_len, coord_off]);
            self.out.op_count += 1;
        }

        let coords = self.face.variation_coordinates();
        match paint {
            Paint::Solid(color) => {
                self.out.ops.extend_from_slice(&[OP_SOLID, rgba_u32(color), 0]);
                self.out.op_count += 1;
            }
            Paint::LinearGradient(g) => {
                let f_off = self.out.floats.len() as u32;
                self.out.floats.extend_from_slice(&[g.x0, g.y0, g.x1, g.y1, g.x2, g.y2]);
                let s_off = (self.out.stops.len() / 2) as u32;
                let mut count = 0u32;
                for stop in g.stops(self.palette, coords) {
                    self.out.stops.push(stop.stop_offset.to_bits());
                    self.out.stops.push(rgba_u32(stop.color));
                    count += 1;
                }
                self.out.ops.extend_from_slice(&[OP_LINEAR, f_off, extend_code(g.extend), s_off, count]);
                self.out.op_count += 1;
            }
            Paint::RadialGradient(g) => {
                let f_off = self.out.floats.len() as u32;
                self.out.floats.extend_from_slice(&[g.x0, g.y0, g.r0, g.x1, g.y1, g.r1]);
                let s_off = (self.out.stops.len() / 2) as u32;
                let mut count = 0u32;
                for stop in g.stops(self.palette, coords) {
                    self.out.stops.push(stop.stop_offset.to_bits());
                    self.out.stops.push(rgba_u32(stop.color));
                    count += 1;
                }
                self.out.ops.extend_from_slice(&[OP_RADIAL, f_off, extend_code(g.extend), s_off, count]);
                self.out.op_count += 1;
            }
            Paint::SweepGradient(g) => {
                let f_off = self.out.floats.len() as u32;
                // ttf-parser yields F2DOT14 half-turns; HarfBuzz yields radians.
                self.out.floats.extend_from_slice(&[g.center_x, g.center_y, g.start_angle * PI, g.end_angle * PI]);
                let s_off = (self.out.stops.len() / 2) as u32;
                let mut count = 0u32;
                for stop in g.stops(self.palette, coords) {
                    self.out.stops.push(stop.stop_offset.to_bits());
                    self.out.stops.push(rgba_u32(stop.color));
                    count += 1;
                }
                self.out.ops.extend_from_slice(&[OP_SWEEP, f_off, extend_code(g.extend), s_off, count]);
                self.out.op_count += 1;
            }
        }

        if v0_clip.is_some() {
            self.out.ops.push(OP_POP_CLIP);
            self.out.op_count += 1;
        }
    }

    fn push_clip(&mut self) {
        if let Some(gid) = self.pending_outline.take() {
            let (cmd_off, cmd_len, coord_off) = self.out.push_outline_from(self.face, gid);
            self.out.ops.extend_from_slice(&[OP_PUSH_CLIP_PATH, cmd_off, cmd_len, coord_off]);
            self.out.op_count += 1;
        }
    }

    fn push_clip_box(&mut self, clipbox: ClipBox) {
        let f_off = self.out.floats.len() as u32;
        self.out.floats.extend_from_slice(&[clipbox.x_min, clipbox.y_min, clipbox.x_max, clipbox.y_max]);
        self.out.ops.extend_from_slice(&[OP_PUSH_CLIP_RECT, f_off]);
        self.out.op_count += 1;
    }

    fn pop_clip(&mut self) {
        self.out.ops.push(OP_POP_CLIP);
        self.out.op_count += 1;
    }

    fn push_layer(&mut self, mode: CompositeMode) {
        self.layer_modes.push(composite_mode_code(mode));
        self.out.ops.push(OP_PUSH_GROUP);
        self.out.op_count += 1;
    }

    fn pop_layer(&mut self) {
        let mode = self.layer_modes.pop().unwrap_or(3);
        self.out.ops.extend_from_slice(&[OP_POP_GROUP, mode]);
        self.out.op_count += 1;
    }

    fn push_transform(&mut self, t: ttf_parser::Transform) {
        let f_off = self.out.floats.len() as u32;
        self.out.floats.extend_from_slice(&[t.a, t.b, t.c, t.d, t.e, t.f]);
        self.out.ops.extend_from_slice(&[OP_PUSH_TRANSFORM, f_off]);
        self.out.op_count += 1;
    }

    fn pop_transform(&mut self) {
        self.out.ops.push(OP_POP_TRANSFORM);
        self.out.op_count += 1;
    }
}

/// Paints `gid` into `out` following HarfBuzz's `hb_font_paint_glyph` order:
/// COLR v1/v0 -> SVG -> PNG raster -> fallback foreground outline.
///
/// `foreground_rgba` is `0xRRGGBBAA`.
/// Returns the number of operations emitted.
pub fn paint_glyph(
    face: &ttf_parser::Face<'_>,
    gid: GlyphId,
    palette: u16,
    foreground_rgba: u32,
    out: &mut PaintOutput,
) -> usize {
    out.clear();
    let fg = RgbaColor::new(
        ((foreground_rgba >> 24) & 0xff) as u8,
        ((foreground_rgba >> 16) & 0xff) as u8,
        ((foreground_rgba >> 8) & 0xff) as u8,
        (foreground_rgba & 0xff) as u8,
    );

    if face.tables().colr.is_some() {
        let mut recorder = ColrRecorder { face, palette, out, pending_outline: None, layer_modes: Vec::new() };
        if face.paint_color_glyph(gid, palette, fg, &mut recorder).is_some() {
            return out.op_count;
        }
        out.clear();
    }

    if let Some(svg) = face.glyph_svg_image(gid) {
        let blob_off = out.blobs.len() as u32;
        out.blobs.extend_from_slice(svg.data);
        out.ops.extend_from_slice(&[OP_IMAGE, IMG_SVG, 0, 0, blob_off, svg.data.len() as u32]);
        out.op_count += 1;
        return out.op_count;
    }

    if let Some(img) = face.glyph_raster_image(gid, u16::MAX)
        && img.format == ttf_parser::RasterImageFormat::PNG
    {
        let blob_off = out.blobs.len() as u32;
        out.blobs.extend_from_slice(img.data);
        out.ops.extend_from_slice(&[
            OP_IMAGE,
            IMG_PNG,
            u32::from(img.width),
            u32::from(img.height),
            blob_off,
            img.data.len() as u32,
        ]);
        out.op_count += 1;
        return out.op_count;
    }

    let (cmd_off, cmd_len, coord_off) = out.push_outline_from(face, gid);
    if cmd_len > 0 {
        out.ops.extend_from_slice(&[OP_PUSH_CLIP_PATH, cmd_off, cmd_len, coord_off]);
        out.ops.extend_from_slice(&[OP_SOLID, foreground_rgba, 1]);
        out.ops.push(OP_POP_CLIP);
        out.op_count += 3;
    }
    out.op_count
}
