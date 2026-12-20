#![cfg(feature = "publication")]
use postext_engine::{
    CancellationToken,
    publication::idml::{
        Code, Document,
        import::{Conditions, Layout, Options, Severity},
    },
};

fn fixture(name: &str) -> Document {
    let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../packages/postext-idml/src/__fixtures__");
    let file = if name == "reference" { base } else { base.join("corpus") };
    Document::read(&std::fs::read(file.join(format!("{name}.idml"))).unwrap()).unwrap()
}
fn review() -> Options {
    Options {
        hidden_layers: true,
        hidden_objects: true,
        pasteboard: true,
        non_printing: true,
        conditions: Conditions::All,
        reject_changes: true,
        ..Default::default()
    }
}

#[test]
fn infer_layout_and_respect_manual_choices_without_mutating_the_source() {
    use Layout::*;
    for (name, expected, share, coverage, following) in [
        ("reference", Pages, 90, "2 of 4", 67),
        ("anchored", Flow, 99, "2 of 2", 100),
        ("book-flow", Flow, 99, "12 of 15", 100),
        ("cjk-rtl", Pages, 60, "1 of 2", 100),
        ("links-notes", Pages, 95, "1 of 3", 100),
        ("magazine-pages", Flow, 91, "3 of 4", 100),
        ("styles", Pages, 100, "1 of 1", 100),
        ("tables", Pages, 100, "1 of 1", 100),
    ] {
        let doc = fixture(name);
        let before = doc.clone();
        let plan = doc.plan_import(&Options::default()).unwrap();
        assert_eq!(plan.layout, expected, "{name}");
        let facts = format!(
            "its longest story holds {share}% of the text, runs over {coverage} pages, and {following}% of its frames follow the margins"
        );
        assert!(plan.reason.contains(&facts), "{name}: {}", plan.reason);
        assert!(plan.main_story().is_some());
        for t in plan.stories() {
            assert_eq!(plan.thread(&t.story.id).unwrap().story.id, t.story.id);
            assert_eq!(plan.paragraphs(&t.story.id).unwrap(), &*t.paragraphs);
        }
        for layout in [Pages, Flow] {
            let mode = Options { layout: Some(layout), ..Default::default() };
            assert_eq!(doc.plan_import(&mode).unwrap().layout, layout);
        }
        assert_eq!(doc, before, "{name}");
    }
}
#[test]
fn hidden_content_path_text_and_preempted_planning() {
    let doc = fixture("reference");
    let a = doc.plan_import(&Options::default()).unwrap();
    let b = doc.plan_import(&review()).unwrap();
    assert_eq!(b.stories().len(), a.stories().len() + 4);
    let warnings = a.findings();
    assert_eq!(warnings[0].id, "textOnPath");
    assert_eq!(warnings[0].severity, Severity::Loss);
    assert_eq!(warnings[0].examples, ["Text on a path"]);
    for key in ["hiddenLayers", "hiddenObjects", "nonPrinting", "pasteboard"] {
        assert!(warnings.iter().any(|f| f.id == key && f.count == 1));
        assert!(b.findings().iter().all(|f| f.id != key));
    }
    let token = CancellationToken::new();
    token.cancel();
    assert_eq!(doc.plan_import_with(&review(), &token).err().unwrap().code, Code::Cancelled);
}

#[test]
fn setup_keeps_edition_labels_variants_and_disambiguates_variable_names() {
    use postext_engine::publication::idml::design::{Condition, ConditionSet, Variable};
    use serde_json::json;
    let mut doc = Document::default();
    for (id, name, visible, value) in [("i", "Idioma: Inglés", false, "en"), ("e", "Idioma: Español", true, "es")] {
        let label = Some(
            [("postext:axis".into(), "language".into()), ("postext:value".into(), value.into())].into_iter().collect(),
        );
        doc.design.conditions.insert(id.into(), Condition { id: id.into(), name: name.into(), visible, label });
    }
    doc.design
        .conditions
        .insert("f".into(), Condition { id: "f".into(), name: "Índice 1".into(), ..Default::default() });
    doc.design.conditions.insert(
        "w".into(),
        Condition {
            id: "w".into(),
            label: Some([("postext:when".into(), "x=y or q=z".into())].into_iter().collect()),
            ..Default::default()
        },
    );
    doc.design.condition_sets.push(ConditionSet {
        id: "uk".into(),
        name: "English".into(),
        visibility: [("i".into(), true), ("e".into(), false), ("f".into(), true)].into_iter().collect(),
    });
    doc.design.active_condition_set = Some("uk".into());
    for (id, title) in [("a", "Número"), ("b", "Numero"), ("c", "Número-2")] {
        doc.design.text_variables.insert(
            id.into(),
            Variable { name: title.into(), kind: "CustomTextType".into(), contents: Some(id.into()) },
        );
    }
    let mut setup = doc.plan_import(&Options::default()).unwrap().setup();
    assert_eq!(setup.variable("b"), Some("numero-2"));
    assert_eq!(setup.config["variables"], json!({"numero":"a","numero-2":"b","numero-2-2":"c"}));
    let conditions = &setup.config["conditions"];
    assert_eq!(
        conditions["axes"]["language"],
        json!({"label":"Idioma","values":["en","es"],"default":"es","labels":{"es":"Español","en":"Inglés"}})
    );
    assert_eq!(conditions["active"], "English");
    assert_eq!(conditions["variants"]["English"], json!({"language":"en","indice-1":"shown"}));
    assert_eq!(
        setup.condition(&["i", "f", "e", "w", "i"].map(String::from)).unwrap(),
        r#"indice-1=shown or language="en es" or (x=y or q=z)"#
    );
    assert_eq!(setup.condition(&["Condition/New".into()]).unwrap(), "new=shown");
    assert!(setup.condition(&[]).is_none());
    let visible = doc.plan_import(&Options { conditions: Conditions::Visible, ..Default::default() }).unwrap().setup();
    assert!(!visible.config.contains_key("conditions"));
    assert_eq!(visible.config["variables"], setup.config["variables"]);
}

