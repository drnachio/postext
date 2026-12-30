//! Source-owned headings and page-local running designs (#2571).
#[path = "common/words.rs"]
mod words;
use postext_engine::{
    Chapter, Document, Edit, Engine, FontDescriptor, Snapshot,
    paint::Command,
    vdt::{BlankReason, Decoration, DecorationSource, Role, RunningOwner},
};
use serde_json::{Value, json};
use std::sync::Arc;

fn engine() -> Engine {
    let mut e = Engine::new();
    for (weight, bytes) in [
        (400, include_bytes!("../../../../packages/postext-cli/fonts/OpenSans-400.ttf").as_slice()),
        (700, include_bytes!("../../../../packages/postext-cli/fonts/OpenSans-700.ttf").as_slice()),
    ] {
        e.register_font(FontDescriptor::new("Open Sans").style(weight, false), bytes).unwrap();
    }
    e
}
fn pt(n: usize) -> Value {
    json!({"unit":"pt","value":n})
}
fn slot(content: &str) -> Value {
    json!({"elements":[{"kind":"text","id":"title","content":content,"fontFamily":"Open Sans",
       "fontSize":pt(8),"fontWeight":400,"align":"left","lineHeight":1.5,"overflow":"wrap",
       "placement":{"anchor":{"to":"container","edge":"top-left"}}}]})
}
fn config() -> Value {
    json!({"page":{"dpi":72,"width":pt(300),"height":pt(210),
      "margins":{"top":pt(25),"left":pt(20),"bottom":pt(26),"right":pt(20)}},
      "layout":{"layoutType":"single"},
      "bodyText":{"fontFamily":"Open Sans","fontSize":pt(10),"lineHeight":pt(13),"textAlign":"left"},
      "headings":{"fontFamily":"Open Sans","levels":[{"level":1,"numbered":false,"breakBefore":{"enabled":true,"parity":"any"}},
        {"level":2,"numbered":false,"breakBefore":{"enabled":false}}]},
      "headingStyles":[
        {"id":"blue","numbered":false,"hidden":true,"header":slot("Blue {chapterTitle}")},
        {"id":"gold","numbered":false,"hidden":true,"header":slot("Gold {chapterTitle}"),"footer":{"elements":[]}},
        {"id":"local","hidden":true,"sectionEnd":"heading","header":slot("Short")},
        {"id":"display","numbered":false,"fontWeight":700}
      ],
      "header":slot("Normal {chapterTitle}"),"footer":slot("F{pageNumber}")})
}
fn document(source: &str, c: Value) -> Document {
    Document::markdown(source).with_config(c).unwrap()
}
fn header(v: &Snapshot, p: usize) -> &str {
    let p = v.page(p).unwrap();
    let e = p.running.iter().find(|e| matches!(e.source, DecorationSource::Header(_))).unwrap();
    let Decoration::Text(l) = &p.decorations[e.decorations.start] else { panic!("text header") };
    l.text()
}
fn fresh(e: &Engine, v: &Snapshot) {
    let built = e.compose(v.document()).unwrap();
    assert_eq!(v.diagnostics(), built.diagnostics());
    assert!(v.pages().eq(built.pages()));
}

#[test]
fn a_nonprinting_heading_owns_a_page_and_a_source_but_no_body_ink() {
    let mut e = engine();
    e.options_mut().strict_fonts = true;
    let mut c = config();
    c["headingStyles"][0]["fontFamily"] = json!("Unused");
    c["headingStyles"][0]["header"] = json!({"elements":[]});
    c["footer"] = json!({"elements":[]});
    let source = "# Ríos 🐝 {style=blue id=water}\n\n# Hill {style=blue}";
    let v = e.compose(&document(source, c)).unwrap();
    assert_eq!(v.page_count(), 2);
    assert_eq!(v.reading_order().count(), 2);
    for p in v.pages() {
        assert_eq!(p.fragments.len(), 1);
        let f = &p.fragments[0];
        assert_eq!(f.role, Role::Heading(1));
        assert!(f.hidden && f.lines.is_empty() && f.painted_lines().is_empty());
        // Its words keep their place in lines that nobody paints.
        assert!(!f.title_lines.is_empty());
        assert!(f.title_lines.iter().all(|l| l.bounds.height == 0. && l.bounds.y == f.bounds.y));
        assert_eq!(f.bounds.height, 0.);
        assert_eq!(f.bounds.y, p.content.y);
        assert_eq!(p.section.as_ref().unwrap().block, f.block);
        assert_eq!(v.locations(f.block)[0].page, p.index);
        assert!(!v.display_list(p.index).unwrap().commands.iter().any(|c| matches!(c, Command::Glyphs(_))));
    }
    let f = &v.page(0).unwrap().fragments[0];
    assert_eq!(f.anchor.as_deref(), Some("water"));
    assert_eq!(&source[v.fragment_source(f).unwrap().bytes()], "# Ríos 🐝");
    assert_eq!(v.reading_order().next().unwrap().text.unwrap().value.as_ref(), "Ríos 🐝");
}

