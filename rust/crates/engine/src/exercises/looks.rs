//! The styles an exercise is printed with. They belong to the layout, not
//! to the publication's settings: every id starts with `__postext-ex-`, so
//! no authored fence can select one.
use super::settings::color;
use crate::utf16::Utf16 as _;
use crate::{Color, ParagraphStyle, Result, Styles, style::dim};
use serde_json::{Map, Value, json};
use std::{collections::BTreeMap, sync::Arc};

fn em(v: f64) -> Value {
    json!({"value":v,"unit":"em"})
}
fn pt(v: f64) -> Value {
    json!({"value":v,"unit":"pt"})
}
fn or(v: &Value, default: Value) -> Value {
    if v.is_null() { default } else { v.clone() }
}
fn merge(mut a: Value, b: Value) -> Value {
    if let (Some(a), Value::Object(b)) = (a.as_object_mut(), b) {
        a.extend(b);
    }
    a
}

/// Chip, paragraph and box styles of one exercise style.
#[derive(Debug)]
pub(crate) struct Looks {
    prefix: String,
    /// The publication's own chips, then the ones of the exercise.
    pub chips: Arc<Value>,
    texts: BTreeMap<&'static str, Value>,
    /// The styles in running text.
    outside: BTreeMap<&'static str, Arc<ParagraphStyle>>,
    /// The styles in the box of the exercise.
    paragraphs: BTreeMap<&'static str, Arc<ParagraphStyle>>,
    boxes: BTreeMap<&'static str, Arc<Value>>,
}
impl Looks {
    pub fn id(&self, name: &str) -> String {
        format!("{}-{name}", self.prefix)
    }
    pub fn paragraph(&self, name: &str) -> &Arc<ParagraphStyle> {
        self.paragraphs.get(name).unwrap_or(&self.paragraphs["text"])
    }
    pub fn base(&self, name: &str) -> &Arc<ParagraphStyle> {
        self.outside.get(name).unwrap_or(&self.outside["text"])
    }
    /// A style in a box with the text settings `frame`.
    pub fn within(&self, name: &str, frame: &Value, styles: &Styles) -> Result<ParagraphStyle> {
        let mut p = styles.styled_in(self.texts.get(name).unwrap_or(&self.texts["text"]), frame)?;
        p.chip_styles = self.chips.clone();
        p.name = Some(self.id(name).into());
        Ok(p)
    }
    pub fn frame(&self, name: &str) -> &Arc<Value> {
        self.boxes.get(name).unwrap_or(&self.boxes["frame"])
    }
    pub fn new(style: &Value, styles: &Styles, main: &str, suffix: &str) -> Result<Self> {
        let prefix = format!("__postext-ex-{}", style["id"].as_str().unwrap_or("exercise"));
        let chips = chips(style, &prefix, main);
        let mut all = styles.settings["chipStyles"].as_array().cloned().unwrap_or_default();
        all.extend(chips);
        let chips = Arc::new(Value::Array(all));
        let texts: BTreeMap<_, _> = texts(style, suffix).into_iter().collect();
        let set = |frame: &Value| -> Result<BTreeMap<_, _>> {
            texts
                .iter()
                .map(|(name, value)| {
                    let mut p = styles.styled_in(value, frame)?;
                    p.chip_styles = chips.clone();
                    p.name = Some(format!("{prefix}-{name}").into());
                    Ok((*name, Arc::new(p)))
                })
                .collect()
        };
        let outside = set(&Value::Null)?;
        let own = styles.settings["calloutStyles"]
            .as_array()
            .and_then(|all| all.iter().find(|b| !style["box"].is_null() && b["id"] == style["box"]))
            .map(|b| &b["body"])
            .filter(|body| body.is_object());
        let paragraphs = own.map_or_else(|| Ok(outside.clone()), set)?;
        let size = styles.body.text.size * 72. / styles.page.dpi;
        let boxes = boxes(style, &prefix, main, size).into_iter().map(|(k, v)| (k, Arc::new(v))).collect();
        Ok(Self { prefix, chips, texts, outside, paragraphs, boxes })
    }
}

