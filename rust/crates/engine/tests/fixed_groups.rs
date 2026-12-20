//! Group areas, fixed members, elastic limits and dependent placements.
use postext_engine::{Chapter, Document, Edit, Engine, Rect, Session, Snapshot, merge_config};
use serde_json::{Value, json};

const FACE: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
const LEAD: &str = "Leaves turn yellow and fall to the ground. Two weeks later the branches are bare.";
fn px(n: i32) -> Value {
    json!({"unit":"px","value":n})
}
fn placement(x: i32, y: i32) -> Value {
    json!({"anchor":{"to":"container","edge":"top-left"},"offset":{"x":px(x),"y":px(y)}})
}
fn cell() -> Value {
    json!({"grid":{"col":2,"row":2,"cols":1,"rows":3}})
}
fn session(group: Value, a: Value, b: Value, after: Option<&str>, spread: bool, lead: &str) -> Session {
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", FACE).unwrap();
    let group = merge_config(&json!({"name":"opening","kind":"stack","gap":px(12),"frames":["a","b"]}), &group);
    let mut frames = vec![merge_config(&json!({"name":"a"}), &a), merge_config(&json!({"name":"b"}), &b)];
    let side = if spread { " spread" } else { "" };
    let mut source = format!(
        "::::page{{template=p{side}}}\n:::frame{{slot=a}}\n{lead}\n:::\n\n:::frame{{slot=b}}\nMaple and ash.\n:::"
    );
    if let Some(target) = after {
        frames.push(json!({"name":"c","width":px(192),"height":px(88),
            "placement":{"anchor":{"to":target,"edge":"bottom-left"},"offset":{"x":px(0),"y":px(8)}}}));
        source.push_str("\n\n:::frame{slot=c}\nBelow.\n:::");
    }
    source.push_str("\n::::");
    let config = json!({
        "page":{"width":px(1200),"height":px(1440)},"header":{"elements":[]},"footer":{"elements":[]},
        "layout":{"layoutType":"single"},
        "bodyText":{"textAlign":"left","fontFamily":"EB Garamond","fontSize":px(32),"lineHeight":px(42),
            "firstLineIndent":px(0),"hyphenation":{"enabled":false}},
        "pageTemplates":[{"id":"p","area":"trim","spread":spread,"gutter":px(54),
            "grid":{"columns":3,"rows":6,"columnGap":px(32),"rowGap":px(18)},"frames":frames,"groups":[group]}]
    });
    engine.session(Document::book("Atlas", "en", vec![Chapter::new("x.md", "", source)], config).unwrap()).unwrap()
}
fn rect(view: &Snapshot, page: usize, name: &str) -> Rect {
    view.page(page).unwrap().composed.as_ref().unwrap().frame(name).unwrap().rect
}
#[test]
fn the_group_reference_stays_put_when_an_edit_reflows_its_contents() {
    let make = |lead| session(cell(), json!({}), json!({}), Some("#opening"), false, lead);
    let mut work = make(LEAD);
    let before = work.compose().unwrap();
    let a = rect(&before, 0, "a");
    assert!((a.x - 1232. / 3.).abs() < 1e-8 && (a.width - 1136. / 3.).abs() < 1e-8);
    assert_eq!((a.y, a.height, rect(&before, 0, "b").y), (243., 126., 381.));
    assert_eq!(rect(&before, 0, "c").y, 874.);
    let start = before.frame_source(0, "a").unwrap().start.utf8;
    let update = work.edit(Edit::new(&before, 0, start..start + LEAD.len(), "Leaves.")).unwrap();
    assert_eq!(rect(&update.snapshot, 0, "b").y, 297.);
    assert_eq!(rect(&update.snapshot, 0, "c"), rect(&before, 0, "c"));
    let fresh = make("Leaves.").compose().unwrap();
    assert!(fresh.pages().eq(update.snapshot.pages()));
    assert_eq!(rect(&before, 0, "a").height, 126.);
}
#[test]
fn the_members_explicit_anchor_uses_sheet_coordinates() {
    let a = json!({"width":px(501),"placement":placement(64,123)});
    let b = json!({"width":px(367)});
    let v = session(cell(), a.clone(), b.clone(), None, false, LEAD).compose().unwrap();
    assert_eq!(rect(&v, 0, "a"), Rect::new(64., 243., 501., 84.));
    assert_eq!(rect(&v, 0, "b").y, 339.);
    let v = session(json!({"align":"end"}), a, b, None, false, LEAD).compose().unwrap();
    assert_eq!(rect(&v, 0, "a"), Rect::new(64., 123., 501., 84.));
    assert_eq!(rect(&v, 0, "b"), Rect::new(0., 219., 367., 42.));
    let v =
        session(json!({}), json!({"height":"fill"}), json!({"height":px(100)}), None, false, LEAD).compose().unwrap();
    assert_eq!(rect(&v, 0, "a").height, 0.);
    assert_eq!(rect(&v, 0, "b").y, 12.);
}
#[test]
fn the_member_gutter_rule_applies_before_line_breaking() {
    let mut box_ = placement(840, 47);
    box_["size"] = json!({"width":px(520),"height":px(432)});
    let v =
        session(json!({"placement":box_}), json!({"crossGutter":true}), json!({}), None, true, LEAD).compose().unwrap();
    assert_eq!(rect(&v, 1, "a"), Rect::new(840., 47., 520., 84.));
    assert_eq!(rect(&v, 1, "b"), Rect::new(840., 143., 333., 42.));
    assert_eq!(rect(&v, 2, "a"), Rect::new(-360., 47., 520., 84.));
    assert!(v.frame_owner(2, "b").is_none());
}