#[test]
fn explicit_visibility_overrides_the_resolved_style_without_removing_its_slot() {
    for (attr, style, hidden) in [
        ("yes", "display", true),
        ("true", "display", true),
        ("1", "display", true),
        ("no", "gold", false),
        ("false", "gold", false),
        ("0", "gold", false),
        ("other", "gold", true),
    ] {
        let text = format!("# Cape {{style={style} hidden={attr}}}\n\nBeach.");
        let v = engine().compose(&document(&text, config())).unwrap();
        let p = v.page(0).unwrap();
        assert_eq!(p.fragments[0].hidden, hidden, "{text}");
        assert_eq!(p.fragments[0].bounds.height == 0., hidden);
        assert_eq!(p.fragments[1].bounds.y == p.content.y, hidden);
        if style == "gold" {
            assert_eq!(header(&v, 0), "Gold Cape");
            assert_eq!(p.running.len(), 1);
        }
    }
}

#[test]
fn separator_parity_and_nested_sections_preserve_the_right_owner() {
    let mut c = config();
    c["headings"]["levels"][0]["breakBefore"]["parity"] = json!("odd");
    let source = "First.\n\n# Sea {style=blue}\n\n## Cove {style=display}\n\nOne.\n\n:::pagebreak\n\nTwo.\n\n## Sand {style=gold}\n\nThree.";
    let v = engine().compose(&document(source, c.clone())).unwrap();
    assert_eq!(v.page(1).unwrap().blank_reason, Some(BlankReason::Parity));
    assert!(v.page(0).unwrap().section.is_none());
    assert_eq!(header(&v, 1), "Blue Sea");
    assert_eq!(header(&v, 2), "Blue Sea");
    assert_eq!(header(&v, 3), "Gold Sea");
    let s = &v.page(2).unwrap().section;
    assert!(Arc::ptr_eq(s.as_ref().unwrap(), v.page(1).unwrap().section.as_ref().unwrap()));
    assert_eq!(v.page(3).unwrap().section.as_ref().unwrap().level, 2);
    assert_eq!(v.page(2).unwrap().running[0].config_path(), "/headingStyles/0/header/elements/0");
    assert_eq!(v.page(2).unwrap().running[1].owner, RunningOwner::Document);
    c["headings"]["levels"][0]["breakBefore"]["parity"] = json!("always-odd");
    let v = engine().compose(&document(source, c)).unwrap();
    assert_eq!(v.page(1).unwrap().blank_reason, Some(BlankReason::Forced));
    assert_eq!(header(&v, 1), "Normal");
    assert!(v.page(1).unwrap().section.is_none());
}

#[test]
fn changing_an_opener_recomposes_dependent_leaves_and_preserves_old_results() {
    let e = engine();
    let source = "# Ocean {style=blue}\n\nFirst.\n\n:::pagebreak\n\nSecond.\n\n# Shore\n\nThird.";
    let mut session = e.session(document(source, config())).unwrap();
    let old = session.compose().unwrap();
    let edit = Edit::new(&old, 0, 2..7, "Bay");
    let new = session.edit(edit).unwrap().snapshot;
    fresh(&e, &new);
    let at = source.find("blue").unwrap() - 2;
    let latest = session.edit(Edit::new(&new, 0, at..at + 4, "gold")).unwrap().snapshot;
    fresh(&e, &latest);
    for n in 0..2 {
        assert_eq!(header(&old, n), "Blue Ocean");
        assert_eq!(header(&new, n), "Blue Bay");
        assert_eq!(header(&latest, n), "Gold Bay");
        assert_eq!(latest.page(n).unwrap().running.len(), 1);
    }
    assert_eq!(header(&latest, 2), "Normal Shore");
    assert!(latest.page(2).unwrap().section.is_none());
}

