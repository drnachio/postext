//! Picture fitting is a shared constraint of a composed group. The
//! drawn body, source, metadata and hit geometry must move together.
use postext_engine::{
    CONFIG_VERSION, CancellationToken, Chapter, Document, Edit, Engine, Error, OpenOptions, Result, Snapshot, Target,
    paint::Command, vdt::Object,
};
use serde_json::{Value, json};

fn px(n: usize) -> Value {
    json!({"unit":"px","value":n})
}
const WORDS: &str = "Highland Highland Highland Highland";
const SOURCE: &str = "::::page{template=p}\n::resource{id=\"lake\" slot=\"map\"}\n\n:::frame{slot=legend}\nHighland Highland Highland Highland\n:::\n::::";
fn engine() -> Engine {
    let mut engine = Engine::new();
    for family in ["EB Garamond", "Open Sans", "Lora"] {
        engine
            .register_font(
                family,
                include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf").as_slice(),
            )
            .unwrap();
    }
    engine
}
fn project(height: usize, map: Value, legend: Value, asset: Value) -> Result<Document> {
    let config = json!({
        "page":{"width":px(1020),"height":px(1260)},
        "layout":{"layoutType":"single"},
        "header":{"elements":[]},"footer":{"elements":[]},
        "bodyText":{"textAlign":"left","fontFamily":"EB Garamond","fontSize":px(28),"lineHeight":px(40),
            "firstLineIndent":px(0),"hyphenation":{"enabled":false}},
        "resourceTypes":[{"id":"map","name":"Map","shortLabel":"","captionPrefix":"","numberingTemplate":""}],
        "pageTemplates":[{"id":"p","area":"trim","frames":[
            postext_engine::merge_config(&json!({"name":"map"}),&map),
            postext_engine::merge_config(&json!({"name":"legend","width":px(136)}),&legend)],
            "groups":[{"name":"column","kind":"stack","gap":px(12),"frames":["map","legend"],
            "placement":{"anchor":{"to":"container","edge":"top-left"},"offset":{"x":px(40),"y":px(70)},
                "size":{"width":px(420),"height":px(height)}}}]}]});
    let image = postext_engine::merge_config(
        &json!({"id":"lake","typeId":"map","kind":"svg","caption":"",
        "svg":{"fileId":"lake.svg","width":840,"height":420},"altText":"Lake at dusk","placement":{"position":"here"}}),
        &asset,
    );
    let meta = json!({"id":"test","name":"Atlas","version":2,"locale":"en","configVersion":CONFIG_VERSION,
        "chapters":[{"file":"sample.md","title":""}],"config":config,"resources":[image]});
    OpenOptions::default().from_parts(meta, vec![Chapter::new("sample.md", "", SOURCE)], Default::default())
}
fn check(doc: &Snapshot, height: f64) {
    check_image(doc, height, 2.);
}
fn check_image(doc: &Snapshot, height: f64, ratio: f64) {
    let page = doc.page(0).unwrap();
    let fig = &page.frame_content("map").unwrap()[0];
    let Object::Image(img) = fig.object.as_deref().unwrap() else { panic!("missing map") };
    assert_eq!(&*img.alt, "Lake at dusk");
    assert!((img.bounds.height - height).abs() < 1e-8, "actual {} expected {height}", img.bounds.height);
    assert!((img.bounds.width - ratio * height).abs() < 1e-8);
    assert_eq!(doc.hit_test(0, fig.transform.apply(img.bounds.center())).unwrap().target, Target::Image);
    let paint = doc.display_list(0).unwrap();
    assert!(paint.commands.iter().any(|c| matches!(c,Command::Image(i)if *i==img)));
    assert_eq!(doc.reference_target("lake").unwrap().block, fig.block);
}

#[test]
fn short_sibling_uses_the_minimum_of_its_own_policy() -> Result<()> {
    let e = engine();
    let v = e.compose(&project(352, json!({"fit":{"scaleImages":false}}), json!({}), json!({}))?)?;
    check(&v, 178.5);
    let legend = v.page(0).unwrap().composed.as_ref().unwrap().frame("legend").unwrap();
    assert_eq!((legend.scale, legend.overflow), (1., 0.));
    assert_eq!(legend.rect.y, 260.5);
    let off = e.compose(&project(352, json!({}), json!({"fit":{"scaleImages":false}}), json!({}))?)?;
    check(&off, 210.);
    let threshold =
        e.compose(&project(308, json!({"maxHeight":px(186)}), json!({"fit":{"imageMinScale":0.62}}), json!({}))?)?;
    check(&threshold, 136.5);
    Ok(())
}

#[test]
fn a_new_legend_can_restore_and_reduce_a_map_across_retained_edits() -> Result<()> {
    let e = engine();
    let doc = project(352, json!({}), json!({}), json!({}))?;
    let mut session = e.session(doc)?;
    let first = session.compose()?;
    check(&first, 178.5);
    let start = SOURCE.find(WORDS).unwrap();
    let edit = Edit::new(&first, 0, start..start + WORDS.len(), "Hill");
    let token = CancellationToken::new();
    assert!(matches!(session.edit_with(edit.clone(), &token, |_| token.cancel()), Err(Error::Cancelled)));
    check(session.snapshot().unwrap(), 178.5);
    let second = session.edit(edit)?;
    check(&second.snapshot, 210.);
    let undo = Edit::new(&second.snapshot, 0, start..start + 4, WORDS);
    let third = session.edit(undo)?;
    check(&third.snapshot, 178.5);
    for update in [&second, &third] {
        assert_eq!(update.reflow, postext_engine::Reflow::Region);
        assert_eq!(update.damage.len(), 1);
        assert_eq!(update.damage[0].page, 0);
        assert_eq!(update.snapshot.statistics().measured, 1);
        assert_eq!(update.snapshot.statistics().parsed_blocks, 1);
    }
    for v in [&first, &second.snapshot, &third.snapshot] {
        let fresh = e.compose(v.document())?;
        assert!(v.pages().eq(fresh.pages()));
        assert_eq!(v.diagnostics(), fresh.diagnostics());
    }
    check(&first, 178.5);
    Ok(())
}

#[test]
fn the_optional_page_limit_leaves_a_line_of_air_after_the_last_note() -> Result<()> {
    let e = engine();
    for (fields, reserve) in [(false, 0.), (true, 103.33)] {
        let mut asset = json!({"svg":{"height":1680}});
        if fields {
            asset["caption"] = "Village.".into();
            asset["note"] = "Sea level.".into();
        }
        let doc = project(1120, json!({}), json!({}), asset)?;
        let mut cfg = doc.config().clone();
        for enabled in [false, true, false] {
            cfg["layout"]["fitFiguresToPage"] = enabled.into();
            let composed = e.compose(&doc.with_config(cfg.clone())?)?;
            let page = composed.page(0).unwrap();
            let room = page.content.height - 40.;
            let height = if enabled { room - reserve } else { 840. };
            check_image(&composed, height, 0.5);
            let fig = &page.frame_content("map").unwrap()[0];
            assert_eq!(fig.lines.len(), if fields { 2 } else { 0 });
            if fields {
                let last = fig.lines.last().unwrap();
                assert_eq!(fig.bounds.y, 70.);
                assert!((last.bounds.bottom() - fig.bounds.y - height - reserve).abs() < 1e-8);
            }
        }
    }
    Ok(())
}
