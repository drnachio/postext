//! Compare every resolved pixel style and named cast selection.
use super::{balloons, dialogue::Timer};
use postext_engine::{
    Result,
    comics::{
        Role,
        lettering::{Catalogue, Style, StyleRequest, panel::JoinMode},
    },
};
use serde_json::{Value, json};

pub(super) fn style(s: &Style) -> Value {
    let mut out = balloons::style(s);
    if s.position.is_none() {
        out["position"] = "auto".into()
    }
    if s.double {
        out["double"] = true.into()
    }
    if s.double_dash {
        out["doubleDash"] = true.into()
    }
    if let Some(x) = s.drop_final_stop {
        out["dropFinalStop"] = x.into()
    }
    if s.halo_color.is_some() {
        out["halo"] = s.outline.halo.into()
    }
    if let Some(x) = s.outline.burst_points {
        out["burstPoints"] = x.into()
    }
    if let Some(x) = s.outline.burst_depth_ratio {
        out["burstDepthRatio"] = x.into()
    }
    for (name, value) in [("wobble", s.outline.wobble), ("letterSpacing", s.letter_spacing), ("skew", s.skew)] {
        if value != 0. {
            out[name] = value.into()
        }
    }
    out
}

pub(super) fn config(settings: &Value) -> Value {
    let mut c = settings.clone();
    c["layout"] = json!({"writingMode":settings["writingMode"]});
    c
}

pub(super) fn join(mode: JoinMode) -> &'static str {
    match mode {
        JoinMode::Butt => "butt",
        JoinMode::Connector => "connector",
        JoinMode::Separate => "none",
    }
}

pub(super) fn project(row: &Value, rec: &mut impl Timer) -> Result<Value> {
    let settings = config(&row["settings"]);
    let locale = settings["locale"].as_str().unwrap();
    let dpi = row["dpi"].as_f64().unwrap();
    let mut names = vec![];
    for actor in settings["comics"]["cast"].as_array().into_iter().flatten() {
        if let Some(id) = actor["id"].as_str().filter(|v| !v.is_empty())
            && !names.contains(&id)
        {
            names.push(id)
        }
    }
    let items = [
        json!({}),
        json!({"color":" sun ","font":"  Local "}),
        json!({"color":"#1B2"}),
        json!({"color":"none","font":"   "}),
        json!({"color":"unknown"}),
    ];
    let mut queries = vec![];
    for name in names {
        for (i, item) in items.iter().enumerate() {
            let id = match i {
                2 => Some("note"),
                4 => Some("thought"),
                _ => None,
            };
            queries.push((
                item,
                StyleRequest {
                    role: Role::Speech,
                    speaker: Some(name),
                    style: id,
                    family: item["font"].as_str(),
                    color: item["color"].as_str(),
                },
            ));
        }
    }
    let resolve = || Catalogue::resolve(&settings, locale, dpi);
    let initial = rec.sample("default", resolve)?;
    let (book, selected) = rec.sample("resolve", || {
        let book = resolve()?;
        let styles = queries.iter().map(|(_, q)| book.select(*q)).collect::<Vec<_>>();
        Ok((book, styles))
    })?;
    assert_eq!(book, initial);
    let choices: Value = selected
        .iter()
        .zip(queries)
        .map(|(s, (item, q))| {
            let mut v = json!({"speaker":q.speaker,"item":item,"style":style(s)});
            if let Some(id) = q.style {
                v["id"] = id.into()
            }
            v
        })
        .collect();
    Ok(json!({"vertical":book.vertical(),"em":book.em(),"inset":book.inset(),"join":join(book.policy().join),
        "strict":book.policy().strict,"styles":book.styles().iter().map(style).collect::<Vec<_>>(),"selected":choices}))
}