#[test]
fn a_fixed_template_can_disable_a_slot_or_override_just_one_side() {
    let mut c = config();
    c["pageTemplates"] = json!([{"id":"p","frames":[{"name":"body","flow":true,"width":pt(230),"height":pt(120)}],
        "header":false,"footer":slot("X{pageNumber}")}]);
    c["header"] = slot("🐝");
    let source = "::::page{template=p}\n:::frame{slot=body}\nStory.\n:::\n::::";
    let mut e = engine();
    e.options_mut().strict_fonts = true;
    let v = e.compose(&document(source, c)).unwrap();
    let p = v.page(0).unwrap();
    assert!(p.composed.is_some());
    assert_eq!(p.running.len(), 1);
    assert_eq!(p.running[0].config_path(), "/pageTemplates/0/footer/elements/0");
    let Decoration::Text(l) = &p.decorations[0] else { panic!("missing template footer") };
    assert_eq!(l.text(), "X1");
    assert!(p.running_font_issues.is_empty());
}

fn placement(width: usize, height: usize) -> Value {
    json!({"anchor":{"to":"page","edge":"top-left"},"offset":{"x":pt(6),"y":pt(8)},
        "size":{"width":pt(width),"height":pt(height)}})
}

#[test]
fn an_element_retains_its_line_set_clip_and_cache_identity() {
    use postext_engine::{Owner, Rect};
    let mut c = config();
    let mut el = slot("First **water** from the hills flows down to the sea.")["elements"][0].clone();
    el["inlineMarks"] = json!(true);
    el["placement"] = placement(58, 48);
    el["verticalAlign"] = json!("top");
    c["headingStyles"][0]["header"] = json!({"elements":[el]});
    el["fontSize"] = pt(11);
    el["placement"] = placement(58, 15);
    el["overflow"] = json!("clip");
    c["headingStyles"][1]["header"] = json!({"elements":[el]});
    let v = engine().compose(&document("# Sea {style=blue}\n\n# Bay {style=gold}", c)).unwrap();
    let page = v.page(0).unwrap();
    let head = &page.running[0];
    assert_eq!(head.decorations.len(), 4);
    assert!(!head.clip);
    let lines = &page.decorations[head.decorations.clone()];
    let Decoration::Text(first) = &lines[0] else { panic!("no text") };
    assert_eq!(first.text(), "First water");
    assert!(first.line.runs.iter().any(|r| r.weight == 700));
    assert!(page.running_font_issues.is_empty());
    assert_eq!(page.running_at(3), Some(head));
    assert_eq!(page.running_at(page.decorations.len()), None);
    let clipped = v.page(1).unwrap();
    assert_eq!(clipped.running[0].decorations.len(), 1);
    let rect = Rect::new(6., 8., 58., 15.);
    assert_eq!(clipped.running[0].bounds, rect);
    let mut clip = None;
    v.paint(1, None, |c| {
        if let Command::Push(g) = c
            && matches!(g.owner, Owner::Decoration)
        {
            clip = g.clip;
        }
        if let Command::Glyphs(run) = c {
            assert_eq!(run.run.size, 11.);
        }
        Ok(())
    })
    .unwrap();
    assert_eq!(clip, Some(rect));
    let mut outside = 0;
    v.paint(1, Some(Rect::new(75., 8., 38., 13.)), |c| {
        if matches!(c, Command::Glyphs(_)) {
            outside += 1;
        }
        Ok(())
    })
    .unwrap();
    assert_eq!(outside, 0);
}

