//! Replay native split parsing, interactive edits, clipped panels and hit predicates.
#[path = "support/timings.rs"]
mod timings;
use postext_engine::{
    Error, Point, Rect, Result,
    comics::{
        Axis, Direction, Edge, Edges, Geometry, Grid, Size, Split, SplitItem, SplitList, merge_cells, move_divider,
        point_in_polygon, split_cell,
    },
};
use serde_json::{Value, json};
use std::io::{self, BufRead};
use timings::Recorder;

fn axis(v: Axis) -> &'static str {
    match v {
        Axis::Rows => "rows",
        Axis::Columns => "columns",
    }
}
fn rect(r: Rect) -> Value {
    json!({"x":r.x,"y":r.y,"width":r.width,"height":r.height})
}
fn point(p: Point) -> Value {
    json!({"x":p.x,"y":p.y})
}
fn edge(e: Edge) -> &'static str {
    match e {
        Edge::Left => "left",
        Edge::Right => "right",
        Edge::Top => "top",
        Edge::Bottom => "bottom",
    }
}

fn size(item: &SplitItem) -> Value {
    let mut data = json!({"sourceStart":item.token.start.utf16,"sourceEnd":item.token.end.utf16});
    match item.size {
        Size::Auto { implicit } => {
            data["star"] = true.into();
            if implicit {
                data["implicit"] = true.into();
            }
        }
        Size::Fixed { start, end, percent } => {
            data["star"] = false.into();
            data["start"] = start.into();
            if let Some(value) = end {
                data["end"] = value.into();
            }
            if percent {
                data["percent"] = true.into();
            }
        }
    }
    data
}

fn group(list: &SplitList) -> Value {
    let mut value = json!({"sourceStart":list.source.start.utf16,"sourceEnd":list.source.end.utf16});
    if let Some(a) = list.axis {
        value["axis"] = axis(a).into();
    }
    value["items"] = list
        .items
        .iter()
        .map(|item| {
            let mut v =
                json!({"sourceStart":item.source.start.utf16,"sourceEnd":item.source.end.utf16,"size":size(item)});
            if let Some(child) = &item.children {
                v["children"] = group(child);
            }
            v
        })
        .collect();
    value
}

fn parsed(split: &Split) -> Value {
    let mut tokens = vec![];
    split.tree.visit(|path, index, item| tokens.push(json!({"path":path,"index":index,"size":size(item)})));
    let issues: Vec<_> = split
        .issues
        .iter()
        .map(|issue| {
            let mut v = json!({"sourceStart":issue.source.start.utf16,"sourceEnd":issue.source.end.utf16,
            "message":issue.message,"kind":if issue.total.is_some(){"overflow"}else{"syntax"}});
            if let Some(n) = issue.total {
                v["total"] = n.into();
            }
            v
        })
        .collect();
    json!({"tree":group(&split.tree),"tokens":tokens,"issues":issues})
}

#[derive(Default)]
struct Review {
    lines: Vec<Value>,
    edits: Vec<String>,
    leaves: Vec<Vec<usize>>,
}
impl Review {
    fn add(&mut self, src: &str, list: &SplitList, path: &mut Vec<usize>) -> Result<()> {
        let pairs = list.lines();
        self.lines.push(json!({"path":path,"lines":{"start":pairs.iter().map(|p|p[0]).collect::<Vec<_>>(),
          "end":pairs.iter().map(|p|p[1]).collect::<Vec<_>>()}}));
        for i in 0..pairs.len() {
            self.edits.push(move_divider(src, path, i, 43.25, None)?);
            self.edits.push(move_divider(src, path, i, -2., Some(99.5))?);
            self.edits.push(move_divider(src, path, i, 58.8, Some(29.4))?);
            self.edits.push(merge_cells(src, path, i)?);
        }
        for i in 0..list.items.len() {
            path.push(i);
            for axis in [Axis::Rows, Axis::Columns] {
                self.edits.push(split_cell(src, path, axis)?);
            }
            path.pop();
        }
        for (i, item) in list.items.iter().enumerate() {
            path.push(i);
            if let Some(child) = &item.children {
                self.add(src, child, path)?;
            } else {
                self.leaves.push(path.clone());
            }
            path.pop();
        }
        Ok(())
    }
}

