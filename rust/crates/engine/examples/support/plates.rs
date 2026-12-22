//! Full-page picture placement with the same direct and host inputs.
use postext_engine::{
    Rect, Snapshot,
    vdt::{Decoration, LineRole, Object},
};
use serde_json::{Value, json};

fn mark(id: &str, pages: &str) -> Value {
    json!({"id":id,"kind":"text","content":format!("{id} {{pageNumber}}"),"pages":pages,"fontFamily":"Lora",
           "fontSize":{"value":8,"unit":"pt"},"placement":{"anchor":{"to":"container","edge":"top-left"}}})
}

pub(super) fn cases() -> Vec<Value> {
    let source: Value = serde_json::from_str(include_str!("../../../../migration/composed/reflow.json")).unwrap();
    let mut cases = Vec::new();
    let get = |key: &str| source["text"][key].as_str().unwrap();
    let (a, b) = (get("old"), get("new"));
    let unit = [get("port"), get("dawn"), get("sun")].join("\n\n");
    for columns in [1, 2] {
        for area in ["content", "trim", "bleed"] {
            for kind in [
                "middle",
                "move",
                "after-break",
                "adjacent",
                "video",
                "left",
                "right",
                "poster",
                "plain",
                "paper",
                "small",
                "wide",
                "tall",
                "large",
                "svg",
                "cropped",
                "resolution",
                "caption",
                "note",
                "bar",
                "above",
                "inherited",
                "disabled",
                "inline",
                "turn",
                "mirror",
                "rtl",
                "start",
                "end",
                "pair",
                "repeat",
                "reference",
                "footnote",
                "vertical",
            ] {
                let key = format!("{columns}-{area}-{kind}");
                let mut config = source["config"].clone();
                let page = &mut config["page"];
                page["width"]["value"] = json!(if columns == 1 { 176 } else { 332 });
                page["height"]["value"] = json!(224);
                if area == "bleed" && kind != "wide" {
                    page["cutLines"] = json!({"enabled":true,"bleed":{"value":3,"unit":"mm"}});
                }
                if kind == "mirror" {
                    page["margins"]["mirror"] = true.into();
                    page["margins"]["left"]["value"] = json!(24);
                    page["margins"]["right"]["value"] = json!(8);
                }
                if kind == "rtl" {
                    config["direction"] = "rtl".into();
                }
                if kind == "vertical" {
                    config["layout"]["writingMode"] = "vertical-rl".into();
                }
                if columns == 2 {
                    config["layout"]["layoutType"] = "double".into();
                }
                config["header"] = json!({"elements":[mark("H","all"),mark("P","plate")]});
                config["captionStyle"] = json!({"fontFamily":"Lora","fontSize":{"value":9,"unit":"pt"},
                "gap":{"value":3,"unit":"pt"},"lineHeight":{"value":12,"unit":"pt"},
                "note":{"fontSize":{"value":8,"unit":"pt"},"lineHeight":{"value":10,"unit":"pt"},"gap":{"value":2,"unit":"pt"}}});
                if kind == "bar" {
                    config["captionStyle"]["backgroundEnabled"] = true.into();
                    config["captionStyle"]["padding"] = json!({"value":3,"unit":"pt"});
                    config["captionStyle"]["background"] = json!({"model":"hex","hex":"#eeddcc"});
                }
                if kind == "above" {
                    config["captionStyle"]["position"] = "above".into();
                }
                let (w, h) = match kind {
                    "wide" | "note" | "above" | "bar" | "cropped" => (400, 100),
                    "tall" | "svg" => (140, 600),
                    "large" => (2400, 3000),
                    _ => (64, 84),
                };
                let mut value = json!(area);
                if area == "content" && kind == "small" {
                    value = true.into();
                }
                let mut placement = json!({"plate":value});
                if matches!(kind, "inherited" | "disabled") {
                    config["resourceTypes"] = json!([{"id":"art","name":"Imagen","numberingTemplate":"{n}",
                   "resetOn":"never","counterFormat":"decimal","defaultPlacement":placement}]);
                    placement = if kind == "disabled" { json!({"plate":false}) } else { json!({}) };
                }
                if kind == "inline" {
                    placement["position"] = "here".into();
                }
                if kind == "left" || kind == "right" {
                    placement["align"] = kind.into();
                }
                if kind == "plain" {
                    config["resourceTypes"] =
                        json!([{"id":"art","name":"Imagen","numberingTemplate":"","captionPrefix":""}]);
                }
                if kind == "paper" {
                    config["page"]["backgroundColor"] = json!({"model":"hex","hex":"#e6f4f3"});
                }
                if kind == "turn" {
                    placement["rotate"] = "cw".into();
                    placement["width"] = json!(0.5);
                }
                let mut ship = json!({"id":"ship","kind":"bitmap","createdAt":0,"updatedAt":0,"altText":"Velero",
                "typeId":if matches!(kind,"inherited"|"disabled"){"art"}else{"figure"},
                "bitmap":{"fileId":"ship.png","format":"png","width":w,"height":h},"placement":placement});
                if kind == "plain" {
                    ship["typeId"] = "art".into();
                }
                if matches!(kind, "video" | "poster") {
                    let poster = ship.as_object_mut().unwrap().shift_remove("bitmap").unwrap();
                    ship["kind"] = "video".into();
                    ship["video"] = json!({"fileId":"reel.mp4","width":160,"height":90});
                    if kind == "poster" {
                        ship["video"]["poster"] = poster;
                    }
                }
                if kind == "svg" {
                    ship.as_object_mut().unwrap().shift_remove("bitmap");
                    ship["kind"] = "svg".into();
                    ship["svg"] = json!({"fileId":"ship.svg","width":w,"height":h});
                }
                if kind == "resolution" {
                    ship["bitmap"]["resolution"] = json!(300);
                }
                if kind == "cropped" {
                    ship["crop"] = json!({"x":0.1,"y":0.15,"width":0.6,"height":0.8});
                }
                if matches!(kind, "caption" | "note" | "bar" | "above") {
                    ship["caption"] = "Costa.".into();
                }
                if matches!(kind, "note" | "bar") {
                    ship["note"] = "Archivo.".into();
                }
                let mut resources = vec![ship];
                let embed = "::resource{id=\"ship\"}";
                let before = format!("{unit}\n\n{a}");
                let after = &unit;
                let mut raw = match kind {
                    "middle" => format!("{before}\n\n{embed}\n\n{}", (after.to_owned() + "\n\n").repeat(8)),
                    "move" => format!(
                        "{}Sur.\n\nSol.\n\nMar.\n\n{a}\n\n{embed}\n\n{}",
                        (after.to_owned() + "\n\n").repeat(3 * columns - 1),
                        (after.to_owned() + "\n\n").repeat(4)
                    ),
                    "after-break" => format!("{before}\n\n:::pagebreak\n\n{embed}\n\n{after}"),
                    "adjacent" => {
                        let mut small = resources[0].clone();
                        small["id"] = "near".into();
                        small["placement"] = json!({"position":"top"});
                        small["bitmap"]["height"] = json!(12);
                        resources.insert(0, small);
                        format!(
                            "{before}\n\n::resource{{id=\"near\"}}\n\n{embed}\n\n{}",
                            (after.to_owned() + "\n\n").repeat(5)
                        )
                    }
                    "start" => format!("{embed}\n\n{before}\n\n{after}"),
                    "end" => format!("{before}\n\n{embed}"),
                    "pair" => {
                        let mut mate = resources[0].clone();
                        mate["id"] = "pier".into();
                        resources.push(mate);
                        format!("{before}\n\n{embed}\n\n::resource{{id=\"pier\"}}\n\n{after}")
                    }
                    "repeat" => format!("{before}\n\nVéase :ref{{id=ship}}.\n\n{after}\n\nVéase :ref{{id=ship}}."),
                    "reference" => format!("{before}\n\nVéase :ref{{id=ship}}.\n\n{after}"),
                    "footnote" => format!("{before}[^1]\n\n{embed}\n\n{after}\n\n[^1]: En la costa."),
                    _ => format!("{before}\n\n{embed}\n\n{after}"),
                };
                let start = raw.find(a).unwrap();
                let markdown = raw.clone();
                raw.replace_range(start..start + a.len(), b);
                cases.push(json!({"key":key,"markdown":markdown,"changed":raw,"start":start,"from":a,"to":b,
                              "config":config,"resources":resources,"plates":true}));
            }
        }
    }
    cases
}