#[test]
fn setup_uses_the_body_master_and_preserves_the_page_policy() {
    use postext_engine::publication::idml::design::Section;
    let mut doc = fixture("reference");
    let setup = doc.plan_import(&Options::default()).unwrap().setup();
    assert!(setup.main_master.is_some());
    let page = &setup.config["page"];
    assert_eq!(page["width"]["value"].as_f64(), Some(170.));
    assert_eq!(page["height"]["value"].as_f64(), Some(240.));
    assert_eq!(page["pageNumbering"]["format"], "lower-roman");
    assert_eq!(page["margins"]["mirror"], true);
    assert_eq!(page["cutLines"]["enabled"], false);
    assert_eq!(setup.config["layout"]["layoutType"], "double");
    doc.resources.preferences.right_to_left = true;
    doc.design.sections = vec![Section {
        page_number_style: "Padded".into(),
        include_prefix: true,
        prefix: "A-".into(),
        ..Default::default()
    }];
    doc.layout.spreads[0].pages[0].bounds.right += 100.;
    let setup = doc.plan_import(&Options::default()).unwrap().setup();
    assert_eq!(setup.config["page"]["binding"], "right");
    assert_eq!(setup.config["page"]["pageNumbering"]["format"], "decimal");
    for id in ["mixedPageSizes", "pageNumberStyle", "sectionPrefix"] {
        assert!(setup.findings().iter().any(|f| f.id == id));
    }
}

#[test]
fn assigned_roles_count_anchored_content_and_preserve_local_changes() {
    let cancel = CancellationToken::new();
    let doc = fixture("styles");
    let plan = doc.plan_import(&Options::default()).unwrap();
    let preview = plan.styles(&cancel).unwrap();
    let targets: Vec<_> = preview.styles.iter().map(|m| (m.style.as_str(), m.paragraphs, m.target.as_str())).collect();
    assert_eq!(
        targets,
        [
            ("Body", 4, "body text"),
            ("Lead-in", 2, "paragraph style lead-in"),
            ("Note", 1, "paragraph style note"),
            ("Body", 1, "paragraph style body"),
            ("Heads/H2", 2, "heading 2"),
            ("Heads/H3", 1, "heading 3"),
            ("Heads/H1", 1, "heading 1"),
        ]
    );
    assert_eq!(preview.styles[3].reason, "local overrides on the body style");
    assert_eq!(preview.config["headings"]["levels"][0]["level"], 1);
    assert_eq!(preview.config["headings"]["levels"][2]["level"], 3);
    assert!(preview.findings.iter().any(|f| f.id == "localOverrides"));
    let doc = fixture("reference");
    let plan = doc.plan_import(&Options::default()).unwrap();
    let preview = plan.styles(&cancel).unwrap();
    let body = &preview.config["bodyText"];
    assert_eq!(body["fontFamily"], "Georgia");
    assert_eq!(body["minWordSpacing"].as_f64(), Some(0.8));
    assert_eq!(body["maxWordSpacing"].as_f64(), Some(1.33));
    assert_eq!(body["color"]["paletteId"], "black");
    assert_eq!(body["color"]["cmyk"]["k"].as_f64(), Some(100.));
    assert_eq!(preview.styles[1].paragraphs, 16);
    assert_eq!(preview.styles[3].target, "numbered list");
    assert_eq!(preview.styles[4].target, "bullet list");
    cancel.cancel();
    assert_eq!(plan.styles(&cancel).unwrap_err().code, Code::Cancelled);
}
