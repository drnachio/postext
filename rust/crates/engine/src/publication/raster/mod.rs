pub(super) mod codec;
mod draw;
mod faces;
mod guides;
pub(super) mod still;
use super::{ExportOptions, holes, media::Asset};
use crate::color::{PrintPolicy, PrintProof};
use crate::{CancellationToken, Error, FontId, GlyphCache, Point, Rect, Result, Snapshot, Transform, vdt::Image};
use codec::Picture;
pub(super) use draw::poster;
use resvg::tiny_skia as sk;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Straight (unpremultiplied) 8-bit RGBA pixels in sRGB, top to bottom.
/// The origin refers to the same device pixel grid as the complete page.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Bitmap {
    /// Horizontal device origin.
    pub x: u32,
    /// Vertical device origin.
    pub y: u32,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Row-major RGBA data, with no row padding.
    pub rgba: Vec<u8>,
}

/// A CPU renderer that retains compiled outlines and decoded resources
/// across viewport changes. No system font or OS graphics API is used.
pub struct Rasterizer<'a> {
    view: &'a Snapshot,
    raw: GlyphCache,
    paths: BTreeMap<(FontId, u16), Option<Arc<sk::Path>>>,
    images: BTreeMap<Arc<str>, Arc<Picture>>,
    budget: usize,
    bytes: usize,
    proof: Option<Arc<PrintProof>>,
}

/// The device pixels of a region, whose edges are rounded once.
struct Region([u32; 4]);
impl Region {
    fn new(r: Rect, scale: f64) -> Self {
        Self([r.x, r.y, r.right(), r.bottom()].map(|v| (v * scale).round() as u32))
    }
    /// This part of a picture that has it all.
    fn cut(&self, from: Bitmap) -> Bitmap {
        let [x, y, right, bottom] = self.0;
        let (right, bottom) = (right.min(from.x + from.width), bottom.min(from.y + from.height));
        let (width, height) = (right.saturating_sub(x), bottom.saturating_sub(y));
        let row = |n: u32| {
            let at = 4 * ((y - from.y + n) as usize * from.width as usize + (x - from.x) as usize);
            &from.rgba[at..at + 4 * width as usize]
        };
        let rgba = (0..height).flat_map(row).copied().collect();
        Bitmap { x, y, width, height, rgba }
    }
}

const TILE: u32 = 512;
const HALO: u32 = 3;