/// Height of a shaped number's band and its drop below the baseline, in
/// ems of the text around it.
pub(crate) fn number_band(font: f64) -> (f64, f64) {
    let drop = font * (0.25 + 0.08);
    (font * (0.8 + 0.16) + drop, drop)
}

fn chips(style: &Value, prefix: &str, main: &str) -> Vec<Value> {
    let hex = |s: &str| json!({"hex":s,"model":"hex"});
    let n = &style["number"];
    let shape = n["shape"].as_str().unwrap_or("none");
    let shaped = shape != "none";
    let blank = &style["blank"];
    let ink = &blank["color"];
    let look = blank["look"].as_str().unwrap_or("line");
    let marker = style["options"]["marker"].as_str().unwrap_or("none");
    let answers = &style["answers"];
    let answer = or(&answers["color"], hex("#d6246e"));
    let main = hex(main);
    let id = |name: &str| format!("{prefix}-{name}");
    let zero = || em(0.);
    // A box takes the main colour of the book when it has none of its own.
    let ring = |v: Value| merge(v, json!({"borderColor":or(ink,main.clone())}));
    let face = |v: Value| {
        if answers["fontFamily"].is_null() { v } else { merge(v, json!({"fontFamily":answers["fontFamily"]})) }
    };
    let tick = ring(json!({"id":id("tick"),"backgroundEnabled":false,"borderWidth":em(0.07),
        "borderRadius":em(if marker=="circle" {1.} else {0.12}),"fontSize":em(0.8),"paddingX":zero(),
        "paddingY":zero(),"minWidth":em(1.05),"gap":em(0.4)}));
    let rank = |name: &str| {
        merge(
            tick.clone(),
            json!({"id":id(name),"fontSize":em(1.),"borderWidth":pt(0.8),"borderRadius":em(0.12),
            "minWidth":em(1.3),"paddingTop":em(0.1),"paddingBottom":em(0.04)}),
        )
    };
    let mut number = json!({"id":id("number"),"backgroundEnabled":shaped,"background":or(&n["background"],main.clone()),
        "borderWidth":pt(0.),"borderRadius":em(match shape {"disc"=>1.,"rounded"=>0.25,_=>0.}),
        "paddingX":em(if shaped {0.3} else {0.}),"paddingTop":em(if shaped {0.16} else {0.}),
        "paddingBottom":em(if shaped {0.08} else {0.}),"fontSize":or(&n["fontSize"],em(1.)),
        "color":or(&n["color"],if shaped {hex("#ffffff")} else {or(&n["background"],main.clone())}),
        "bold":n["fontWeight"].as_f64().unwrap_or(700.)>=600.,"gap":em(0.45)});
    if shaped {
        number["minWidth"] = em(1.25);
    }
    if !n["fontFamily"].is_null() {
        number["fontFamily"] = n["fontFamily"].clone();
    }
    let width = &blank["width"];
    let gap = json!({"id":id("blank"),"backgroundEnabled":false,"borderColor":or(ink,hex("#000000")),
        "borderWidth":if look=="none" {pt(0.)} else {or(&blank["weight"],pt(0.6))},
        "borderRadius":em(if look=="box" {0.12} else {0.}),"paddingX":em(0.2),
        "underline":match look {"line"=>json!("solid"),"dots"=>json!("dotted"),_=>Value::Null},
        "paddingTop":em(if look=="box" {0.12} else {0.}),"paddingBottom":em(if look=="box" {0.08} else {0.05}),
        "minWidth":if width.is_object() {width.clone()} else {or(&blank["minWidth"],em(3.))},"gap":em(0.2)});
    let filled =
        face(merge(gap.clone(), json!({"id":id("blank-answer"),"color":answer,"italic":answers["italic"]==true})));
    let on = |name: &str, extra: Value| {
        merge(
            json!({"id":id(name),"backgroundEnabled":false,"borderColor":answer,"borderWidth":em(0.06),
            "borderRadius":em(0.6),"paddingX":em(0.02),"paddingY":em(0.02),"gap":zero()}),
            extra,
        )
    };
    let bare = |name: &str, padding: f64| {
        json!({"id":id(name),"backgroundEnabled":false,"borderWidth":zero(),"borderRadius":em(0.6),
            "paddingX":em(padding),"paddingY":em(padding),"gap":zero()})
    };
    vec![
        number,
        json!({"id":id("level"),"backgroundEnabled":false,"borderWidth":pt(0.),"paddingX":zero(),"paddingY":zero(),
            "color":or(&style["level"]["color"],main.clone()),"fontSize":em(0.7),"gap":em(0.35)}),
        json!({"id":id("icon"),"backgroundEnabled":false,"borderWidth":pt(0.),"paddingX":zero(),"paddingY":zero(),
            "gap":em(0.35)}),
        gap,
        filled,
        merge(bare("choice", 0.08), json!({"paddingY":em(0.1)})),
        on("choice-ring", json!({"paddingY":em(0.04)})),
        tick.clone(),
        rank("rank"),
        merge(rank("rank-answer"), json!({"color":answer})),
        merge(
            tick,
            json!({"id":id("tick-on"),"backgroundEnabled":true,"background":answer,"borderColor":answer,
            "color":hex("#ffffff")}),
        ),
        ring(json!({"id":id("word"),"backgroundEnabled":false,"borderWidth":pt(0.6),"borderRadius":em(0.3),
            "paddingX":em(0.35),"paddingY":em(0.06),"gap":em(0.5)})),
        face(json!({"id":id("answer"),"backgroundEnabled":false,"borderWidth":pt(0.),"paddingX":zero(),
            "paddingY":zero(),"color":answer,"gap":em(0.25)})),
        bare("mark", 0.08),
        merge(bare("mark-plain", 0.), json!({"borderRadius":Value::Null})),
        on("mark-on", json!({})),
        on("mark-on-box", json!({"borderRadius":em(0.08)})),
        on(
            "mark-on-underline",
            json!({"borderWidth":em(0.08),"underline":"solid","paddingX":zero(),"paddingY":zero(),
            "borderRadius":Value::Null}),
        ),
        json!({"id":id("mark-on-highlight"),"backgroundEnabled":true,"background":hex("#ffe58a"),
            "borderWidth":zero(),"borderRadius":em(0.15),"paddingX":em(0.08),"paddingY":em(0.08),"gap":zero()}),
    ]
}

