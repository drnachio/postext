//! Compare complete halves, joins and physical placements with the public API.
use super::{BTreeMap, Picture, Rect, Result, Script, Sheet, Value, View, frame, json, samples, show};
use postext_engine::{
    Point, Transform,
    comics::{Kind, Side, SpreadLayout},
};

pub(super) struct Bench<'a> {
    pub scripts: &'a [(usize, &'a Script)],
    pub pictures: &'a BTreeMap<String, Picture>,
    pub rec: &'a mut super::super::Recorder,
    pub count: usize,
}

fn half(sheet: &Sheet, start: usize, index: usize) -> Value {
    let mut record = show(sheet, start, index, true);
    let obj = record.as_object_mut().unwrap();
    obj.remove("spread");
    obj.remove("leaf");
    let side = if sheet.side == Some(Side::Left) { "left" } else { "right" };
    obj.get_mut("comic").unwrap()["spread"] = side.into();
    obj.insert("continues".into(), sheet.panels.iter().map(|p| Value::Bool(sheet.continues(p))).collect());
    record
}

impl Bench<'_> {
    pub(super) fn spreads(self, views: &[View], all: bool) -> Result<Value> {
        let jobs = views
            .iter()
            .map(|view| {
                let mut l = view.paper;
                l.mirror = true;
                let mut r = l;
                r.mirror = false;
                r.trim = r.trim.translate(Point::new(7.25, 2.25));
                r.bleed = r.bleed.translate(Point::new(7.25, 2.25));
                r.content = r.content.translate(Point::new(3.75, 1.25));
                let locale = view.settings["locale"].as_str().unwrap();
                let page = |p| super::FrameLayout::page(&view.settings, locale, view.strip.dpi, p);
                SpreadLayout::new(page(l)?, &page(r)?, l.trim.width + 2. * l.trim.x)
            })
            .collect::<Result<Vec<_>>>()?;
        let scripts: Vec<_> = self
            .scripts
            .iter()
            .enumerate()
            .filter(|(_, (_, s))| if all { s.kind == Kind::Page } else { s.is_spread() })
            .collect();
        let pages = samples(self.rec, self.count, "spread", || {
            jobs.iter()
                .map(|job| {
                    scripts
                        .iter()
                        .map(|&(i, (_, s))| job.layout(s, i, |id| self.pictures.get(id).cloned()))
                        .collect::<Result<Vec<_>>>()
                })
                .collect::<Result<Vec<_>>>()
        })?;
        let joined = samples(self.rec, self.count, "join", || {
            Ok(pages.iter().map(|pair| pair.iter().map(|s| s.joined()).collect::<Vec<_>>()).collect::<Vec<_>>())
        })?;
        Ok(pages
            .iter()
            .zip(&joined)
            .zip(views)
            .map(|((pages, joined), view)| {
                pages
                    .iter()
                    .zip(joined)
                    .zip(&scripts)
                    .map(|((pair, union), &(_, (base, _)))| {
                        let start = base + view.offset;
                        let mut comic = show(union, start, view.index, false)["comic"].take();
                        comic["frames"] = pair.legacy_frames().iter().map(|p| frame(p, start)).collect();
                        json!({"halves":[half(&pair.left,start,view.index),half(&pair.right,start,view.index+1)],
                       "partner":pair.left.is_partner(start,&pair.right,start),"joined":comic})
                    })
                    .collect::<Value>()
            })
            .collect())
    }

    pub(super) fn transfers(self, view: &View) -> Result<Value> {
        let mut layout = view.strip.clone();
        let local = Rect::new(0., 0., 374.5, 102.25);
        layout.frame = local;
        layout.bleed = local;
        layout.trim = local;
        let sources = self
            .scripts
            .iter()
            .enumerate()
            .filter(|(_, (_, s))| s.kind == Kind::Strip)
            .map(|(i, (base, s))| Ok((*base, layout.layout(s, i, |id| self.pictures.get(id).cloned())?)))
            .collect::<Result<Vec<_>>>()?;
        let slot = Rect::new(22.25, 13.375, local.width, local.height);
        let flows =
            [Transform::IDENTITY, Transform([-1., 0., 0., 1., 510.25, 0.]), Transform([0., 1., -1., 0., 510.25, 1.75])];
        let placed = samples(self.rec, self.count, "translate", || {
            Ok(sources.iter().map(|(_, local)| flows.map(|t| local.clone().placed(slot, t))).collect::<Vec<_>>())
        })?;
        Ok(placed
            .iter()
            .zip(&sources)
            .map(|(group, (start, _))| {
                group.iter().map(|sheet| show(sheet, *start, 6, false)["comic"].take()).collect::<Value>()
            })
            .collect())
    }
}

use postext_engine::comics::{BorderStyle, PanelBox, PanelSvg, PlacedPicture, SvgImage, SvgTarget};

fn svg(i: usize, start: usize, p: &PanelBox) -> Result<[String; 3]> {
    let get = |a: &PlacedPicture| SvgImage::new(format!("art/{}?view=1&page=2", a.picture.file));
    let clip = format!("clip-{i}");
    let other = format!("x-{i}");
    let common = PanelSvg { label: p.alt.as_deref(), ..PanelSvg::new(&clip) };
    let inline = PanelSvg { class: Some("panel"), ..common };
    let standalone = PanelSvg { target: SvgTarget::Standalone { width: Some(350.) }, ..common };
    let base = PanelSvg {
        target: SvgTarget::Standalone { width: None },
        border: false,
        overlay: false,
        ..PanelSvg::new(&other)
    };
    Ok([
        p.svg(start, inline, |a| Some(get(a)))?,
        p.svg(start, standalone, |a| Some(SvgImage { opacity: Some(0.75), ..get(a) }))?,
        p.svg(start, base, |_| None)?,
    ])
}

impl Bench<'_> {
    pub(super) fn outlines(self, views: &mut [View], rough: bool) -> Result<Value> {
        let mut panels = Vec::new();
        for view in views {
            for (fence, (base, script)) in self.scripts.iter().enumerate() {
                let page = view.place(script, fence, self.pictures)?;
                for mut panel in page.panels {
                    if rough {
                        let i = panels.len() % 3;
                        if i == 0 {
                            panel.id = Some("桟橋🌘".into());
                        }
                        panel.border_style = BorderStyle::Rough;
                        panel.border_width = [0.35, 1.75, 4.5][i];
                    }
                    panels.push((base + view.offset, panel));
                }
            }
        }
        if rough {
            let points = samples(self.rec, self.count, "strokes", || {
                panels.iter().map(|(start, p)| p.rough_border(*start)).collect::<Result<Vec<_>>>()
            })?;
            let points: Value =
                points.into_iter().map(|vertices| vertices.into_iter().map(super::point).collect::<Value>()).collect();
            let paths = panels.iter().map(|(start, p)| p.border_data(*start)).collect::<Result<Vec<_>>>()?;
            Ok(json!({"points":points,"paths":paths}))
        } else {
            let outlines = samples(self.rec, self.count, "outlines", || {
                panels.iter().map(|(start, p)| Ok((p.path_data(), p.border_data(*start)?))).collect::<Result<Vec<_>>>()
            })?;
            let svg = samples(self.rec, self.count, "svg", || {
                panels.iter().enumerate().map(|(i, (start, p))| svg(i, *start, p)).collect::<Result<Vec<_>>>()
            })?;
            let outlines: Value =
                outlines.into_iter().map(|(shape, border)| json!({"shape":shape,"border":border})).collect();
            Ok(json!({"outlines":outlines,"svg":svg}))
        }
    }
}
