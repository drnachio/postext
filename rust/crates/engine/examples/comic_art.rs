//! Native artwork, strip and physical panel transcript. I/O and JSON
//! conversion are outside all timed operations.
#[path = "support/comic_frames.rs"]
mod frames;
#[path = "support/sheet_view.rs"]
mod sheet_view;
#[path = "support/timings.rs"]
mod timings;
use postext_engine::{
    Alignment, Error, Point, Rect, Result,
    comics::{Artwork, Dimension, Direction, Fit, Properties, Split, Strip, StripPosition, StripWidth, panel_padding},
};
use serde_json::{Value, json};
use std::io::{self, BufRead};
use timings::Recorder;

fn number(v: &Value) -> f64 {
    v.as_f64().expect("number")
}
fn input_point(v: &Value) -> Point {
    Point::new(number(&v["x"]), number(&v["y"]))
}
fn input_rect(v: &Value) -> Rect {
    Rect::new(number(&v["x"]), number(&v["y"]), number(&v["width"]), number(&v["height"]))
}
fn point(p: Point) -> Value {
    json!({"x":p.x,"y":p.y})
}
fn rect(r: Rect) -> Value {
    json!({"x":r.x,"y":r.y,"width":r.width,"height":r.height})
}

fn samples<T: PartialEq + std::fmt::Debug>(
    rec: &mut Recorder,
    count: usize,
    key: &'static str,
    mut f: impl FnMut() -> Result<T>,
) -> Result<T> {
    let baseline = f()?;
    for _ in 1..5 {
        assert_eq!(f()?, baseline);
    }
    for _ in 0..count {
        assert_eq!(rec.time(key, &mut f)?, baseline);
    }
    Ok(baseline)
}

fn crops(v: &Value, rec: &mut Recorder, count: usize) -> Result<Value> {
    let input = &v["input"];
    let art = Artwork {
        width: number(&input["width"]),
        height: number(&input["height"]),
        fit: if input["fit"] == "contain" { Fit::Contain } else { Fit::Cover },
        mirrored: input["mirrored"] == true,
        safe_area: input.get("safeArea").map(input_rect),
        crop: input.get("crop").map(input_rect),
        focus: input.get("focus").map(input_point),
    };
    let cell = input_rect(&input["cell"]);
    let b = samples(rec, count, "crop", || art.place(cell))?;
    let range = art.feasible_aspects();
    let marks = v["marks"].as_array().unwrap();
    let points: Vec<_> = marks.iter().map(|m| point(b.point(input_point(m)))).collect();
    let boxes: Vec<_> = v["regions"].as_array().unwrap().iter().map(|r| rect(b.rect(input_rect(r)))).collect();
    let outside: Vec<_> = marks.iter().filter(|m| art.anchor_outside(input_point(m))).map(|m| &m["id"]).collect();
    Ok(json!({"crop":{"source":rect(b.source),"box":rect(b.bounds),"letterbox":b.letterbox,"fallback":b.fallback},
        "range":{"min":range.start(),"max":range.end()},"points":points,"boxes":boxes,"outside":outside}))
}

fn dimension(d: Dimension) -> Value {
    json!({"value":d.value,"unit":d.unit})
}
fn placement(s: Strip<'_>) -> Value {
    let span = if s.page { "page" } else { "column" };
    let position = match s.position {
        StripPosition::Here => "here",
        StripPosition::Auto => "auto",
        StripPosition::Top => "top",
        StripPosition::Bottom => "bottom",
    };
    let align = match s.align {
        Alignment::Start => "start",
        Alignment::End => "end",
        _ => "center",
    };
    let mut v = json!({"span":span,"position":position,"align":align});
    if let Some(h) = s.height {
        v["height"] = dimension(h);
    }
    if let Some(a) = s.aspect {
        v["aspect"] = a.into();
    }
    if let Some(w) = s.width {
        v["width"] = match w {
            StripWidth::Length(l) => json!({"length":dimension(l)}),
            StripWidth::Fraction(f) => json!({"fraction":f}),
        };
    }
    for (key, value) in [("id", s.id), ("type", s.kind), ("caption", s.caption)] {
        if let Some(t) = value {
            v[key] = t.into();
        }
    }
    v
}

fn sizes(v: &Value, rec: &mut Recorder, count: usize) -> Result<Value> {
    let p = Properties { values: serde_json::from_value(v["attrs"].clone()).unwrap(), ..Default::default() };
    let split = Split::parse(v["split"].as_str().unwrap())?;
    let views = v["views"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| (number(&x[0]), number(&x[1]), x[2] == true, number(&x[3])))
        .collect::<Vec<_>>();
    let cell = input_rect(&v["box"]);
    let pad = v["pad"].as_str();
    let (strip, grid, aspect, results) = samples(rec, count, "measure", || {
        let strip = Strip::read(&p);
        let grid = split.tree.shape();
        let aspect = strip.ratio(&split.tree);
        let results = views
            .iter()
            .map(|&(measure, dpi, vertical, max)| {
                let width = strip.width(measure, dpi)?;
                let offset = strip.offset(measure, width);
                let extent = strip.extent(&split.tree, width, dpi, vertical, max)?;
                let padding = pad
                    .and_then(|s| panel_padding(s, cell, if vertical { Direction::Rtl } else { Direction::Ltr }, dpi));
                Ok((width, offset, extent, padding))
            })
            .collect::<Result<Vec<_>>>()?;
        Ok((strip, grid, aspect, results))
    })?;
    let views: Vec<_> = results
        .into_iter()
        .map(|(width, offset, extent, padding)| {
            let mut v = json!({"width":width,"offset":offset,"extent":extent});
            if let Some(r) = padding {
                v["padding"] = json!({"left":r.left,"top":r.top,"bottom":r.bottom,"right":r.right});
            }
            v
        })
        .collect();
    Ok(
        json!({"placement":placement(strip),"grid":{"across":grid.across,"down":grid.down},"aspect":aspect,"views":views}),
    )
}

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let count = if std::env::args().any(|a| a == "--smoke") { 1 } else { 101 };
    let suite = std::env::args().skip(1).find(|a| a != "--smoke").unwrap_or_default();
    for line in io::stdin().lock().lines() {
        let v: Value = serde_json::from_str(&line?)?;
        let mut rec = Recorder::default();
        let control = if v.get("input").is_some() {
            crops(&v, &mut rec, count)?
        } else if v.get("attrs").is_some() {
            sizes(&v, &mut rec, count)?
        } else if v.get("resources").is_some() {
            frames::plates(&v, &mut rec, count, &suite)?
        } else {
            return Err(Error::Layout("unknown artwork control".into()).into());
        };
        println!(
            "{}",
            json!({"key":v["key"],"control":control,"ms":rec.samples,"requests":rec.requests,"bytes":rec.bytes})
        );
    }
    Ok(())
}