#[test]
fn picture_card_and_title_paint_in_order_without_reading_the_file() {
    use postext_engine::{Brush, CONFIG_VERSION, Chapter, OpenOptions, Path, Rect};
    let mut c = config();
    let mut title = slot("Page one")["elements"][0].clone();
    title["placement"] = placement(124, 48);
    c["headingStyles"][0]["header"] = json!({"elements":[
        {"id":"photo","kind":"image","resourceId":"art","decorative":true,"placement":placement(120,72)},
        {"id":"card","kind":"box","style":{"backgroundColor":{"hex":"#ffcc11"},"borderRadius":pt(8),
        "borderWidth":pt(1),"borderColor":{"hex":"#112233"}},"placement":placement(124,48)},
        title
    ]});
    c["footer"] = json!({"elements":[]});
    let manifest = json!({"id":"test","name":"Test","version":2,"locale":"en","configVersion":CONFIG_VERSION,
        "config":c,"chapters":[{"file":"0.md","title":""}],
        "resources":[{"id":"art","kind":"bitmap","typeId":"figure","altText":"Original alt",
             "bitmap":{"fileId":"art.png","width":120,"height":60,"resolution":150,"format":"png"}}]});
    let book = OpenOptions::default()
        .from_parts(manifest, vec![Chapter::new("0.md", "", "# Start {style=blue}")], Default::default())
        .unwrap();
    let v = engine().compose(&book).unwrap();
    let p = v.page(0).unwrap();
    assert_eq!(p.running.len(), 3);
    assert_eq!(p.running[0].bounds, Rect::new(6., 14., 120., 60.));
    assert_eq!(p.running[1].panel.as_ref().unwrap().radius, 8.);
    let mut order = vec![];
    v.paint(0, None, |cmd| {
        match cmd {
            Command::Image(i) => {
                assert_eq!(i.file.as_deref(), Some("art.png"));
                assert!(i.alt.is_empty() && i.decorative);
                order.push("picture");
            }
            Command::Path(Path::Contours(_), Brush::Fill(..)) => order.push("card"),
            Command::Path(Path::Contours(_), Brush::Stroke(..)) => order.push("border"),
            Command::Glyphs(_) if order.last() != Some(&"title") => order.push("title"),
            _ => (),
        }
        Ok(())
    })
    .unwrap();
    assert_eq!(order, ["picture", "card", "border", "title"]);
}

#[test]
fn content_review_uses_first_front_matter_and_survives_undo_and_settings_changes() {
    let e = engine();
    let mut preset = config();
    preset["headingStyles"][0]["header"] = slot("The Wide Sea {pageNumber}");
    let src = "---\ntitle: The Wide Sea\n---\n\n# Ocean {style=blue}\n\nNotes.";
    let mut session = e.session(document(src, preset.clone())).unwrap();
    let original = session.compose().unwrap();
    assert!(original.content_in_config().is_empty());
    let title = src.find("Sea").unwrap();
    let changed = session.edit(Edit::new(&original, 0, title..title + 3, "Sky")).unwrap().snapshot;
    let [warning] = changed.content_in_config() else { panic!("expected one heading style") };
    assert_eq!(warning.path, "headingStyles[0]");
    assert_eq!(warning.owner_id.as_deref(), Some("blue"));
    assert_eq!(warning.value, "The Wide Sea");
    assert_eq!(warning.chars, 10);
    assert_eq!(warning.elements, ["headingStyles[0].header.elements[0]"]);
    let messages: Vec<_> =
        changed.diagnostics().iter().filter(|d| d.code == "contentInConfig").map(|d| d.message.to_string()).collect();
    assert_eq!(messages, [warning.to_string()]);
    let at = src.find("Notes").unwrap();
    let body = session.edit(Edit::new(&changed, 0, at..at + 5, "Story")).unwrap().snapshot;
    assert!(std::ptr::eq(body.content_in_config(), changed.content_in_config()));
    let updated = session.edit(Edit::new(&body, 0, title..title + 3, "Sea")).unwrap().snapshot;
    assert!(updated.content_in_config().is_empty());
    assert!(!updated.diagnostics().iter().any(|d| d.code == "contentInConfig"));
    assert!(original.content_in_config().is_empty());
    assert_eq!(e.compose(changed.document()).unwrap().content_in_config(), std::slice::from_ref(warning));
    preset["checks"]["contentInConfig"]["allow"] = json!(["the wide sea"]);
    let replacement = changed.document().with_config(preset).unwrap();
    assert!(e.compose(&replacement).unwrap().content_in_config().is_empty());
    assert_eq!(body.content_in_config().len(), 1);
}

