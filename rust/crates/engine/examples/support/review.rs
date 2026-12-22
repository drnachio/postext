//! Keep the plate and cross-axis controls intact, then probe movement
//! thresholds and source checks independently of picture projection.
use postext_engine::{Snapshot, SourceRange, quality::ContentChange};
use serde_json::{Value, json};

pub(super) fn cases() -> Vec<Value> {
    let mut cases = super::plates::cases();
    cases.extend(super::across::cases());
    let base = cases.iter().find(|r| r["key"] == "1-content-small").unwrap().clone();
    let raw = "::resource{id=\"ship\"}";
    let mut sample = |key: String, source: String, mut resource: Value, cols: u32, vertical: bool| {
        let mut v = base.clone();
        let config = &mut v["config"];
        if cols == 2 {
            config["page"]["width"]["value"] = 332.into();
            config["layout"]["layoutType"] = "double".into();
        }
        if vertical {
            config["layout"]["writingMode"] = "vertical-rl".into();
        }
        let start = source.find("Alba").unwrap();
        let changed = source.replacen("Alba", "La luz de la mañana en el puerto de Cádiz", 1);
        resource["id"] = "ship".into();
        v["key"] = format!("review-{key}").into();
        v["plates"] = false.into();
        v["resources"] = json!([resource]);
        v["markdown"] = source.into();
        v["changed"] = changed.into();
        v["start"] = start.into();
        v["from"] = "Alba".into();
        v["to"] = "La luz de la mañana en el puerto de Cádiz".into();
        cases.push(v);
    };
    let mut art = base["resources"][0].clone();
    art["placement"] = json!({"position":"here"});
    art["caption"] = "Costa.".into();
    for columns in [1, 2] {
        for position in ["here", "paragraph"] {
            let mut item = art.clone();
            item["placement"]["position"] = position.into();
            for n in [2, 6, 8, 10, 11, 12, 13, 14, 15, 16, 19, 24] {
                let intro = "Mar.\n\n".repeat(n);
                let body = format!("{intro}Alba.\n\n{raw}\n\nSur.");
                sample(format!("{columns}-{position}-{n}"), body, item.clone(), columns, false);
            }
        }
        for (kind, source) in [
            ("first", format!("{raw}\n\nAlba.")),
            ("page", format!("Alba.\n\n:::pagebreak\n\n{raw}\n\nSur.")),
            ("break", format!("Alba.\n\n:::columnbreak\n\n{raw}\n\nSur.")),
            ("repeat", format!("Alba.\n\n{raw}\n\nSur.\n\n{raw}")),
            ("heading", format!("Alba.\n\n## El puerto\n\n{raw}\n\nSur.")),
            ("empty", format!("Alba.\n\n{raw}")),
        ] {
            let mut item = art.clone();
            if kind == "empty" || kind == "repeat" {
                item["caption"] = "".into()
            }
            sample(format!("{columns}-{kind}"), source, item, columns, false);
        }
    }
    let mut video = art.clone();
    video["kind"] = "video".into();
    let poster = video.as_object_mut().unwrap().shift_remove("bitmap").unwrap();
    video["video"] = json!({"fileId":"reel.mp4","width":160,"height":90,"poster":poster});
    for (name, service, url) in [
        ("none", "file", ""),
        ("plain", "file", "https://example.org/ship.mp4"),
        ("blank", "file", "  "),
        ("local", "file", "ship.mp4"),
        ("space", "file", "http://example.org/a b"),
        ("padded", "file", " HTTPS://example.org/a "),
        ("youtube", "youtube", "https://www.youtube.com/watch?v=0123456789A"),
        ("short", "youtube", "youtu.be/a-b_c123456?t=17"),
        ("embed", "youtube", "youtube-nocookie.com/embed/0123456789A"),
        ("live", "youtube", "m.youtube.com/live/0123456789A"),
        ("escaped", "youtube", "youtube.com/watch?v=%30123456789A"),
        ("short-id", "youtube", "youtu.be/0123456789"),
        ("long-id", "youtube", "youtu.be/0123456789AB"),
        ("vimeo", "vimeo", "https://vimeo.com/123456/abcd1234"),
        ("player", "vimeo", "player.vimeo.com/video/123?h=bbccdd"),
        ("wrong", "youtube", "vimeo.com/123"),
        ("other", "vimeo", "youtu.be/0123456789A"),
        ("without", "vimeo", ""),
        ("invalid", "vimeo", "vimeo.com/film"),
        ("port", "youtube", "https://www.youtube.com:443/watch?v=0123456789A"),
    ] {
        let mut v = video.clone();
        v["video"]["source"] = service.into();
        v["video"]["url"] = url.into();
        sample(format!("video-{name}"), format!("Alba.\n\n{raw}\n\nSur."), v, 1, false);
    }
    video["video"].as_object_mut().unwrap().shift_remove("poster");
    for (kind, source) in [
        ("embed", format!("Alba.\n\n:::pagebreak\n\n{raw}")),
        ("cite", "Alba. Véase :ref{id=ship}.".to_string()),
        ("again", "Alba. Véase :ref{id=ship}.\n\nVéase :ref{id=ship}.".to_string()),
        ("both", format!("Alba. Véase :ref{{id=ship}}.\n\n:::pagebreak\n\n{raw}")),
        ("after", format!("Alba.\n\n{raw}\n\nVéase :ref{{id=ship}}.")),
        ("unicode", format!("Alba. 🌅\n\n{raw}")),
        ("unused", "Alba.".into()),
    ] {
        let mut v = video.clone();
        v["placement"] = json!({"position":"top"});
        sample(format!("source-{kind}"), source.clone(), v, 1, false);
        let mut u = art.clone();
        u["placement"] = json!({"rotate":"cw"});
        sample(format!("vertical-{kind}"), source, u, 1, true);
    }
    cases
}

fn notice(kind: &str, resource: Option<&str>, source: Option<SourceRange>, page: Option<usize>) -> Value {
    json!({"kind":kind,"resourceId":resource,"sourceStart":source.map(|s|s.start.utf16),
        "sourceEnd":source.map(|s|s.end.utf16),"pageIndex":page})
}

pub(super) fn project(view: &Snapshot) -> Value {
    let mut values = Vec::new();
    for change in view.content_notices() {
        let ContentChange::EmptyCaption { label } = change.change else { continue };
        let mut value = notice("emptyCaption", Some(&change.resource), Some(change.source), Some(change.page));
        value["label"] = label.into();
        values.push(value);
    }
    for d in view.diagnostics() {
        if matches!(
            d.code,
            "resourceMoved" | "rotateIgnoredVertical" | "videoWithoutUrl" | "videoUrlInvalid" | "videoWithoutPoster"
        ) {
            values.push(notice(d.code, None, d.source, d.page));
        }
    }
    values.into()
}
