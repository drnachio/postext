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
    assert!(warnings.iter().all(|w| w.id != "textOnPath"));
    let flow = doc.plan_import(&Options { layout: Some(Layout::Flow), ..Default::default() }).unwrap();
    let loss = flow.findings().into_iter().find(|w| w.id == "textOnPath").unwrap();
    assert_eq!(loss.severity, Severity::Loss);
    assert_eq!(loss.examples, ["Text on a path"]);
    for key in ["hiddenLayers", "hiddenObjects", "nonPrinting", "pasteboard"] {
        assert!(warnings.iter().any(|f| f.id == key && f.count == 1));
        assert!(b.findings().iter().all(|f| f.id != key));
    }
    let token = CancellationToken::new();
    token.cancel();
    assert_eq!(doc.plan_import_with(&review(), &token).err().unwrap().code, Code::Cancelled);
}

#[test]
fn curved_stories_keep_brackets_and_repeat_on_a_master() {
    use postext_engine::{Engine, Point, Transform};
    let mut doc = fixture("reference");
    let book = doc.import(&Options::default()).unwrap();
    let paths = |b: &postext_engine::publication::idml::import::Book| {
        b.config["pageTemplates"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|p| p["frames"].as_array().into_iter().flatten())
            .filter(|f| f.get("path").is_some())
            .cloned()
            .collect::<Vec<_>>()
    };
    let ordinary = paths(&book);
    assert_eq!(ordinary.len(), 1, "{:#?}", book.report.findings);
    assert_eq!(ordinary[0]["pathUnit"], "pt");
    assert!(ordinary[0]["path"].as_str().unwrap().starts_with('M'));
    assert!(book.report.findings.iter().all(|w| !matches!(w.id.as_str(), "textOnPath" | "masterTextOnPath")));
    let mut engine = Engine::new();
    let face: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
    for family in ["Georgia", "EB Garamond", "Open Sans", "Minion Pro"] {
        engine.register_font(family, face).unwrap();
    }
    let v = engine.compose(&book.into_project().unwrap()).unwrap();
    let labels = |v: &postext_engine::Snapshot| {
        v.pages()
            .flat_map(|p| p.lines())
            .filter(|(_, r)| r.line.is_on_path())
            .map(|(_, r)| r.text().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(labels(&v), ["Text on a path"]);

    // Make the existing public fixture's oval into a master object. A
    // master has no normal story thread and can be applied more than once.
    let mut oval = doc
        .layout
        .spreads
        .iter_mut()
        .find_map(|s| {
            let i = s.items.iter().position(|i| !i.text_paths.is_empty())?;
            Some(s.items.remove(i))
        })
        .unwrap();
    oval.transform = Transform::translation(Point::new(0., -430.));
    let master = doc.layout.master_spreads[0].id.clone();
    doc.layout.master_spreads[0].items.push(oval);
    for p in doc.layout.spreads.iter_mut().flat_map(|s| s.pages.iter_mut()) {
        p.applied_master = Some(master.clone());
    }
    let mastered = doc.import(&Options::default()).unwrap();
    assert!(mastered.report.findings.iter().all(|w| !matches!(w.id.as_str(), "textOnPath" | "masterTextOnPath")));
    assert!(!paths(&mastered).is_empty());
    let v = engine.compose(&mastered.into_project().unwrap()).unwrap();
    assert_eq!(labels(&v), ["Text on a path", "Text on a path"]);
    let skipped = doc.import(&Options { master_items: false, ..Default::default() }).unwrap();
    assert!(paths(&skipped).is_empty());
}

#[test]
fn any_visible_condition_keeps_shared_words_in_the_visible_edition() {
    use postext_engine::publication::idml::{
        design::Condition,
        story::{Inline, Paragraph, Run},
    };
    let mut doc = fixture("links-notes");
    let shared = |text: &str, hidden| Run {
        content: vec![Inline::Text { text: text.into() }],
        conditions: vec!["Staff".into(), "Pupils".into()],
        hidden,
        ..Default::default()
    };
    let story = doc.stories.values_mut().max_by_key(|s| s.paragraphs.len()).unwrap();
    story.paragraphs.push(Paragraph {
        runs: vec![shared("Shared prompt.", None), shared(" Explicitly hidden.", Some(true))],
        ..Default::default()
    });
    for (staff, pupils) in [(true, false), (false, true), (true, true), (false, false)] {
        for (id, visible) in [("Staff", staff), ("Pupils", pupils)] {
            doc.design
                .conditions
                .insert(id.into(), Condition { id: id.into(), name: id.into(), visible, ..Default::default() });
        }
        let text = |conditions| {
            let opt = Options { layout: Some(Layout::Flow), conditions, ..Default::default() };
            doc.import(&opt).unwrap().chapters.into_iter().map(|c| c.markdown).collect::<String>()
        };
        let visible = text(Conditions::Visible);
        assert_eq!(visible.contains("Shared prompt."), staff || pupils);
        assert!(!visible.contains("Explicitly hidden."));
        let all = text(Conditions::All);
        assert!(all.contains("Shared prompt.") && all.contains("Explicitly hidden."));
        let editable = text(Conditions::When);
        assert!(editable.contains("Shared prompt.") && editable.contains(" or "));
    }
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

#[test]
fn import_edits_stories_without_flattening_frames_or_losing_anchors() {
    let doc = fixture("reference");
    let book = doc.import(&Options::default()).unwrap();
    let counts = &book.report.counts;
    assert_eq!((counts.pages, counts.stories, counts.paragraphs, counts.characters), (4, 10, 31, 2390));
    assert_eq!((counts.footnotes, counts.hyperlinks, counts.index_marks, counts.templates), (1, 6, 2, 4));
    assert_eq!((book.chapters.len(), book.resources.len(), book.files.len()), (2, 5, 4));
    assert_eq!(book.chapters[0].title, "Chapter One");
    assert!(book.chapters[0].markdown.contains("::::page{template=\"page-1\" id=\"p1\" to_t1=\"p2\"}"));
    let first = &book.config["pageTemplates"][0]["frames"][0];
    assert_eq!(first["columns"], 2);
    assert_eq!(first["overflow"]["continueIn"], "page:{attr.to_t1}#t1");
    assert_eq!(first["placement"]["offset"]["y"]["value"].as_f64(), Some(49.));
    let review = doc.import(&review()).unwrap();
    assert_eq!(review.report.counts.stories, 14);
    assert_eq!(doc.import(&Options::default()).unwrap(), book);

    let notes = fixture("links-notes").import(&Options::default()).unwrap();
    assert_eq!(notes.report.counts.footnotes, 2);
    assert_eq!(notes.report.counts.hyperlinks, 6);
    let text = &notes.chapters[0].markdown;
    for marker in ["[jump to the target](#target)", ":anchor{#target}", "[go to page two](#page-2)", ":anchor{#page-2}"]
    {
        assert!(text.contains(marker), "missing {marker}");
    }
    let bidi = fixture("cjk-rtl").import(&Options::default()).unwrap();
    assert!(bidi.chapters[0].markdown.contains("灯台守の物語"));
    assert_eq!(bidi.chapters[0].title, "حارس المنارة");
    assert_eq!(bidi.config["pageTemplates"][1]["frames"][0]["direction"], "rtl");
}
#[test]
fn reflow_keeps_the_edition_and_borrows_supplied_image_buffers() {
    use postext_engine::publication::idml::import::Assets;
    use std::sync::Arc;
    let doc = fixture("book-flow");
    let opt = review();
    let plan = doc.plan_import(&opt).unwrap();
    let bytes = |name: &str| {
        Arc::<[u8]>::from(
            std::fs::read(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../../packages/postext-idml/corpus/pictures")
                    .join(name),
            )
            .unwrap(),
        )
    };
    let sea = bytes("sea.png");
    let lamp = bytes("lamp.png");
    let resolve = |name: &str, _: &str| {
        Ok(match name {
            "sea.png" => Some(sea.clone()),
            "lamp.png" => Some(lamp.clone()),
            _ => None,
        })
    };
    let book = plan.convert(Assets { links: Some(&resolve), fonts: &[] }, &CancellationToken::new()).unwrap();
    assert_eq!(
        book.chapters.iter().map(|c| c.title.as_str()).collect::<Vec<_>>(),
        ["The Lighthouse Keeper", "Preface", "The Tower", "The Storm", "The Morning", "Index"]
    );
    assert_eq!(book.config["footer"]["elements"][0]["content"], "{pageNumber}");
    assert!(book.chapters.last().unwrap().markdown.contains(":::index"));
    assert!(book.missing_links.is_empty());
    assert!(Arc::ptr_eq(&book.files["resources/lamp.png"], &lamp));
    assert!(Arc::ptr_eq(&book.files["resources/sea.png"], &sea));
    let missing = plan.convert(Assets::default(), &CancellationToken::new()).unwrap();
    assert_eq!(missing.missing_links.len(), 2);
    assert!(missing.files.contains_key("resources/missing-lamp.svg"));
}
#[test]
fn resource_failure_and_mid_import_cancellation_are_not_missing_links() {
    use postext_engine::publication::idml::{Error, import::Assets};
    let doc = fixture("anchored");
    let plan = doc.plan_import(&Options::default()).unwrap();
    let stop = CancellationToken::new();
    let cancel = |_: &str, _: &str| {
        stop.cancel();
        Ok(None)
    };
    let error = plan.convert(Assets { links: Some(&cancel), fonts: &[] }, &stop).unwrap_err();
    assert_eq!(error.code, Code::Cancelled);
    let reject = |_: &str, uri: &str| {
        Err(Error { code: Code::UnsafePath, message: "Outside library".into(), part: Some(uri.to_owned()) })
    };
    let error = plan.convert(Assets { links: Some(&reject), fonts: &[] }, &CancellationToken::new()).unwrap_err();
    assert_eq!(error.code, Code::UnsafePath);
    assert!(error.part.is_some());
    assert_eq!(plan.convert(Assets::default(), &CancellationToken::new()).unwrap().report.counts.tables, 1);
}

#[test]
fn editable_project_shares_payloads_before_optional_packaging() {
    use postext_engine::{Document as Project, Engine, Format};
    let book = fixture("book-flow").import(&Options { layout: Some(Layout::Flow), ..Default::default() }).unwrap();
    let image = book.files["resources/missing-sea.svg"].clone();
    let text = book.chapters[2].markdown.clone();
    let doc = book.into_project().unwrap();
    assert_eq!(doc.name(), "The Lighthouse Keeper");
    assert_eq!(doc.chapter_count(), 6);
    assert_eq!(doc.chapter(2).unwrap().source.text(), text);
    assert_eq!(&*doc.chapter(2).unwrap().file, "chapters/02-the-tower.md");
    assert!(std::sync::Arc::ptr_eq(&doc.file("resources/sea.svg").unwrap(), &image));
    let bytes = doc.to_bundle().unwrap();
    let saved = Project::from_bundle(&bytes).unwrap();
    assert_eq!(saved.to_bundle().unwrap(), bytes);
    assert_eq!(doc.manifest(), saved.manifest());
    let mut engine = Engine::new();
    let font: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
    for family in ["Georgia", "EB Garamond", "Open Sans"] {
        engine.register_font(family, font).unwrap();
    }
    let pages = engine.compose(&doc).unwrap();
    assert!(pages.page_count() > 0);
    let output = pages.export(Format::Svg).unwrap().bytes;
    assert!(!output.is_empty());
    assert_eq!(engine.compose(&saved).unwrap().export(Format::Svg).unwrap().bytes, output);
}

#[test]
fn mixed_script_project_preserves_an_explicit_spine_and_unicode_paths() {
    let source = fixture("cjk-rtl");
    let book = source.import(&Options::default()).unwrap();
    let mut auto = book.clone();
    auto.config["page"]["binding"] = serde_json::json!("auto");
    let left = book.into_project().unwrap();
    assert_eq!(left.manifest()["config"]["page"]["binding"], "left");
    assert_eq!(&*left.chapter(0).unwrap().file, "chapters/01-حارس-المنارة.md");
    let inferred = auto.into_project().unwrap();
    assert!(inferred.manifest()["config"]["page"].get("binding").is_none());
    assert_eq!(inferred.chapter(0).unwrap().source.text(), left.chapter(0).unwrap().source.text());
}

#[test]
fn project_rejects_broken_assets_and_respects_cancellation_and_limits() {
    use postext_engine::{Error, OpenOptions};
    let book = fixture("reference").import(&Options::default()).unwrap();
    let mut options = OpenOptions::default();
    let stop = CancellationToken::new();
    stop.cancel();
    assert!(matches!(book.clone().into_project_with(&options, &stop), Err(Error::Cancelled)));
    options.limits.manifest_bytes = 64;
    assert!(matches!(
        book.clone().into_project_with(&options, &CancellationToken::new()),
        Err(Error::Limit("manifest size"))
    ));
    let mut broken = book.clone();
    broken.files.clear();
    assert!(matches!(broken.into_project(), Err(Error::Resource(_))));
    let mut restricted = book;
    restricted.config.insert(
        "customFonts".to_owned(),
        serde_json::json!([{"name":"Private","redistributable":false,"variants":[]}]),
    );
    assert!(matches!(restricted.into_project(), Err(Error::InvalidFont(_))));
}