#[test]
fn label_review_preserves_scalar_boundaries_and_caps_paths_per_owner() {
    use postext_engine::config::{ContentRule, content_in_config, design_text_literal};
    let text = format!("{} 🌊 The next lesson", "𠮷".repeat(38));
    let design = json!({"elements": vec![json!({"kind":"text","content":text}); 11]});
    let mut preset = json!({"pageTemplates":[{"id":"art","variants":{
        "verso":{"decoration":design},"recto":{"footer":design}
    }}]});
    let findings = content_in_config(&preset, &Value::Null);
    let [w] = findings.as_slice() else { panic!("expected one template") };
    assert_eq!(w.elements.len(), 20);
    assert_eq!(w.count, 22);
    assert_eq!(w.value, "𠮷".repeat(38) + "…");
    assert_eq!(w.elements[0], "pageTemplates[0].variants.recto.footer.elements[0]");
    assert_eq!(w.elements[19], "pageTemplates[0].variants.verso.decoration.elements[8]");
    assert_eq!(design_text_literal("{{page}} x{label.y-z}y\\n{bad key}"), "{page} x y {bad key}");
    preset["checks"]["contentInConfig"]["enabled"] = json!(false);
    assert!(content_in_config(&preset, &Value::Null).is_empty());
    let rule = ContentRule::new(&preset, &json!({"author":["李白","杜甫"]}));
    assert_eq!(rule.evaluate("李白春杜甫").rest, "春");
    assert!(!rule.evaluate("一二三四五六七八").content);
    assert!(rule.evaluate("一二三四五六七八九").content);
}

fn card(id: &str, text: &str, top: usize) -> Value {
    let mut e = slot(text)["elements"][0].clone();
    e["id"] = json!(id);
    e["placement"] = placement(180, 34);
    e["placement"]["offset"]["y"] = pt(top);
    e["inlineMarks"] = json!(true);
    e
}

fn lesson() -> Value {
    let mut c = config();
    c["checks"] = json!({"contentInConfig":{"enabled":false}});
    c["headingStyles"][0]["header"] = json!({"elements":[
        card("kicker","First lesson",10),
        card("name","OCEAN",42),
        card("words","Follow the **water** and its course.",68),
        card("folio","Page {pageNumber}",130),
        card("total","{totalPages}",145)
    ]});
    c
}

#[test]
fn the_reading_sequence_belongs_to_the_single_hidden_opener() {
    use postext_engine::{Owner, vdt::SectionContent};
    let e = engine();
    let mut session = e.session(document("# Ocean {style=blue}", lesson())).unwrap();
    let first = session.compose().unwrap();
    let p = first.page(0).unwrap();
    let content = p.section_content().collect::<Vec<_>>();
    assert_eq!(content.len(), 3);
    assert!(matches!(content[1].1, SectionContent::Heading(1,t) if &*t.value=="OCEAN"));
    assert!(matches!(content[2].1, SectionContent::Paragraph(t) if t.spans.iter().any(|s|s.marks.bold)));
    assert_eq!(content[1].0.config_path(), "/headingStyles/0/header/elements/1");
    assert_eq!(first.reading_order().count(), 1);
    assert!(first.content_in_config().is_empty());
    let mut painted = Vec::new();
    first
        .paint(0, None, |command| {
            if let Command::Push(group) = command
                && let Owner::SectionElement(el, n) = group.owner
            {
                assert!(std::ptr::eq(p.running_at(n).unwrap(), el));
                painted.push(el.ordinal);
            }
            Ok(())
        })
        .unwrap();
    assert_eq!(painted, [0, 1, 2]);
    let changed = session.edit(Edit::new(&first, 0, 2..7, "Sea")).unwrap().snapshot;
    assert_eq!(changed.page(0).unwrap().section_content().count(), 0);
    let restored = session.edit(Edit::new(&changed, 0, 2..5, "Ocean")).unwrap().snapshot;
    assert_eq!(restored.page(0).unwrap().section_content().count(), 3);
    assert_eq!(p.section_content().count(), 3);
}

