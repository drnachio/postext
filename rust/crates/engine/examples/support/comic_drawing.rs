//! Observe public native commands at the same boundary as drawing.mjs.
//! Only the interchange probe converts the paths to 1.x decimal precision.
use super::{dialogue::Timer, illustrated::round};
use postext_engine::{
    Brush, Color, Command, DisplayList, Owner, Path, PathElement, Point, Result, Snapshot, Transform,
    comics::{PanelBox, lettering::LetterPaint},
};
use serde_json::{Value, json};

fn hex(c: Color) -> String {
    assert_eq!(c.a, 255);
    format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
}

#[derive(Clone, Copy, Default)]
struct State<'a> {
    panel: Option<&'a PanelBox>,
    ink: Option<&'a LetterPaint>,
    offset: Point,
    turn: Transform,
    picture: Transform,
    commands: [usize; 2],
}

impl State<'_> {
    fn path(&self, path: &[PathElement]) -> Value {
        // Canvas records four arcTo calls. Check the concrete cubics
        // separately before projecting them back to their source arcs.
        if let Some(p) = self.panel
            && p.radius > 0.
            && path == p.outline().as_ref()
        {
            let (x, y, w, h, r) = (p.bounds.x, p.bounds.y, p.bounds.width, p.bounds.height, p.radius);
            assert_eq!(path.iter().filter(|v| matches!(v, PathElement::Cubic(..))).count(), 4);
            return json!([
                ["M", x + r, y],
                ["L", x + w - r, y],
                ["A", x + w, y, x + w, y + r, r],
                ["L", x + w, y + h - r],
                ["A", x + w, y + h, x + w - r, y + h, r],
                ["L", x + r, y + h],
                ["A", x, y + h, x, y + h - r, r],
                ["L", x, y + r],
                ["A", x, y, x + r, y, r],
                ["Z"]
            ]);
        }
        let n = |v, d| {
            if self.ink.is_none() {
                v
            } else if self.offset == Point::ZERO {
                round(v, 100.)
            } else {
                round(round(v, 100.) + d, 1000.)
            }
        };
        let pt = |p: Point| Point::new(n(p.x, self.offset.x), n(p.y, self.offset.y));
        path.iter()
            .map(|v| match *v {
                PathElement::Move(p) => json!(["M", pt(p).x, pt(p).y]),
                PathElement::Line(p) => json!(["L", pt(p).x, pt(p).y]),
                PathElement::Cubic(p, q, r) => json!(["C", pt(p).x, pt(p).y, pt(q).x, pt(q).y, pt(r).x, pt(r).y]),
                PathElement::Close => json!(["Z"]),
                PathElement::Quad(..) => panic!("unexpected quadratic"),
            })
            .collect()
    }
}

fn capture(list: &DisplayList<'_>) -> Value {
    let mut ops = Vec::new();
    let mut state = State::default();
    let mut stack = Vec::new();
    for &command in &list.commands {
        match command {
            Command::Push(g) => {
                stack.push(state);
                match g.owner {
                    Owner::ComicPanel(panel) | Owner::ComicOverlay(panel) => state.panel = Some(panel),
                    Owner::Balloon(paint) => {
                        let (b, ink) = (paint.placed(), paint.letters);
                        state.offset = b.offset;
                        state.turn = b.effect();
                        assert_eq!(g.transform, Transform::translation(b.offset).then(state.turn));
                        state.ink = Some(ink);
                    }
                    Owner::ContourClip(c) => ops.push(json!(["clip", state.path(c)])),
                    Owner::ImageCrop => state.picture = g.transform,
                    _ => {}
                }
            }
            Command::Pop => state = stack.pop().unwrap(),
            _ if state.panel.is_none() && state.ink.is_none() => continue,
            Command::Image(img) => {
                let r = img.destination();
                let t = Transform::translation(r.origin()).then(state.picture);
                ops.push(json!(["image", img.file.as_deref(), t.0, r.width, r.height]));
            }
            Command::Path(Path::Rect(b), Brush::Fill(c, _)) => {
                ops.push(json!(["ground", hex(c), b.x, b.y, b.width, b.height]))
            }
            Command::Path(Path::Contours(c), Brush::RoundStroke(ink, w)) => {
                ops.push(json!(["stroke", hex(ink), w, [], state.turn.0, state.path(c)]));
            }
            Command::Dashed(d) => ops.push(json!([
                "stroke",
                hex(d.color),
                d.width,
                d.lengths().collect::<Vec<_>>(),
                state.turn.0,
                state.path(d.path)
            ])),
            Command::Path(Path::Contours(c), Brush::Fill(ink, _)) => {
                ops.push(json!(["fill", hex(ink), state.turn.0, state.path(c)]))
            }
            Command::Halo(l, _, _) | Command::Glyphs(l) => {
                let i = usize::from(matches!(command, Command::Halo(..)));
                let draw = &state.ink.unwrap().commands()[state.commands[i]];
                state.commands[i] += 1;
                assert!(std::ptr::eq(l.run, &draw.run));
                let local = draw.transform.then(Transform::translation(state.offset));
                let mut submit = |kind: &str, c: Color, w: f64| {
                    ops.push(json!([
                        kind,
                        draw.paint_text(),
                        state.turn.0,
                        local.0,
                        l.run.size,
                        hex(c),
                        l.run.rtl(),
                        draw.tracking,
                        w
                    ]))
                };
                if let Command::Halo(_, c, w) = command {
                    submit("text", c, 0.);
                    submit("halo", c, w);
                } else {
                    submit("text", l.run.color, 0.);
                }
            }
            _ => panic!("unexpected comic command"),
        }
    }
    assert!(stack.is_empty());
    json!({"index":list.page,"ops":ops})
}