impl<'a> Rasterizer<'a> {
    /// Share a snapshot and allow up to 32 MiB of charged cache entries.
    pub fn new(view: &'a Snapshot) -> Self {
        Self::with_budget(view, 32 * 1024 * 1024)
    }
    /// Choose the total retention budget for paths and decoded artwork.
    /// This is distinct from the per-image pixel limit and the output buffer.
    pub fn with_budget(view: &'a Snapshot, budget: usize) -> Self {
        Self {
            view,
            raw: GlyphCache::new(view.fonts(), 0),
            paths: BTreeMap::new(),
            images: BTreeMap::new(),
            bytes: 0,
            budget,
            proof: None,
        }
    }
    /// Charged cache entries. Vector source size uses a conservative
    /// multiplier. This value is not a measurement of process memory.
    pub fn cache_bytes(&self) -> usize {
        self.bytes
    }
    /// Discard persistent resources without invalidating the snapshot.
    pub fn clear(&mut self) {
        self.paths.clear();
        self.images.clear();
        self.raw.clear();
        self.bytes = 0;
    }
    fn charge(&mut self, size: usize) -> bool {
        if size > self.budget {
            return false;
        }
        if self.bytes > self.budget - size {
            self.clear()
        }
        self.bytes += size;
        true
    }
    fn path(&mut self, font: FontId, glyph: u16) -> Result<Option<Arc<sk::Path>>> {
        let key = (font, glyph);
        if let Some(path) = self.paths.get(&key) {
            return Ok(path.clone());
        }
        let segments = self.raw.outline(font, glyph)?;
        let path = draw::outline(&segments).map(Arc::new);
        if self.charge(96usize.saturating_add(std::mem::size_of_val(&*segments))) {
            self.paths.insert(key, path.clone());
        }
        Ok(path)
    }
    fn picture(&mut self, image: &Image, limit: u64) -> Result<Arc<Picture>> {
        let key = image.paint_key();
        if let Some(pic) = self.images.get(&key) {
            if let Picture::Pixels(p) = pic.as_ref() {
                codec::guard(p.full.width(), p.full.height(), limit)?;
            }
            return Ok(pic.clone());
        }
        let asset = Asset::read(self.view.document(), image, self.view.styles().figure_ink())?;
        let pic = Arc::new(Picture::read(self.view, &asset, limit)?);
        if self.charge(pic.charge().saturating_add(key.len()).saturating_add(128)) {
            self.images.insert(key, pic.clone());
        }
        Ok(pic)
    }
    /// A drawing written by the engine, read once for all its tiles.
    fn drawing(&mut self, svg: &str, limit: u64) -> Result<Arc<Picture>> {
        let key: Arc<str> = format!("svg:{}", uuid::Uuid::new_v5(&uuid::Uuid::NAMESPACE_OID, svg.as_bytes())).into();
        if let Some(pic) = self.images.get(&key) {
            return Ok(pic.clone());
        }
        let pic = Arc::new(Picture::read(self.view, &Asset::svg(svg), limit)?);
        if self.charge(pic.charge().saturating_add(key.len()).saturating_add(128)) {
            self.images.insert(key, pic.clone());
        }
        Ok(pic)
    }
    /// A tile of a page as the die leaves it.
    fn sheet(
        &mut self,
        page: usize,
        (width, height): (u32, u32),
        map: Transform,
        visible: Rect,
        options: &ExportOptions,
        cancel: &CancellationToken,
    ) -> Result<draw::Surface> {
        let mut tile = draw::Surface::new(width, height, map)?;
        let paper = options.paper;
        tile.pixels.fill(sk::Color::from_rgba8(paper.r, paper.g, paper.b, paper.a));
        let view = self.view;
        view.paint(page, Some(visible), |op| {
            cancel.check()?;
            tile.visit(self, op, options.max_pixels)
        })?;
        tile.punch(view, page);
        Ok(tile)
    }
    /// A page or region with the colours of its print. A black area can go
    /// on outside the region, so a little more than the region is painted.
    fn preview(&mut self, options: &ExportOptions, cancel: &CancellationToken) -> Result<Bitmap> {
        let view = self.view;
        let dpi = view.styles().page.dpi;
        let proof = if let Some(proof) = &self.proof {
            proof.clone()
        } else {
            let policy = PrintPolicy::resolve(&view.styles().settings, dpi);
            let proof = PrintProof::new(&policy, &policy.transform(view.document())?, true, cancel)?;
            self.proof.insert(Arc::new(proof)).clone()
        };
        let scale = options.dpi / dpi;
        let plain = ExportOptions { print_preview: false, ..options.clone() };
        let Some(region) = options.region else {
            let mut out = self.render(&plain, cancel)?;
            proof.apply(&mut out.rgba, out.width as usize, out.height as usize, scale)?;
            return Ok(out);
        };
        let own = Region::new(options.area(view)?, scale);
        let around = f64::from(proof.margin(scale)) / scale;
        let mut out = self.render(&ExportOptions { region: Some(region.expand(around)), ..plain }, cancel)?;
        proof.apply(&mut out.rgba, out.width as usize, out.height as usize, scale)?;
        Ok(own.cut(out))
    }
    /// Rasterize a page or region on a fixed global pixel grid. Adjacent
    /// regions share edges rounded once in device space. Complete and partial
    /// draws use the same internal tiles, including an antialiasing margin.
    pub fn render(&mut self, options: &ExportOptions, cancel: &CancellationToken) -> Result<Bitmap> {
        cancel.check()?;
        if options.print_preview {
            return self.preview(options, cancel);
        }
        let view = self.view;
        let area = options.area(view)?;
        let page = view.page(options.page).ok_or(Error::InvalidPosition)?;
        let scale = options.dpi / view.styles().page.dpi;
        if !scale.is_finite() || scale <= 0.0 {
            return Err(Error::Configuration("raster dpi".into()));
        }
        let edge = |v: f64| -> Result<u32> {
            let value = (v * scale).round();
            if !(0.0..=f64::from(u32::MAX - TILE - HALO)).contains(&value) {
                return Err(Error::Limit("raster extent"));
            }
            Ok(value as u32)
        };
        let (w, h) = (edge(page.bounds.width)?, edge(page.bounds.height)?);
        let (x, y) = (edge(area.x)?, edge(area.y)?);
        let (right, bottom) = (edge(area.right())?.min(w), edge(area.bottom())?.min(h));
        let (width, height) = (right.saturating_sub(x), bottom.saturating_sub(y));
        let length = codec::guard(width, height, options.max_pixels)?;
        let mut rgba = Vec::new();
        rgba.try_reserve_exact(length).map_err(|_| Error::Limit("raster buffer"))?;
        rgba.resize(length, 0);
        let below = if options.beneath { holes::below(view, options.page) } else { vec![] };
        for ty in ((y / TILE) * TILE..bottom).step_by(TILE as usize) {
            for tx in ((x / TILE) * TILE..right).step_by(TILE as usize) {
                cancel.check()?;
                let (left, top) = (tx.saturating_sub(HALO), ty.saturating_sub(HALO));
                let (tw, th) = ((tx + TILE + HALO).min(w) - left, (ty + TILE + HALO).min(h) - top);
                let local = |v: u32| f64::from(v) / scale;
                let visible = Rect::new(local(left), local(top), local(tw), local(th));
                let map = Transform::scale(scale, scale)
                    .then(Transform::translation(Point::new(-f64::from(left), -f64::from(top))));
                let mut tile = self.sheet(options.page, (tw, th), map, visible, options, cancel)?;
                for layer in below.iter().rev() {
                    let near = layer.above.iter().all(|set| set.iter().any(|h| h.bounds.intersects(visible)));
                    let Some(mask) = near.then(|| tile.opening(&layer.above)).transpose()?.flatten() else {
                        continue;
                    };
                    let page =
                        layer.page.map(|n| self.sheet(n, (tw, th), map, visible, options, cancel)).transpose()?;
                    tile.show(page.as_ref().map(|p| &p.pixels), layer, &mask)?;
                }
                let data = tile.pixels.take_demultiplied();
                let start = x.max(tx);
                let len = ((tx + TILE).min(right) - start) as usize * 4;
                for row in y.max(ty)..(ty + TILE).min(bottom) {
                    let i = 4 * ((row - top) as usize * tw as usize + (start - left) as usize);
                    let j = 4 * ((row - y) as usize * width as usize + (start - x) as usize);
                    rgba[j..j + len].copy_from_slice(&data[i..i + len]);
                }
            }
        }
        Ok(Bitmap { x, y, width, height, rgba })
    }
}
