//! Pictures that an HTML page has as elements over its drawing, where styles
//! and scripts reach them and a reader can save them.
use super::{Command, Path, PathElement, Rect, Transform};
use crate::{
    Medium, Result, Snapshot,
    paint::Blend,
    vdt::{Image, Object},
};
use std::collections::{BTreeMap, BTreeSet};

/// Where each picture stands on the page, by its address in the snapshot.
pub(in crate::publication) type Plates = BTreeMap<usize, Rect>;

pub(in crate::publication) fn address(img: &Image) -> usize {
    std::ptr::from_ref(img) as usize
}

struct Frame {
    map: Transform,
    /// Nothing around cuts, mixes or fades what is inside.
    plain: bool,
    clip: Option<Rect>,
}

fn hull(path: &[PathElement], pen: f64) -> Option<Rect> {
    let points = path.iter().flat_map(|e| match *e {
        PathElement::Move(p) | PathElement::Line(p) => [Some(p), None, None],
        PathElement::Quad(p, q) => [Some(p), Some(q), None],
        PathElement::Cubic(p, q, r) => [Some(p), Some(q), Some(r)],
        PathElement::Close => [None; 3],
    });
    let all = points.flatten().map(|p| Rect::new(p.x, p.y, 0., 0.)).reduce(Rect::union)?;
    Some(all.expand(pen))
}

/// The pictures that figures and cells of the page show whole, upright and
/// with nothing over them.
pub(in crate::publication) fn plates(view: &Snapshot, page: usize) -> Result<Plates> {
    let mut wanted = BTreeSet::new();
    for f in view.page(page).into_iter().flat_map(|p| p.fragments.iter()) {
        match f.object.as_deref() {
            Some(Object::Image(img)) if !img.decorative && img.video.is_none() => _ = wanted.insert(address(img)),
            Some(Object::Table(t)) => {
                let own = t.cells.iter().filter_map(|c| c.image.as_deref()).filter(|img| !img.decorative);
                wanted.extend(own.filter(|img| img.video.is_none()).map(address));
            }
            _ => (),
        }
    }
    let mut out = Plates::new();
    if wanted.is_empty() || view.page(page).is_none_or(|p| p.die_cut.is_some()) {
        return Ok(out);
    }
    let mut twice = BTreeSet::new();
    let mut stack: Vec<Frame> = vec![];
    view.paint_for(Medium::Html, page, None, |op| {
        let (map, plain, clip) = stack.last().map_or((Transform::IDENTITY, true, None), |f| (f.map, f.plain, f.clip));
        let mark = match &op {
            Command::Push(g) => {
                let own = g.clip.map(|c| g.transform.then(map).bounds(c));
                let [a, b, c, d, ..] = g.transform.0;
                let clip = match (clip, own) {
                    (Some(a), Some(b)) => Some(a.intersection(b).unwrap_or_default()),
                    (a, b) => a.or(b),
                };
                let plain = plain
                    && (b, c) == (0., 0.)
                    && a > 0.
                    && d > 0.
                    && g.opacity >= 1.
                    && g.blend == Blend::Normal
                    && g.mask().is_none()
                    && g.contour_clip().is_none();
                stack.push(Frame { map: g.transform.then(map), plain, clip });
                return Ok(());
            }
            Command::Pop => {
                stack.pop();
                return Ok(());
            }
            Command::Path(Path::Rect(r), _) | Command::Vector(r, ..) => Some(*r),
            Command::Path(Path::Contours(c), _) => hull(c, 4.),
            Command::Path(Path::Rule(p, q), _) => Some(Rect::new(p.x, p.y, 0., 0.).union(Rect::new(q.x, q.y, 0., 0.))),
            Command::Shape(s) => hull(&s.path, s.line().map_or(0., |pen| pen.width)),
            Command::Dashed(d) => hull(d.path, d.width),
            Command::Glyphs(l) => match l.run.ink {
                Some(ink) => Some(ink.translate(l.origin)),
                None => return Ok(()),
            },
            Command::Halo(l, _, width) => l.run.ink.map(|ink| ink.translate(l.origin).expand(*width)),
            Command::Image(i) => Some(i.destination()),
            // Anywhere.
            Command::Qr(_) | Command::Equation(_) => None,
        };
        let area = mark.map(|m| map.bounds(m));
        let shown = area.map(|m| clip.map_or(Some(m), |c| m.intersection(c)));
        match shown {
            Some(Some(shown)) => {
                out.retain(|_, r: &mut Rect| r.intersection(shown).is_none_or(|x| x.width.min(x.height) <= 0.))
            }
            Some(None) => (),
            None => out.clear(),
        }
        if let (Command::Image(i), Some(area)) = (&op, area) {
            let key = address(i);
            // Whole, give or take what rounding cuts.
            let whole = clip.is_none_or(|c| c.expand(0.01).union(area) == c.expand(0.01));
            if wanted.contains(&key) {
                if plain && whole && area.width > 0. && area.height > 0. && twice.insert(key) {
                    out.insert(key, area);
                } else {
                    out.remove(&key);
                }
            }
        }
        Ok(())
    })?;
    Ok(out)
}