/// Room for a label before the text of an option, in ems.
fn label_room(options: &Value, suffix: &str) -> f64 {
    let marker = if options["marker"].as_str().unwrap_or("none") == "none" { 0. } else { 1.6 };
    if options["labels"] == "none" {
        return marker;
    }
    let units = |s: &str| s.utf16_len() as f64;
    let affix = units(options["prefix"].as_str().unwrap_or("")) + units(options["suffix"].as_str().unwrap_or(suffix));
    (1.1 + affix * 0.4).max(1.5) + marker
}

fn texts(style: &Value, suffix: &str) -> Vec<(&'static str, Value)> {
    let ins = &style["instruction"];
    let options = &style["options"];
    let room = label_room(options, suffix);
    let indent = or(&options["indent"], em(1.));
    let item = or(&style["itemSpacing"], em(0.25));
    let stop = |v: Value| json!({"position":v});
    let base = |extra: Value| {
        merge(json!({"firstLineIndent":em(0.),"spaceBetween":item,"marginTop":item,"marginBottom":item}), extra)
    };
    let mut lead = Map::new();
    for key in ["fontFamily", "fontSize", "color"] {
        if !ins[key].is_null() {
            lead.insert(key.into(), ins[key].clone());
        }
    }
    if !ins["color"].is_null() {
        lead.insert("boldColor".into(), ins["color"].clone());
    }
    if ins["italic"] == true {
        lead.insert("italic".into(), json!(true));
    }
    let lead = merge(json!({"firstLineIndent":em(0.),"spaceBetween":item,"marginBottom":em(0.4)}), Value::Object(lead));
    let stops = if room > 0. { json!([stop(em(room))]) } else { json!([]) };
    let hang = json!({"hangingIndent":em(room),"tabStops":stops});
    let row = |n: usize| {
        let stops: Vec<_> =
            (1..n).map(|k| stop(json!(format!("{}%", (k as f64 * 1000. / n as f64).round() / 10.)))).collect();
        base(json!({"indent":indent,"tabStops":stops}))
    };
    let columns = options["columns"].as_f64().map_or(1, |n| n.floor().clamp(1., 1000.) as usize);
    let mut out = vec![
        ("instruction", lead),
        ("option", merge(base(json!({"indent":indent})), hang.clone())),
        ("option-under", merge(base(json!({"indent":em(1.8),"marginBottom":em(0.5)})), hang)),
        ("row", merge(row(columns), json!({"tabInterval":em(8.)}))),
        ("item", base(json!({"hangingIndent":em(1.8),"tabStops":[stop(em(1.8))]}))),
        (
            "statement",
            base(json!({"hangingIndent":em(1.8),"tabStops":[stop(em(1.8)),{"position":"end","align":"end"}]})),
        ),
        ("pairs", base(json!({"tabStops":[stop(json!("50%"))]}))),
        (
            "key",
            json!({"firstLineIndent":em(0.),"hangingIndent":em(1.8),
                "tabStops":[stop(em(1.8)),stop(em(2.6)),stop(em(3.4))],"spaceBetween":em(0.15)}),
        ),
        ("text", base(json!({}))),
    ];
    for (i, name) in ["row-1", "row-2", "row-3", "row-4", "row-5", "row-6"].into_iter().enumerate() {
        out.push((name, row(i + 1)));
    }
    out
}

