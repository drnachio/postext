//! Public, in-memory checks for a magazine's local text styles and story ends.
use postext_engine::{CancellationToken, Chapter, Document, Edit, Engine, Error, Selection, Snapshot, Styles};
use serde_json::{Value, json};

fn px(v: f64) -> Value {
    json!({"unit":"px","value":v})
}

fn engine() -> Engine {
    let mut e = Engine::new();
    for family in ["EB Garamond", "Fraunces", "Literata", "Instrument Sans"] {
        e.register_font(family, include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf").as_slice())
            .unwrap();
        e.register_font(
            postext_engine::FontDescriptor::new(family).style(400, true),
            include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400i.ttf").as_slice(),
        )
        .unwrap();
    }
    e
}
fn book(text: &str, mut config: Value) -> Document {
    config["page"] = json!({"width":px(1680.),"height":px(1800.),"dpi":150});
    config["layout"] = json!({"layoutType":"single"});
    config["header"] = json!({"elements":[]});
    config["footer"] = json!({"elements":[]});
    Document::book("Rooftops", "es", vec![Chapter::new("one.md", "", text)], config).unwrap()
}

fn source(s: &Snapshot, slot: &str) -> String {
    let span = s.frame_source(0, slot).unwrap();
    s.selected_source(Selection::from(span), "").unwrap()
}
fn column(name: &str, x: f64, w: f64, h: f64) -> Value {
    json!({"name":name,"width":px(w),"height":px(h),
        "placement":{"anchor":{"to":"container","edge":"top-left"},"offset":{"x":px(x),"y":px(75.)}}})
}

#[test]
fn the_last_nonempty_slot_owns_the_closing_fence_in_both_source_encodings() {
    let e = engine();
    let mut a = column("a", 50., 400., 126.);
    a["next"] = json!("b");
    a["flow"] = json!(true);
    let mut b = column("b", 525., 450., 352.);
    b["next"] = json!("c");
    let closer = ":::paragraphs{style=close}\nÉté 🐝\n\nTrébol.\n:::";
    let text = format!("::::page{{template=p}}\nA.\n\nB.\n\nC.\n\n{closer}\n::::");
    let config = json!({
        "pageTemplates":[{"id":"p","area":"trim","frames":[a,b,column("c",1040.,440.,352.)]}],
        "paragraphStyles":[{"id":"close","textAlign":"left"}],
        "bodyText":{"fontFamily":"EB Garamond","fontSize":px(30.),"lineHeight":px(42.),"firstLineIndent":px(0.)}
    });
    let mut session = e.session(book(&text, config)).unwrap();
    let old = session.compose().unwrap();
    assert_eq!(source(&old, "a"), "A.\n\nB.\n\nC.");
    assert_eq!(source(&old, "b"), closer);
    assert!(old.frame_source(0, "c").is_none());
    let last = old.page(0).unwrap().frame_content("b").unwrap().last().unwrap();
    let line = old.line_source(last, &last.lines[0]).unwrap();
    assert_eq!(old.selected_source(Selection::from(line), "").unwrap(), "Trébol.");
    let span = old.frame_source(0, "b").unwrap();
    assert_eq!(span.end.utf8, line.end.utf8 + 4);
    assert_eq!(span.end.utf16, line.end.utf16 + 4);
    let i = text.find("Trébol").unwrap();
    let edit = Edit::new(&old, 0, i..i + "Trébol".len(), "Menta y tomillo");
    let token = CancellationToken::new();
    assert!(matches!(session.edit_with(edit.clone(), &token, |_| token.cancel()), Err(Error::Cancelled)));
    assert_eq!(session.snapshot().unwrap().revision(), old.revision());
    let new = session.edit(edit).unwrap().snapshot;
    let fresh = e.compose(new.document()).unwrap();
    assert!(new.pages().eq(fresh.pages()));
    assert_eq!(source(&new, "b"), closer.replace("Trébol", "Menta y tomillo"));
    assert_eq!(new.frame_source(0, "b"), fresh.frame_source(0, "b"));
    assert_eq!(source(&old, "b"), closer);
}

#[test]
fn ragged_and_justified_local_styles_follow_their_own_measure() {
    for ragged in [true, false] {
        let config = json!({
            "bodyText":{"textAlign":"justify","hyphenation":{"enabled":true,"ragged":ragged,"zone":{"unit":"em","value":2}},
              "optimalRagged":false,"maxJustifyTracking":18},
            "paragraphStyles":[{"id":"quote","fontSize":px(31.),"textAlign":"left"},
              {"id":"signed","textAlign":"right","hyphenation":false},
              {"id":"final","fontSize":px(14.),"textAlign":"justify"}]
        });
        let s = Styles::resolve(&config, "es").unwrap();
        assert!(s.body.hyphenate);
        let q = &s.named["quote"];
        assert_eq!(q.hyphenate, ragged);
        assert_eq!(q.zone, ragged.then_some(62.));
        assert!(!q.optimal);
        assert!(!s.named["signed"].hyphenate);
        assert_eq!(s.named["signed"].zone, None);
        assert!(s.named["final"].optimal);
        assert_eq!(s.named["final"].zone, None);
        assert!((s.named["final"].justify_tracking - 0.252).abs() < 1e-10);
        assert_eq!(s.headings[0].justify_tracking, 0.);
        assert!(!s.headings[0].hyphenate);
        assert!(!s.headings[0].optimal);
    }
}

#[test]
fn an_italic_spanish_pull_quote_fits_its_three_original_lines() {
    let e = engine();
    let quote = "«Una colmena es como una caja de tipos: si sabes dónde está cada cosa, no tienes que mirar.»";
    let text = format!("::::page{{template=p}}\n{quote}\n::::");
    let mut f = column("pull", 50., 62. * 150. / 25.4, 400.);
    f["style"] = json!("pull");
    f["flow"] = json!(true);
    let config = json!({
        "bodyText":{"fontFamily":"Literata","fontSize":px(19.791666666666668),"lineHeight":px(27.5),
            "textAlign":"justify","minWordSpacing":0.7,"maxJustifyTracking":18},
        "calloutStyles":[{"id":"pull","stripe":{"enabled":true,"side":"top","width":px(5.)},"padding":{"top":px(0.),"bottom":px(0.),"left":px(0.),"right":px(0.)},
            "body":{"fontFamily":"Fraunces","italic":true,"fontSize":px(31.25),"lineHeight":px(38.541666666666664),
                 "textAlign":"left","firstLineIndent":px(0.)}}],
        "pageTemplates":[{"id":"p","area":"trim","frames":[f]}]
    });
    let v = e.compose(&book(&text, config)).unwrap();
    let f = &v.page(0).unwrap().frame_content("pull").unwrap()[0];
    assert!((f.lines[0].line.measure - 62. * 150. / 25.4).abs() < 1e-8, "{}", f.lines[0].line.measure);
    assert_eq!(
        f.lines.iter().map(|l| l.text()).collect::<Vec<_>>(),
        ["«Una colmena es como una caja", "de tipos: si sabes dónde está cada", "cosa, no tienes que mirar.»"]
    );
    assert!(f.lines.iter().all(|l| !l.line.hyphenated));
    assert_eq!(source(&v, "pull"), quote);
}

#[test]
fn the_exchange_separator_stays_outside_the_ink_source_and_tracking_uses_rich_text() {
    let e = engine();
    let mut slot = column("title", 50., 355., 800.);
    slot["flow"] = json!(true);
    let text = "::::page{template=p}\n# The bees on the roof of the market\n::::";
    for tracked in [false, true] {
        let config = json!({
            "bodyText":{"fontFamily":"EB Garamond","optimalLineBreaking":true},
            "headings":{"fontFamily":"EB Garamond","textAlign":"left","fontWeight":400,
                "levels":[{"level":1,"fontSize":px(52.),"lineHeight":px(64.),
                    "letterSpacing":px(if tracked{1.}else{0.}),"breakBefore":{"enabled":false}}]},
            "pageTemplates":[{"id":"p","area":"trim","frames":[slot]}]
        });
        let v = e.compose(&book(text, config)).unwrap();
        let fragment = &v.page(0).unwrap().frame_content("title").unwrap()[0];
        assert!(fragment.lines.len() > 1);
        let line = &fragment.lines[0];
        let range = v.line_source(fragment, line).unwrap();
        // The source interval retains the Markdown heading marker.
        assert_eq!(v.selected_source(Selection::from(range), "").unwrap(), format!("# {}", line.text()));
        let next = range.end.utf8;
        assert_eq!(&text[next..next + 1], " ");
        let exchange = v.exchange_line_text(fragment, line);
        assert_eq!(exchange.trim_end(), line.text());
        assert_eq!(exchange.ends_with(' '), !tracked);
    }
}
