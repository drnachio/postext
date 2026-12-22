//! Project native frames to the public 1.x chapter transcript.
#[path = "comic_sheets.rs"]
mod sheets;
use super::{input_rect, number, point, rect, samples};
use postext_engine::{
    Document, Rect, Result,
    comics::{
        Axis, BorderStyle, Direction, FrameLayout, PanelBox, Paper, Picture, PictureKind, PlacedPicture, Script, Sheet,
    },
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn picture(p: &PlacedPicture) -> Value {
    let b = &p.placement;
    let r = &p.picture;
    let kind = if r.kind == PictureKind::Bitmap { "bitmap" } else { "svg" };
    let mut result = json!({"kind":kind,"resourceId":r.id.as_ref(),"fileId":r.file.as_ref(),
        "box":rect(b.bounds),"source":rect(b.source),"mirrored":b.mirrored,"letterbox":b.letterbox});
    if let Some(format) = &r.format {
        result["format"] = format.as_ref().into();
    }
    if let Some(file) = &r.pdf {
        result["pdfFileId"] = file.as_ref().into();
    }
    result
}

fn polygon(p: &PanelBox) -> Value {
    p.polygon.iter().copied().map(point).collect()
}

fn panel(p: &PanelBox, start: usize) -> Value {
    let style = match p.border_style {
        BorderStyle::None => "none",
        BorderStyle::Solid => "solid",
        BorderStyle::Rough => "rough",
    };
    let mut result = json!({"index":p.index,"frameId":p.frame_id.as_ref(),
        "sourceStart":start+p.source.start,"sourceEnd":start+p.source.end,"polygon":polygon(p),"bbox":rect(p.bounds),
        "radius":p.radius,"border":{"width":p.border_width,"color":p.border_color.as_ref(),"style":style}});
    for (key, s) in [("id", &p.id), ("background", &p.background), ("altText", &p.alt)] {
        if let Some(s) = s {
            result[key] = s.as_ref().into();
        }
    }
    if let Some(a) = &p.art {
        result["art"] = picture(a);
    }
    if let Some(a) = &p.overlay {
        result["pop"] = picture(a);
    }
    result
}
fn frame(p: &PanelBox, start: usize) -> Value {
    let mut result = json!({"id":p.frame_id.as_ref(),"name":p.name.as_ref(),"rect":rect(p.bounds),"rotate":0,
        "layer":p.layer(),"scale":1,"overflowPx":0,"blockIds":[],"configPath":"",
        "sourceStart":start+p.source.start,"sourceEnd":start+p.source.end,"panel":p.index});
    if p.needs_polygon() {
        result["polygon"] = polygon(p);
    }
    if let Some(style) = &p.box_style {
        result["styleId"] = style.as_ref().into();
    }
    result
}

fn show(sheet: &Sheet, start: usize, page: usize, spread: bool) -> Value {
    let splitters: Vec<_> = sheet
        .dividers
        .iter()
        .map(|l| {
            let axis = if l.axis == Axis::Rows { "rows" } else { "columns" };
            json!({"path":l.path,"boundary":l.boundary,"axis":axis,
            "a":point(l.segment[0]),"b":point(l.segment[1]),"gutter":l.gutter,"parent":rect(l.parent),
            "startPercent":l.percentages[0],"endPercent":l.percentages[1],"min":l.limits[0],"max":l.limits[1],
            "sourceStart":start+sheet.split.start,"sourceEnd":start+sheet.split.end})
        })
        .collect();
    let warnings: Vec<_> = sheet
        .warnings
        .iter()
        .map(|w| {
            json!({"kind":"comicPanelLetterbox","resourceId":w.resource.as_ref(),
        "panel":w.panel,"sourceStart":start+w.source.start,"sourceEnd":start+w.source.end,"pageIndex":page})
        })
        .collect();
    let direction = if sheet.direction == Direction::Ltr { "ltr" } else { "rtl" };
    let mut output = json!({"comic":{"sourceStart":start,"sourceEnd":start+sheet.length,"direction":direction,"id":sheet.id(),
        "frame":rect(sheet.frame),"panels":sheet.panels.iter().map(|p|panel(p,start)).collect::<Vec<_>>(),
        "frames":sheet.panels.iter().map(|p|frame(p,start)).collect::<Vec<_>>(),
        "splitters":splitters,"balloons":[]},"warnings":warnings,"spread":spread});
    if let Some(l) = sheet.leaf {
        output["comic"]["leaf"] = rect(l.bounds);
        output["leaf"] = json!({"box":rect(l.bounds),"content":rect(l.content),"dpi":l.dpi});
    }
    output
}

struct View {
    page: FrameLayout,
    strip: FrameLayout,
    index: usize,
    offset: usize,
    content: Rect,
    paper: Paper,
    settings: Value,
}

impl View {
    fn new(input: &Value, given: &Value) -> Result<Self> {
        let mut settings = given.clone();
        settings["layout"] = json!({"writingMode":given["writingMode"]});
        if let Some(leaf) = input.get("viewerLeaf") {
            settings["comics"]["viewerLeaf"] = leaf.clone();
        }
        let locale = given["locale"].as_str().unwrap();
        let dpi = number(&input["dpi"]);
        let content = input_rect(&input["contentBox"]);
        let paper = Paper {
            trim: input_rect(&input["trimBox"]),
            bleed: input_rect(&input["bleedBox"]),
            content,
            mirror: input["mirrorMargins"] == true,
        };
        Ok(Self {
            page: FrameLayout::page(&settings, locale, dpi, paper)?,
            strip: FrameLayout::fixed(&settings, locale, dpi, Paper::slot(content))?,
            content,
            paper,
            settings,
            index: input["index"].as_u64().unwrap() as usize,
            offset: input["sourceOffset"].as_u64().unwrap() as usize,
        })
    }
    fn place(&mut self, s: &Script, fence: usize, pictures: &BTreeMap<String, Picture>) -> Result<Sheet> {
        let layout = if let Some(strip) = s.strip() {
            let dpi = self.strip.dpi;
            let width = strip.width(self.content.width, dpi)?;
            let height = strip.extent(&s.split.tree, width, dpi, false, self.content.height)?;
            let b = Rect { width, height, ..self.content };
            self.strip.frame = b;
            self.strip.bleed = b;
            self.strip.trim = b;
            &self.strip
        } else {
            &self.page
        };
        layout.layout(s, fence, |key| pictures.get(key).cloned())
    }
}

pub(super) fn plates(v: &Value, rec: &mut super::Recorder, count: usize, suite: &str) -> Result<Value> {
    let doc = Document::markdown(v["text"].as_str().unwrap());
    let chapter = doc.parse(0)?;
    let scripts: Vec<_> = chapter.comics().map(|(index, c)| (chapter.range(index).unwrap().start.utf16, c)).collect();
    let pictures = v["resources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| {
            let p = Picture::read(v).unwrap();
            (p.id.to_string(), p)
        })
        .collect();
    let mut views =
        v["views"].as_array().unwrap().iter().map(|q| View::new(q, &v["settings"])).collect::<Result<Vec<_>>>()?;
    let bench = sheets::Bench { scripts: &scripts, pictures: &pictures, rec, count };
    match suite {
        "--spreads" => return bench.spreads(&views, v["key"].as_str().unwrap().starts_with("drawing/")),
        "--transfers" => return bench.transfers(&views[0]),
        "--outlines" | "--strokes" => return bench.outlines(&mut views, suite == "--strokes"),
        "" | "--plates" => {}
        _ => return Err(postext_engine::Error::Layout("unknown sheet suite".into())),
    }
    let placed = samples(rec, count, "frames", || {
        views
            .iter_mut()
            .map(|view| {
                scripts.iter().enumerate().map(|(i, (_, s))| view.place(s, i, &pictures)).collect::<Result<Vec<_>>>()
            })
            .collect::<Result<Vec<_>>>()
    })?;
    Ok(placed
        .iter()
        .zip(views)
        .map(|(pages, view)| {
            pages
                .iter()
                .zip(&scripts)
                .map(|(sheet, (base, s))| show(sheet, base + view.offset, view.index, s.is_spread()))
                .collect::<Value>()
        })
        .collect())
}