#[test]
fn furniture_ambiguous_titles_and_incomplete_text_keep_the_source_reading_order() {
    let e = engine();
    let only = "# Ocean {style=blue}";
    let count = |src: &str, settings: Value| {
        let v = e.compose(&document(src, settings)).unwrap();
        v.pages().map(|p| p.section_content().count()).sum::<usize>()
    };
    assert_eq!(count("# Ocean {style=blue}\n\nFlow text.", lesson()), 0);
    assert_eq!(count("# Ocean {style=blue}\n\n:::pagebreak\n\nMore.", lesson()), 3);
    assert_eq!(count("# Ocean {style=blue hidden=false}", lesson()), 0);
    let mut duplicate = lesson();
    duplicate["headingStyles"][0]["header"]["elements"][0] = card("another", "ocean", 10);
    assert_eq!(count(only, duplicate), 0);
    let mut same = lesson();
    same["headingStyles"][0]["header"]["elements"][1]["content"] = json!("{chapterTitle}");
    assert_eq!(count(only, same), 3);
    let mut limited = lesson();
    let elements = &mut limited["headingStyles"][0]["header"]["elements"];
    elements[0]["placement"]["anchor"]["to"] = json!("container");
    elements[2]["overflow"] = json!("clip");
    assert_eq!(count(only, limited.clone()), 0);
    let tail = &mut limited["headingStyles"][0]["header"]["elements"][2];
    tail["content"] = json!("A long line of words that cannot fit");
    tail["placement"] = placement(35, 20);
    tail["overflow"] = json!("ellipsis-end");
    assert_eq!(count(only, limited), 0);
}

#[cfg(feature = "publication")]
#[test]
fn publication_keeps_illustrated_lessons_and_omits_decorative_pictures() {
    use postext_engine::{CONFIG_VERSION, Chapter, Format, OpenOptions, vdt::SectionContent};
    let mut settings = lesson();
    let elements = settings["headingStyles"][0]["header"]["elements"].as_array_mut().unwrap();
    for decorative in [true, false] {
        elements.push(json!({"id":if decorative{"backdrop"}else{"artwork"},
            "kind":"image","resourceId":"art","decorative":decorative,"placement":placement(90,45)}));
    }
    let manifest = json!({"id":"lesson","name":"Lesson","version":2,"locale":"en","configVersion":CONFIG_VERSION,
        "config":settings,"chapters":[{"file":"0.md","title":""}],
        "resources":[{"id":"art","kind":"svg","typeId":"figure","altText":"A map of currents",
        "svg":{"fileId":"art.svg","width":120,"height":60}}]});
    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="120" height="60"><rect width="120" height="60" fill="blue"/></svg>"#;
    let book = OpenOptions::default()
        .from_parts(
            manifest,
            vec![Chapter::new("0.md", "", "# Ocean {style=blue}")],
            [("art.svg".into(), Arc::from(svg.as_slice()))].into(),
        )
        .unwrap();
    let view = engine().compose(&book).unwrap();
    let p = view.page(0).unwrap();
    assert_eq!(p.section_content().count(), 4);
    assert!(
        matches!(p.section_content().last().unwrap().1, SectionContent::Figure(alt) if &**alt=="A map of currents")
    );
    for mode in [Format::Html, Format::HtmlReflowable] {
        let html = String::from_utf8(view.export(mode).unwrap().bytes).unwrap();
        let body = words::joined(html.split_once("<body").unwrap().1);
        assert_eq!(body.matches("<h1 ").count(), 1);
        assert!(body.contains("<strong>water</strong>"), "{body}");
        assert!(body.contains("A map of currents"));
        if mode == Format::HtmlReflowable {
            assert_eq!(body.matches("<img ").count(), 1);
            assert!(!body.contains("Page 1"));
        }
    }
    for mode in [Format::Epub, Format::EpubFixed] {
        let publication = view.export(mode).unwrap();
        assert!(!publication.diagnostics.iter().any(|d| d.code == "missing-alt"));
    }
}

/// Pages of 220 by 210 points of text. The section has a narrower measure.
fn narrow() -> (Value, String) {
    let mut c = config();
    let page = json!({"left":pt(20),"right":pt(120)});
    c["headingStyles"].as_array_mut().unwrap().push(json!({"id":"narrow","numbered":false,"margins":page}));
    let p = "The river carries fine sand along the bank where the older houses stand and the road turns. ".repeat(3);
    let text = |n: usize| format!("{}\n\n", p.trim_end()).repeat(n);
    let source = format!("{}## Narrow {{style=narrow}}\n\n{}## Wide\n\n{}", text(1), text(6), text(6));
    (c, source)
}

