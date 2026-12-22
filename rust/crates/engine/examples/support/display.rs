//! Legacy block projection for differential tests only.
use postext_engine::{Rect, comics::lettering::*};
use serde_json::{Value, json};

fn rect(r: Rect) -> Value {
    json!({"x":r.x,"y":r.y,"width":r.width,"height":r.height})
}
fn font(family: &str, face: LetterFace) -> String {
    let mut font = String::new();
    if face.italic {
        font.push_str("italic ")
    }
    if face.weight != 400 {
        font.push_str(&format!("{} ", face.weight));
    }
    font.push_str(&format!("{}px {}", face.size, family));
    font
}

pub(super) fn block(b: &LetterBlock) -> Value {
    let lines:Value=b.lines.iter().map(|l|{
        let mut line=json!({"text":l.text.as_ref(),"xOffset":l.offset,"baselineY":l.baseline,"width":l.width});
        if l.explicit{
            line["runs"]=l.runs.iter().map(|r|{
                let mut run=json!({"text":&l.text[r.bytes.clone()],"width":r.width,"fontString":font(&b.family,r.face)});
                if r.level&1!=0{run["rtl"]=true.into()}
                if r.stacked{run["stacked"]=true.into()}
                if r.shift!=0.{run["baselineShift"]=r.shift.into()}
                if let Some(x)=r.inset{run["inkOffset"]=x.into()}
                if let Some(s)=r.scale{run["inkScale"]=s.into()}
                match r.orientation{
                    Some(Orientation::Combined(_))=>run["tcy"]=true.into(),
                    Some(Orientation::Upright)=>run["orientation"]="upright".into(),
                    Some(Orientation::Sideways)=>run["orientation"]="sideways".into(),
                    None=>{}
                }
                run
            }).collect()
        }
        if !l.order.is_empty(){line["order"]=json!(&l.order);}
        line
    }).collect();
    let mut block = json!({"kind":"text","bbox":rect(b.bounds),"fontString":font(&b.family,b.face),
        "color":b.color.as_ref(),"lines":lines,"clip":false});
    if b.rtl {
        block["direction"] = "rtl".into()
    }
    if b.tracking != 0. {
        block["letterSpacingPx"] = b.tracking.into()
    }
    if let Some(region) = b.vertical {
        let name = match region {
            CjkRegion::Mainland => "mainland",
            CjkRegion::HongKong => "hongkong",
            CjkRegion::Japan => "japan",
            CjkRegion::Taiwan => "taiwan",
        };
        block["vertical"] =
            json!({"region":name,"uprightDigits":b.upright_digits,"centralBaselines":{(b.family.as_ref()):b.central}});
    }
    block
}

pub(super) fn project(set: &SetText) -> Value {
    let c = &set.choice;
    let lines: Value =
        c.lines.iter().map(|l| json!({"start":l.units.start,"end":l.units.end,"width":l.width})).collect();
    let ink: Value = set.ink.iter().copied().map(rect).collect();
    let mut item = json!({"block":block(&set.block),"vertical":set.block.vertical.is_some(),"lines":lines,
       "ink":ink,"inkBox":rect(set.ink_box),"em":set.block.face.size,"lineHeightPx":set.pitch,"aspect":c.aspect,
       "score":c.score,"wordCuts":c.word_cuts,"breakCost":c.break_cost});
    if !set.readings.is_empty() {
        item["rubies"] = set
            .readings
            .iter()
            .map(|r| {
                let mut v = block(&r.block);
                v["artifact"] = true.into();
                v
            })
            .collect()
    }
    item
}

// The OpenType visitor is outside the measurement. Check that the
// observed and unobserved products are identical, including ink, glyph
// placement and the correspondence with the original script.
pub(super) fn drawing(
    painter: &mut LetterPainter,
    faces: &mut postext_engine::Typesetter,
    text: &LetterText,
    set: &SetText,
    direct: &LetterPaint,
) -> postext_engine::Result<Value> {
    let mut blocks = vec![Vec::<Value>::new(); set.readings.len() + 1];
    let replay = painter.paint_with(faces, text, set, None, |d, raw| {
        let run = &d.run;
        let glyphs: Value = raw
            .iter()
            .map(|g| {
                json!({"gid":g.id,"cluster":g.cluster,"xAdvance":g.x_advance,
            "yAdvance":g.y_advance,"xOffset":g.x_offset,"yOffset":g.y_offset})
            })
            .collect();
        let col = run.color;
        let color = format!("#{:02x}{:02x}{:02x}", col.r, col.g, col.b);
        assert_eq!(col.a, 255);
        let index = d.reading.map_or(0, |i| i + 1);
        blocks[index].push(json!({"text":d.paint_text(),"transform":d.transform.0,"face":run.font.index(),
           "px":run.size,"color":color,"rtl":run.rtl(),"tracking":d.tracking,"upem":d.upem,"glyphs":glyphs}));
    })?;
    assert_eq!(&replay, direct);
    assert_eq!(direct.missing().count(), direct.glyphs().iter().filter(|g| g.id == 0).count());
    let placements: Value = direct
        .commands()
        .iter()
        .map(|d| {
            let positions: Value = direct.glyphs()[d.run.glyphs.clone()]
                .iter()
                .map(|g| {
                    json!([
                        g.id,
                        g.cluster,
                        g.cluster_end,
                        g.source_start,
                        g.source_end,
                        g.origin.x,
                        g.origin.y,
                        g.pen,
                        g.advance
                    ])
                })
                .collect();
            json!({"logical":d.text(),"line":d.line,"part":d.part,"reading":d.reading,"positions":positions})
        })
        .collect();
    Ok(json!({"commands":blocks,"placements":placements}))
}