fn detail(list: &DisplayList<'_>) -> Value {
    let mut raw = vec![];
    let mut inside = false;
    for &command in &list.commands {
        match command {
            Command::Push(g) => {
                if let Some((path, _)) = g.contour_clip() {
                    raw.push(json!(["clip", State::default().path(path)]));
                }
                if let Owner::Balloon(paint) = g.owner {
                    let p = paint.placed();
                    inside = true;
                    let block = &p.balloon.text.block;
                    raw.push(json!([
                        "balloon",
                        p.panel.index(),
                        p.index,
                        g.transform.0,
                        p.offset.x,
                        block.bounds.x,
                        block.lines.iter().map(|l| (l.text.as_ref(), l.offset)).collect::<Vec<_>>()
                    ]));
                }
            }
            Command::Pop => inside = false,
            Command::Path(Path::Contours(path), _) | Command::Dashed(postext_engine::Dashed { path, .. }) => {
                raw.push(json!(["outline", State::default().path(path)]));
            }
            Command::Glyphs(l) if inside => {
                let glyphs: Value = l
                    .glyphs
                    .iter()
                    .map(|g| {
                        json!([
                            g.id,
                            g.cluster,
                            g.cluster_end,
                            g.source_start,
                            g.source_end,
                            g.pen,
                            g.advance,
                            l.placement(g).0
                        ])
                    })
                    .collect();
                raw.push(json!(["glyphs", l.text, glyphs]));
            }
            _ => {}
        }
    }
    raw.into()
}

// Exclude interrogation and JSON from the measure on both targets.
fn measure(snapshot: &Snapshot, pages: &[usize]) -> Result<usize> {
    let lists = pages.iter().map(|&i| snapshot.display_list(i)).collect::<Result<Vec<_>>>()?;
    Ok(std::hint::black_box(lists).iter().map(|l| l.commands.len()).sum::<usize>())
}

#[cfg(target_arch = "wasm32")]
thread_local! {
    static LAST:std::cell::RefCell<Option<(Snapshot,Vec<usize>)>>=const{std::cell::RefCell::new(None)};
}

// Unique fixture symbol. The caller cannot supply a pointer or a page index.
#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn fixture_display() -> usize {
    LAST.with_borrow(|slot| slot.as_ref().and_then(|(view, pages)| measure(view, pages).ok()).unwrap_or_default())
}

pub(super) fn project(snapshot: Snapshot, rec: &mut impl Timer) -> Result<Value> {
    let pages: Vec<_> = snapshot.pages().filter(|p| p.comic().is_some()).map(|p| p.index).collect();
    let build = || pages.iter().map(|&i| snapshot.display_list(i)).collect::<Result<Vec<_>>>();
    let original = build()?;
    let count = rec.sample("display", || measure(&snapshot, &pages))?;
    assert_eq!(count, original.iter().map(|l| l.commands.len()).sum::<usize>());
    let result: Value = original.iter().map(capture).collect();
    assert_eq!(result, build()?.iter().map(capture).collect::<Value>());
    let raw: Value = original.iter().map(detail).collect();
    #[cfg(target_arch = "wasm32")]
    LAST.with_borrow_mut(|slot| *slot = Some((snapshot, pages)));
    Ok(json!({"pages":result,"raw":raw,"count":count}))
}