/// 1.x sets a paragraph that opens such a page at the measure of the page
/// before, past the edge of its column. Here each line fits.
#[test]
fn a_section_that_starts_in_the_middle_of_a_page_has_the_next_one() {
    let (c, source) = narrow();
    let v = engine().compose(&document(&source, c)).unwrap();
    let widths: Vec<_> = v.pages().map(|p| p.columns[0].bounds.width).collect();
    let wide = widths[0];
    let after = widths.iter().position(|w| *w < wide).unwrap();
    assert_eq!(after, 1, "{widths:?}");
    // Once the ordinary heading has come, the page after it is wide again.
    let last = v.pages().position(|p| p.fragments.iter().any(|f| f.block.index == 8)).unwrap();
    assert!(widths[1..=last].iter().all(|w| *w == wide - 100.), "{widths:?}");
    assert!(widths[last + 1..].iter().all(|w| *w == wide) && widths.len() > last + 1, "{widths:?}");
    for (p, width) in v.pages().zip(&widths) {
        for l in p.fragments.iter().flat_map(|f| f.lines.iter()) {
            assert!(l.bounds.right() <= p.columns[0].bounds.x + width + 0.5, "{} on {}", l.line.text, p.index);
        }
    }
}

#[test]
fn an_edit_that_moves_a_section_to_another_page_equals_a_new_composition() {
    let (c, source) = narrow();
    let e = engine();
    let chapters = vec![Chapter::new("a.md", "", source.as_str()), Chapter::new("b.md", "", "After it.\n\nMore.")];
    let mut session = e.session(Document::book("Two", "en", chapters, c).unwrap()).unwrap();
    let mut v = session.compose().unwrap();
    assert_eq!(v.pages().last().unwrap().columns[0].bounds.width, v.page(0).unwrap().columns[0].bounds.width);
    let more = "One more sentence stands above the title of the section and pushes it down the page. ".repeat(9);
    let steps = [(0..0, more.as_str()), (0..more.len(), ""), (700..700, "few words "), (700..710, "")];
    for (at, text) in steps {
        v = session.edit(Edit::new(&v, 0, at, text)).unwrap().snapshot;
        fresh(&e, &v);
    }
}

/// A page of 120 by 90 mm.
fn small(layout: Value) -> Value {
    let mm = |n: usize| json!({"unit":"mm","value":n});
    json!({"page":{"sizePreset":"custom","dpi":100,"width":mm(120),"height":mm(90),
      "margins":{"top":mm(12),"bottom":mm(12),"left":mm(12),"right":mm(12)}},
      "layout":layout,"bodyText":{"fontFamily":"Open Sans","fontSize":pt(9),"lineHeight":pt(12)},
      "headings":{"fontFamily":"Open Sans"},
      "headingStyles":[{"id":"s","breakBefore":{"enabled":false},"margins":{"left":mm(25)}}]})
}

/// The text that a section sets on the open page has the measure of that
/// page. An edit in it cannot start from the measure of the section.
#[test]
fn an_edit_in_the_first_lines_of_a_section_keeps_the_measure_of_the_page() {
    let e = engine();
    let p = "nets houses in nets in in of nets of houses houses river river of a river nets gulls stone houses houses a \
        tide river river valley a valley stone over houses the tide in tide river nets the stone houses tide tide \
        houses valley over a over in a of gulls in river nets gulls valley tide tide the a.";
    let source = format!("{p}\n\n## Sec {{style=s}}\n\n{p}");
    let chapters = vec![
        Chapter::new("a.md", "", source.as_str()),
        Chapter::new("b.md", "", "## Next\n\n## Sec {style=s}\n\n# Head\n\nMore."),
    ];
    let mut session =
        e.session(Document::book("Two", "en", chapters, small(json!({"layoutType":"single"}))).unwrap()).unwrap();
    let mut v = session.compose().unwrap();
    for back in [8, 60, 130, 200] {
        let at = source.len() - back;
        v = session.edit(Edit::new(&v, 0, at..at, "in")).unwrap().snapshot;
        fresh(&e, &v);
    }
}

