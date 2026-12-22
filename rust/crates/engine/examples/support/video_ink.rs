//! Project the commands consumed by renderers. No direct read of the
//! control geometry to infer what a display list would have painted.
use postext_engine::{Brush, Color, Command, DisplayList, Owner, Path, PathElement, Rect, Transform};
use serde_json::{Value, json};

fn ink(c: Color) -> String {
    let rgb = format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b);
    if c.a == 255 { rgb } else { format!("{rgb}{:02x}", c.a) }
}

fn shape(path: Path<'_>, map: Transform) -> Value {
    use PathElement::*;
    match path {
        Path::Rect(b) => json!({"kind":"rect","rect":super::box_value(map.bounds(b))}),
        Path::Rule(..) => panic!("unexpected video rule"),
        Path::Contours(
            [
                Move(a),
                Line(b),
                Cubic(_, _, c),
                Line(d),
                Cubic(_, _, e),
                Line(f),
                Cubic(_, _, g),
                Line(h),
                Cubic(_, _, z),
                Close,
            ],
        ) => {
            let r = a.x - g.x;
            let rect = Rect::new(g.x, a.y, c.x - g.x, e.y - a.y);
            for (p, q) in [
                (b.x, c.x - r),
                (c.y, a.y + r),
                (d.y, e.y - r),
                (e.x, c.x - r),
                (f.x, g.x + r),
                (g.y, e.y - r),
                (h.y, a.y + r),
                (z.x, a.x),
            ] {
                assert!((p - q).abs() < 1e-8);
            }
            assert_eq!(a, z);
            json!({"kind":"rect","rect":super::box_value(map.bounds(rect)),"radius":r})
        }
        Path::Contours(elements) => {
            let sub = elements
                .iter()
                .map(|op| match *op {
                    Move(p) | Line(p) => {
                        let p = map.apply(p);
                        json!({"op":if matches!(op,Move(_)){"M"}else{"L"},"x":p.x,"y":p.y})
                    }
                    Cubic(a, b, c) => {
                        let [a, b, c] = [a, b, c].map(|p| map.apply(p));
                        json!({"op":"C","x1":a.x,"y1":a.y,"x2":b.x,"y2":b.y,"x":c.x,"y":c.y})
                    }
                    Close => json!({"op":"Z"}),
                    Quad(..) => panic!("unexpected quadratic"),
                })
                .collect::<Vec<_>>();
            json!({"kind":"path","subpaths":[sub]})
        }
    }
}

pub(super) fn items(list: &DisplayList<'_>) -> Vec<Value> {
    let mut result: Vec<Value> = vec![];
    let mut stack = vec![];
    let mut active = false;
    let mut map = Transform::IDENTITY;
    list.replay_expanded(|command| {
        match command {
            Command::Push(g) => {
                stack.push((map, active));
                map = g.transform.then(map);
                active |= matches!(g.owner, Owner::Video(_));
            }
            Command::Pop => {
                (map, active) = stack.pop().unwrap();
            }
            Command::Image(i) if active => result.push(json!({"kind":"image","fileId":i.file.as_deref()})),
            Command::Path(path, Brush::Fill(c, _)) if active => {
                let mut out = shape(path, map);
                out["fill"] = ink(c).into();
                result.push(out);
            }
            Command::Path(path, Brush::RoundStroke(c, w)) if active => {
                let last = result.last_mut().unwrap();
                assert_eq!(last["subpaths"], shape(path, map)["subpaths"]);
                last["stroke"] = json!({"color":ink(c),"widthPx":w,"join":"round"});
            }
            _ if active => panic!("unexpected poster command"),
            _ => (),
        }
        Ok::<_, ()>(())
    })
    .unwrap();
    assert!(stack.is_empty());
    result
}