fn model(g: &Geometry) -> Value {
    let cells: Vec<_> = g
        .cells
        .iter()
        .map(|c| {
            json!({
                "path":c.path,"polygon":c.polygon.iter().copied().map(point).collect::<Vec<_>>(),"bbox":rect(c.bounds),
                "rect":c.rectangular,"touches":c.touches.iter().map(edge).collect::<Vec<_>>(),"raw":rect(c.raw)
            })
        })
        .collect();
    let lines: Vec<_> = g
        .lines
        .iter()
        .map(|l| {
            json!({"path":l.path,"boundary":l.boundary,"axis":axis(l.axis),
        "a":point(l.segment[0]),"b":point(l.segment[1]),"gutter":l.gutter,"parent":rect(l.parent),
        "startPercent":l.percentages[0],"endPercent":l.percentages[1],"min":l.limits[0],"max":l.limits[1]})
        })
        .collect();
    json!({"cells":cells,"lines":lines})
}

fn predicates(g: &Geometry) -> Value {
    g.cells
        .iter()
        .map(|c| {
            let r = c.bounds;
            let points = [
                r.center(),
                Point::new(r.x - 0.125, r.bottom()),
                Point::new(r.x + r.width * 0.02, r.y + r.height * 0.04),
                Point::new(r.x + r.width * 0.98, r.y + r.height * 0.92),
            ];
            json!(points.map(|p| point_in_polygon(&c.polygon, p)))
        })
        .collect()
}

fn run(v: &Value, count: usize) -> Result<Value> {
    let source = v["split"].as_str().ok_or(Error::InvalidPosition)?;
    let number = |x: &Value, k: &str| x[k].as_f64().expect("numeric grid parameter");
    let frame = |x: &Value| Rect::new(number(x, "x"), number(x, "y"), number(x, "width"), number(x, "height"));
    let views: Vec<_> = v["views"]
        .as_array()
        .ok_or(Error::InvalidPosition)?
        .iter()
        .map(|x| {
            let grid = Grid {
                frame: frame(&x["frame"]),
                bleed: frame(&x["bleedBox"]),
                row_gutter: number(&x["gutter"], "rows"),
                column_gutter: number(&x["gutter"], "columns"),
                direction: if x["direction"] == "rtl" { Direction::Rtl } else { Direction::Ltr },
            };
            let allowed = x["bleed"]
                .as_array()
                .map(|s| s.iter().map(|n| grid.direction.edge(n.as_str().unwrap()).unwrap()).collect())
                .unwrap_or(Edges::NONE);
            (grid, allowed)
        })
        .collect();
    let split = Split::parse(source)?;
    let mut review = Review::default();
    review.add(source, &split.tree, &mut vec![])?;
    let layout = || views.iter().map(|(grid, bleed)| grid.layout(&split.tree, |_| *bleed)).collect::<Result<Vec<_>>>();
    let original = layout()?;
    let mut rec = Recorder::default();
    for i in 0..count + 5 {
        if i == 5 {
            rec = Recorder::default();
        }
        assert_eq!(rec.time("parse", || Split::parse(source))?, split);
        if split.tree.items.len() > 1 {
            let text = rec.time("move", || move_divider(source, &[], 0, 43.25, None))?;
            assert_eq!(text, review.edits[0]);
        }
        assert_eq!(rec.time("geometry", layout)?, original);
    }
    let control = json!({"parsed":parsed(&split),"serialized":split.tree.to_string(),"lines":review.lines,
        "leaves":review.leaves,"edits":review.edits,"layout":original.iter().map(model).collect::<Vec<_>>(),
        "hits":original.iter().map(predicates).collect::<Vec<_>>()});
    Ok(json!({"key":v["key"],"control":control,"ms":rec.samples,"requests":rec.requests,"bytes":rec.bytes}))
}

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let n = if std::env::args().any(|a| a == "--smoke") { 1 } else { 101 };
    for line in io::stdin().lock().lines() {
        let req = serde_json::from_str(&line?)?;
        println!("{}", run(&req, n)?);
    }
    Ok(())
}
