//! Optional reading and drawing metadata for one composed page.
//! Indexes point into the same revision's existing page projections.
use super::{block, color, line, rect, source};
use postext_engine::{
    Error, Page, Result, Snapshot,
    config::ContentInConfig,
    vdt::{DecorationSource, PartContent, PartElement, RunningElement, RunningKind, RunningOwner, SectionContent},
};
use serde_json::{Value, json};

pub(crate) fn findings(items: &[ContentInConfig]) -> Value {
    Value::Array(items.iter().map(ContentInConfig::exchange).collect())
}

fn elements(items: &[PartElement]) -> Value {
    Value::Array(
        items
            .iter()
            .map(|item| {
                let mut value = match &item.content {
                    PartContent::Text { lines, leader, cut, .. } => json!({
                        "kind":"text","lines":[lines.start,lines.end],"truncated":cut.is_some(),
                        "leader":leader.as_ref().map(|l| json!({"at":l.at,"text":&*l.text})),
                    }),
                    PartContent::Box(ink) => json!({"kind":"box","color":color(*ink)}),
                    PartContent::Rule(ink) => json!({"kind":"rule","color":color(*ink)}),
                    PartContent::Image(image) => json!({"kind":"image","resource":&*image.id}),
                    _ => json!({"kind":"other"}),
                };
                value["id"] = json!(item.id.as_deref());
                value["bounds"] = rect(item.bounds);
                value
            })
            .collect(),
    )
}

fn reading(content: &SectionContent) -> Value {
    let (mut value, text) = match content {
        SectionContent::Heading(level, text) => (json!({"kind":"heading","level":level}), text),
        SectionContent::Paragraph(text) => (json!({"kind":"paragraph"}), text),
        SectionContent::Figure(alt) => return json!({"kind":"figure","alt":&**alt}),
        _ => return json!({"kind":"other"}),
    };
    value["text"] = json!(&*text.value);
    value["spans"] = Value::Array(
        text.spans
            .iter()
            .map(|span| {
                json!({
                    "start":span.range.start,"end":span.range.end,"bold":span.marks.bold,"italic":span.marks.italic,
                    "underline":span.marks.underline,"strike":span.marks.strike,"link":span.hyperlink(),
                })
            })
            .collect(),
    );
    value
}

fn running(item: &RunningElement) -> Value {
    let kind = match item.kind {
        RunningKind::Text => "text",
        RunningKind::Image => "image",
        RunningKind::Box => "box",
        RunningKind::Rule => "rule",
        RunningKind::Drawing => "path",
    };
    let (slot, id) = match &item.source {
        DecorationSource::Header(id) => ("header", id.as_deref()),
        DecorationSource::Footer(id) => ("footer", id.as_deref()),
        DecorationSource::Template { id, .. } => ("decoration", id.as_deref()),
        _ => ("other", None),
    };
    let owner = match &item.owner {
        RunningOwner::Heading(index) => json!({"kind":"heading","index":index}),
        RunningOwner::Template(path) => json!({"kind":"template","path":&**path}),
        RunningOwner::Document => json!({"kind":"document"}),
    };
    let panel = item.panel.as_ref().map(|p| {
        json!({
            "fill":color(p.fill),"stroke":color(p.stroke),"border":p.border,"radius":p.radius,
        })
    });
    json!({
        "id":id,"kind":kind,"slot":slot,"owner":owner,"ordinal":item.ordinal,"path":item.config_path(),
        "bounds":rect(item.bounds),"clip":item.clip,"panel":panel,
        "decorations":[item.decorations.start,item.decorations.end],
        "content":item.content.as_deref().map(reading),
    })
}

pub(super) fn project(view: &Snapshot, page: &Page, glyphs: bool) -> Result<Value> {
    let section = page.section.as_ref().map(|s| {
        json!({
            "block":block(s.block),"source":view.source(s.block).map(source),
            "style":&*s.style,"index":s.index,"level":s.level,"untilHeading":s.until_heading,
        })
    });
    let part = page.part.as_ref().map(|p| {
        let palette: Value = p.palette.iter().map(|(k, v)| (k.to_string(), json!(&**v))).collect();
        json!({
            "block":block(p.block),"source":view.source(p.block).map(source),"opening":p.opening,
            "number":&*p.number,"title":&*p.title,"titleSource":view.part_title_source(page.index).map(source),
            "palette":palette,"style":p.style.as_deref(),
        })
    });
    let band = page.part_band.as_ref().map(|b| {
        json!({
            "fragment":b.fragment,"text":&*b.text.value,"elements":elements(&b.elements),
        })
    });
    let mut contents = Vec::new();
    let mut hidden = Vec::new();
    for (i, f) in page.fragments.iter().enumerate() {
        if f.hidden {
            let b = view.block(f.block).ok_or(Error::InvalidPosition)?;
            hidden.push(json!({"fragment":i,"block":block(f.block),"title":&*b.text.value,
                "source":view.fragment_source(f).map(source)}));
        }
        if let Some(design) = f.contents_design() {
            let lines = design.lines.iter().map(|row| line(view, Some(f), row, glyphs)).collect::<Vec<_>>();
            contents.push(json!({"fragment":i,"elements":elements(&design.elements),"lines":lines}));
        }
    }
    let mut design = json!({
        "revision":view.revision(),"page":page.index,"section":section,"hidden":hidden,
        "role":view.design_role(page.index).ok_or(Error::InvalidPosition)?.as_str(),
        "part":part,"partBand":band,"contents":contents,
        "running":page.running.iter().map(running).collect::<Vec<_>>(),
    });
    if let Some(plate) = view.plate(page.index) {
        let f = plate.fragment;
        let fragment = page.fragments.iter().position(|v| std::ptr::eq(v, f)).ok_or(Error::InvalidPosition)?;
        let band = f.caption_background.as_deref().map(|&(b, c)| json!({"bounds":rect(b),"color":color(c)}));
        design["plate"] = json!({
            "area":plate.area.as_str(),"fragment":fragment,"frame":rect(f.bounds),
            "image":super::image(plate.image),"scale":plate.scale,"band":band,
        });
    }
    Ok(design)
}
