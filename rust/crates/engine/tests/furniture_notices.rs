//! Composed pages without a folio or a running head that their siblings draw.
use postext_engine::{Chapter, Document, Engine, Snapshot, quality::FurnitureNotice};
use serde_json::{Value, json};

const FACE: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");

fn px(n: f64) -> Value {
    json!({"unit":"px","value":n})
}
fn text(id: &str, content: &str, extra: Value) -> Value {
    let base = json!({"kind":"text","id":id,"content":content,
        "placement":{"anchor":{"to":"page","edge":"bottom-center"},"offset":{"y":px(-30.)}}});
    postext_engine::merge_config(&base, &extra)
}
fn template(id: &str, extra: Value) -> Value {
    postext_engine::merge_config(&json!({"id":id,"frames":[{"name":"texto","flow":true}],"footer":false}), &extra)
}
fn shell() -> Value {
    let foot = json!({"placement":{"anchor":{"edge":"bottom-left"}}});
    template(
        "shell",
        json!({"footer":{"elements":[
            text("folio", "{pageNumber}", json!({"unless":"frontmatter"})), text("foot", "{attr.foot}", foot)]}}),
    )
}
/// A book of one composed page per item of `pages`: template and attributes.
fn compose(pages: &[(&str, &str)], templates: Vec<Value>) -> (Snapshot, String) {
    let mut source = String::from("# Chapter\n");
    for (template, attrs) in pages {
        source += &format!("\n::::page{{template=\"{template}\" {attrs}}}\n\nSome words on the page.\n\n::::\n");
    }
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", FACE).unwrap();
    let config = json!({
        "page":{"width":px(1000.),"height":px(1400.),"dpi":300.},"layout":{"layoutType":"single"},
        "header":{"elements":[]},"footer":{"elements":[]},
        "bodyText":{"fontFamily":"EB Garamond","fontSize":px(40.),"lineHeight":px(50.)},"pageTemplates":templates});
    let doc = Document::book("Atlas", "en", vec![Chapter::new("x.md", "", source.as_str())], config).unwrap();
    (engine.compose(&doc).unwrap(), source)
}
fn notices(pages: &[(&str, &str)], templates: Vec<Value>) -> Vec<FurnitureNotice> {
    compose(pages, templates).0.furniture_notices()
}
fn composed(view: &Snapshot) -> Vec<usize> {
    view.pages().filter(|p| p.composed.is_some()).map(|p| p.index).collect()
}

#[test]
fn a_running_foot_that_one_page_leaves_empty() {
    let mut pages = vec![("shell", "foot=\"Unit 1\""); 7];
    pages[4].1 = "";
    let (view, source) = compose(&pages, vec![shell()]);
    let sheets = composed(&view);
    assert_eq!(sheets.len(), 7);
    let found = view.furniture_notices();
    assert_eq!(found.len(), 1, "{found:?}");
    let n = &found[0];
    assert_eq!((n.code(), &*n.template, &*n.element, n.slot), ("folioMissing", "shell", "foot", "footer"));
    assert_eq!((n.folio, n.recto, n.drawn_on, n.siblings, n.page), (false, false, 3, 3, sheets[4]));
    let range = n.source.unwrap();
    assert!(source[range.start.utf8..].starts_with("::::page{template=\"shell\" }"), "{range:?}");
}

#[test]
fn elements_a_page_turns_off_are_not_missing() {
    let mut pages = vec![("shell", "foot=\"x\""); 8];
    pages[..3].fill(("shell", "frontmatter foot=\"x\""));
    assert_eq!(notices(&pages, vec![shell()]), []);
    let gated = template("gated", json!({"footer":{"elements":[text("foot", "{attr.foot}", json!({"when":"body"}))]}}));
    let mut pages = vec![("gated", "body foot=\"x\""); 7];
    pages[..2].fill(("gated", ""));
    assert_eq!(notices(&pages, vec![gated]), []);
}

#[test]
fn a_template_without_a_folio_is_judged_on_its_own() {
    let mut pages = vec![("shell", "foot=\"x\""); 7];
    pages[0] = ("opener", "");
    assert_eq!(notices(&pages, vec![shell(), template("opener", json!({}))]), []);
}

#[test]
fn an_empty_label_takes_the_folio_away_on_purpose() {
    let mut pages = vec![("shell", "foot=\"x\""); 7];
    pages[4].1 = "foot=\"x\" label=\"\"";
    assert_eq!(notices(&pages, vec![shell()]), []);
}

#[test]
fn running_texts_of_the_decoration() {
    let deco = json!({"decoration":{"elements":[
        text("pn", "p. {pageNumber}{attr.blank}", json!({})),
        text("band", "Plain words", json!({"placement":{"anchor":{"edge":"top-left"}}}))]}});
    assert_eq!(notices(&[("deco", ""); 6], vec![template("deco", deco)]), []);
    let unit = template("unit", json!({"decoration":{"elements":[text("unit", "{attr.unit}", json!({}))]}}));
    let mut pages = vec![("unit", "unit=\"A\""); 7];
    pages[6].1 = "";
    let (view, _) = compose(&pages, vec![unit]);
    let found = view.furniture_notices();
    let found = found.iter().map(|n| (n.slot, &*n.element, n.page)).collect::<Vec<_>>();
    assert_eq!(found, [("decoration", "unit", composed(&view)[6])]);
}

#[test]
fn two_pages_are_not_enough_to_judge() {
    let pages = [("shell", "foot=\"x\""), ("shell", "foot=\"x\""), ("shell", "")];
    assert_eq!(notices(&pages, vec![shell()]), []);
}