fn units(n: f64) -> i64 {
    (n * 1e5).round() as i64
}
fn rect(r: Rect) -> [i64; 4] {
    [r.x, r.y, r.width, r.height].map(units)
}

pub(super) fn project(view: &Snapshot) -> Value {
    let mut pages = vec![];
    let mut plates = vec![];
    for page in view.pages() {
        let running = page
            .decorations
            .iter()
            .filter_map(|d| match d {
                Decoration::Text(l) => Some(l.text()),
                _ => None,
            })
            .collect::<Vec<_>>();
        let role = view.design_role(page.index).unwrap().as_str();
        let plate = view.plate(page.index);
        let edge = plate.filter(|p| p.area != postext_engine::PlateArea::Content).map(|p| p.area.as_str());
        pages.push(json!([role, &*page.label, rect(page.content), running, edge]));
        for f in page.fragments.iter() {
            let Some(Object::Image(img)) = f.object.as_deref() else { continue };
            let lines = f
                .lines
                .iter()
                .map(|l| {
                    let what = if matches!(l.role, LineRole::ResourceNote) { "note" } else { "caption" };
                    let baseline = f.transform.apply(postext_engine::Point::new(l.bounds.x, l.baseline()));
                    json!([what, l.text(), rect(f.transform.bounds(l.bounds)), units(baseline.y)])
                })
                .collect::<Vec<_>>();
            let bar = f
                .caption_background
                .as_deref()
                .map(|&(r, c)| json!([rect(f.transform.bounds(r)), format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)]));
            let ppi = img.intrinsic.and_then(|(w, h)| {
                let resource = view.document().resource(&img.id)?;
                let crop = img.crop.unwrap_or(Rect::new(0., 0., 1., 1.));
                resource.metadata()["bitmap"].is_object().then(|| {
                    [
                        units(f64::from(w) * crop.width * view.styles().page.dpi / img.bounds.width),
                        units(f64::from(h) * crop.height * view.styles().page.dpi / img.bounds.height),
                    ]
                })
            });
            let scale = plate.filter(|p| std::ptr::eq(p.fragment, f)).map(|p| units(p.scale));
            plates.push(json!({"page":page.index,"id":&*img.id,"float":f.floating,"frame":rect(f.page_bounds()),
                "body":rect(f.transform.bounds(img.bounds)),"crop":img.crop.map(rect),"lines":lines,"bar":bar,"scale":scale,
                "ppi":ppi,"alt":&*img.alt}));
        }
    }
    json!({"sheets":pages,"pictures":plates})
}