/// Only the first line of the next chapter is read when one chapter is set
/// again. A section further on in it does not count.
#[test]
fn an_edit_leaves_out_the_sections_of_the_next_chapter() {
    let (c, source) = narrow();
    let e = engine();
    let own = format!("## Narrow {{style=narrow}}\n\n{}", source.split("## Narrow").next().unwrap().repeat(4));
    let next = "- One item\n- Another item\n\n:::pagebreak\n\n## Narrow {style=narrow}\n\n";
    let chapters = vec![Chapter::new("a.md", "", own.as_str()), Chapter::new("b.md", "", next)];
    let mut session = e.session(Document::book("Two", "en", chapters, c).unwrap()).unwrap();
    let mut v = session.compose().unwrap();
    let start = own.find("The river").unwrap();
    for (at, text) in [(start + 60, "few words "), (start, "# Title\n\n"), (start + 90, "one more ")] {
        v = session.edit(Edit::new(&v, 0, at..at, text)).unwrap().snapshot;
        fresh(&e, &v);
    }
}

/// A refused trial used to leave the lines of the wide column in a
/// paragraph placed in both.
#[test]
fn a_refused_trial_puts_back_the_lines_of_a_side_column() {
    let words = "gulls houses stone in of stone in the gulls of stone over houses houses nets valley houses tide \
        stone stone river of stone houses in houses a houses over of a over nets of valley river river tide valley \
        tide gulls of the over gulls a valley nets valley gulls nets valley";
    let mut c = small(json!({"layoutType":"oneAndHalf","writingMode":"vertical-rl"}));
    c["direction"] = json!("rtl");
    c["headings"]["balancing"] = json!({"enabled":true});
    let v = engine().compose(&document(&format!("{words}.\n\n## Next\n\nStone."), c)).unwrap();
    let own = v.pages().flat_map(|p| p.fragments.iter()).filter(|f| f.block.index == 0);
    let set: Vec<_> = own.flat_map(|f| f.lines.iter()).flat_map(|l| l.line.text.split_whitespace()).collect();
    assert_eq!(set.join(" ").replace("- ", ""), format!("{words}."));
}

#[test]
fn section_margins_that_cannot_fit_a_new_trim_use_the_page_on_that_axis() {
    let source = "# Cover {style=blue}\n\nCover words.";
    let e = engine();
    let mut c = config();
    let own = json!({"left":pt(65),"right":pt(5),"top":pt(200),"bottom":pt(22)});
    c["headingStyles"][0]["margins"] = own.clone();
    let v = e.compose(&document(source, c.clone())).unwrap();
    let area = v.page(0).unwrap().content;
    assert_eq!((area.x, area.width), (65., 230.));
    assert_eq!((area.y, area.height), (25., 159.));
    assert_eq!(v.document().config()["headingStyles"][0]["margins"], own);
    let notices = v.setting_notices();
    let top = notices.iter().find(|n| n.path == "headingStyles[0].margins.top").unwrap();
    assert_eq!((top.value.as_str(), top.used.as_str()), ("200pt", "25pt"));
    assert_eq!(notices.iter().filter(|n| n.path.contains(".margins.")).count(), 2);
    assert!(v.diagnostics().iter().any(|d| d.message.contains("headingStyles[0].margins.top")));
    c["page"]["height"] = pt(400);
    let v = e.compose(&document(source, c.clone())).unwrap();
    assert_eq!(v.page(0).unwrap().content.y, 200.);
    assert!(!v.setting_notices().iter().any(|n| n.path.contains(".margins.")));
    c["headingStyles"][0]["margins"] = json!({"left":pt(294),"top":pt(40)});
    let v = e.compose(&document(source, c.clone())).unwrap();
    let area = v.page(0).unwrap().content;
    assert_eq!((area.x, area.width, area.y), (20., 260., 40.));
}

#[test]
fn invalid_page_or_section_geometry_still_fails() {
    let e = engine();
    let source = "# Cover {style=blue}\n\nCover words.";
    let mut c = config();
    c["page"]["margins"]["top"] = pt(200);
    let fails = |c| Document::markdown(source).with_config(c).and_then(|d| e.compose(&d)).is_err();
    assert!(fails(c));
    let mut c = config();
    c["headingStyles"][0]["margins"] = json!({"left":pt(350),"right":{"value":15,"unit":"xyz"}});
    assert!(fails(c));
    let mut c = config();
    c["headingStyles"][0]["margins"] = json!({"left":pt(350)});
    c["headingStyles"][0]["layout"] = json!({"layoutType":"double","gutterWidth":pt(350)});
    assert!(fails(c));
}
