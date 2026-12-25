//! Frames whose story holds pictures, boxes and groups of columns.
use postext_engine::{CONFIG_VERSION, Chapter, Engine, FontDescriptor, OpenOptions, Snapshot, Transform, vdt::Object};
use serde_json::{Value, json};

const TEXT: &str = "The river comes down from the hills and turns past the old mill before it reaches the town. ";

fn px(v: u32) -> Value {
    json!({"value":v,"unit":"px"})
}

fn compose(markdown: &str, mut config: Value) -> Snapshot {
    let mut engine = Engine::new();
    let font = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
    for weight in [400, 700] {
        engine.register_font(FontDescriptor::new("EB Garamond").style(weight, false), font.to_vec()).unwrap();
    }
    config["page"] = json!({"width":px(1000),"height":px(1400),"margins":{"top":px(60),"bottom":px(60),"left":px(60),"right":px(60)}});
    config["layout"] = json!({"layoutType":"single"});
    config["header"] = json!({"elements":[]});
    config["footer"] = json!({"elements":[]});
    config["bodyText"] = json!({"fontFamily":"EB Garamond","fontSize":px(32),"lineHeight":px(42),"firstLineIndent":px(0),"hyphenation":{"enabled":false}});
    let resources = json!([{"id":"pic","typeId":"figure","kind":"svg","svg":{"fileId":"pic","intrinsicWidth":400,"intrinsicHeight":300}}]);
    let manifest = json!({"id":"mixed","name":"Mixed","version":2,"locale":"en","configVersion":CONFIG_VERSION,
        "chapters":[{"file":"a.md","title":"A"}],"config":config,"resources":resources});
    let chapter = Chapter::new("a.md", "A", markdown);
    let doc = OpenOptions::default().from_parts(manifest, vec![chapter], Default::default()).unwrap();
    engine.compose(&doc).unwrap()
}

fn frame(name: &str, y: u32, height: u32) -> Value {
    json!({"name":name,"width":px(800),"height":px(height),"fit":{"minScale":0.5,"imageMinScale":0.8},
        "placement":{"anchor":{"to":"container","edge":"top-left"},"offset":{"x":px(20),"y":px(y)}}})
}

fn sheet(story: &str, frames: Value, extra: Value) -> Snapshot {
    let mut config = json!({"pageTemplates":[{"id":"p","frames":frames}]});
    for (key, value) in extra.as_object().unwrap() {
        config[key] = value.clone();
    }
    compose(&format!("::::page{{template=p}}\n:::frame{{slot=body}}\n{story}\n:::\n::::"), config)
}

#[test]
fn the_pictures_of_a_story_get_smaller_before_its_text() {
    let story = format!("{}\n\n::resource{{id=\"pic\"}}\n\n{0}", TEXT.repeat(2));
    let width = |book: &Snapshot| {
        let object = |f: &postext_engine::Fragment| match f.object.as_deref() {
            Some(Object::Image(i)) => Some(i.bounds.width),
            Some(Object::Vector { bounds, .. }) => Some(bounds.width),
            _ => None,
        };
        book.page(0).unwrap().fragments.iter().find_map(object).unwrap()
    };
    let scale = |book: &Snapshot| book.page(0).unwrap().composed.as_ref().unwrap().frames[0].scale;
    let whole = sheet(&story, json!([frame("body", 20, 1200)]), json!({}));
    assert_eq!(scale(&whole), 1.);
    let used: f64 = whole.page(0).unwrap().fragments.iter().map(|f| f.bounds.bottom()).fold(0., f64::max) - 80.;
    let tight = sheet(&story, json!([frame("body", 20, used as u32 - 60)]), json!({}));
    assert_eq!(scale(&tight), 1.);
    assert!(width(&tight) < width(&whole));
    let short = sheet(&story, json!([frame("body", 20, used as u32 - 260)]), json!({}));
    assert!(scale(&short) < 1.);
    assert!(short.page(0).unwrap().composed.as_ref().unwrap().frames[0].overflow <= 0.5);
    // It stands in a frame that draws everything at the scale of the text.
    assert!((width(&short) * scale(&short) - 0.8 * width(&whole)).abs() < 0.01);
}

#[test]
fn a_group_of_columns_is_divided_between_frames_of_the_same_width() {
    let story = format!("{TEXT}\n\n:::columns{{count=2}}\n{}\n:::", TEXT.repeat(6));
    let mut first = frame("body", 20, 260);
    first["next"] = "b".into();
    let book = sheet(&story, json!([first, frame("b", 320, 700)]), json!({}));
    let page = book.page(0).unwrap();
    let frames = &page.composed.as_ref().unwrap().frames;
    let groups = |k: usize| page.fragments[frames[k].fragments.clone()].iter().filter(|f| f.callout.is_some()).count();
    assert_eq!((groups(0), groups(1)), (1, 1));
    // No line is lost and none is printed twice.
    let said: String = page.fragments.iter().flat_map(|f| f.lines.iter()).map(|l| format!("{} ", l.text())).collect();
    assert_eq!(said.matches("river").count(), 7);
}

#[test]
fn columns_of_a_book_read_from_the_right_stand_upright() {
    let markdown = format!(":::columns{{count=2}}\n{}\n:::", TEXT.repeat(4));
    let book = compose(&markdown, json!({"direction":"rtl"}));
    let page = book.page(0).unwrap();
    assert!(page.fragments.iter().all(|f| f.transform == Transform::IDENTITY));
    let lines: Vec<_> = page.fragments.iter().filter(|f| !f.lines.is_empty()).map(|f| f.bounds).collect();
    assert_eq!(lines.len(), 2);
    assert!(lines[0].x > lines[1].x && lines[0].y == lines[1].y);
}