fn boxes(style: &Value, prefix: &str, main: &str, size: f64) -> Vec<(&'static str, Value)> {
    let round = |v: f64| pt((v * 100.).round() / 100.);
    let frame = |name: &str, top: Value, bottom: Value, extra: Value| {
        merge(
            json!({"id":format!("{prefix}-{name}"),"title":"","backgroundEnabled":false,"border":{"enabled":false},
            "padding":{"top":pt(0.),"right":pt(0.),"bottom":pt(0.),"left":pt(0.)},"stripe":{"enabled":false},
            "icon":{"kind":"none"},"marker":{"kind":"none"},"marginTop":top,"marginBottom":bottom,
            "snapToGrid":false,"keepTogether":true}),
            extra,
        )
    };
    let accent = or(&style["match"]["color"], json!({"hex":main,"model":"hex"}));
    vec![
        ("frame", frame("frame", or(&style["marginTop"], em(1.)), or(&style["marginBottom"], em(1.)), json!({}))),
        ("solution", frame("solution", em(0.5), em(0.8), json!({"body":{"fontSize":round(size*0.85)}}))),
        (
            "solution-list",
            frame(
                "solution-list",
                em(1.),
                em(0.8),
                json!({"keepTogether":false,"titleStyle":{"fontSize":round(size*1.15),"fontWeight":700},
                    "body":{"fontSize":round(size*0.9)}}),
            ),
        ),
        (
            "bank",
            frame(
                "bank",
                em(0.4),
                em(0.6),
                json!({"border":{"enabled":true,"color":accent,"width":pt(0.8)},"borderRadius":em(0.4),
                    "padding":{"top":em(0.35),"right":em(0.6),"bottom":em(0.35),"left":em(0.6)}}),
            ),
        ),
    ]
}

/// Colours of the drawn parts of an exercise style.
pub(crate) struct Inks {
    pub answer: Color,
    pub accent: Color,
    pub rule: Color,
    pub text: Option<Color>,
    pub area: Color,
    pub blocked: Option<Color>,
}
impl Inks {
    pub fn new(style: &Value, main: &str) -> Self {
        let read =
            |v: &Value, default: &str| Color::read(v, Color::from_hex(color(v, default)).unwrap_or(Color::BLACK));
        let own = |v: &Value| (!v.is_null()).then(|| Color::read(v, Color::BLACK));
        Self {
            answer: read(&style["answers"]["color"], "#d6246e"),
            accent: read(&style["match"]["color"], main),
            rule: read(&style["grid"]["rule"], "#8a8a8a"),
            area: read(&style["area"]["color"], "#b8b8b8"),
            text: own(&style["grid"]["color"]),
            blocked: own(&style["grid"]["blocked"]),
        }
    }
}

/// A length of a style in ems of the text, or `default` ems.
pub(crate) fn ems(v: &Value, size: f64, default: f64) -> f64 {
    dim(v, 72., size, default * size) / size
}
