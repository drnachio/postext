use postext_engine::{
    BlockKind, CONFIG_VERSION, Chapter, Document, Engine, OpenOptions, ResourceField, Result, vdt::LineRole,
};
use serde_json::json;
use std::sync::Arc;

const LATIN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");

fn engine() -> Engine {
    let mut e = Engine::new();
    for family in ["EB Garamond", "Lora", "Open Sans"] {
        e.register_font(family, LATIN).unwrap();
    }
    e
}
fn book(sources: &[&str]) -> Result<Document> {
    placed_book(sources, "here")
}

fn placed_book(sources: &[&str], position: &str) -> Result<Document> {
    let chapters = sources.iter().enumerate().map(|(i, s)| Chapter::new(format!("{i}.md"), "", *s)).collect::<Vec<_>>();
    let manifest = json!({"id":"test","name":"Test","version":2,"locale":"en","configVersion":CONFIG_VERSION,
        "chapters":chapters.iter().map(|c|json!({"file":c.file.as_ref(),"title":""})).collect::<Vec<_>>(),
        "resources":[{"id":"map","kind":"bitmap","typeId":"figure","altText":"Original alt","caption":"Catalog",
            "note":"Credit","listCaption":"Short","placement":{"position":position},
            "anchors":[{"id":"sea","x":0.2,"y":0.5}],"bitmap":{"fileId":"map.png","width":120,"height":60,
            "resolution":150,"format":"png"}}]});
    OpenOptions::default().from_parts(manifest, chapters, Default::default())
}

#[test]
fn words_follow_source_order_and_never_erase_the_shared_picture() -> Result<()> {
    let a = r#"::resource{id="map"}

:::figure{resource=" map " caption="ignored" listCaption="fallback" alt="Mapa 🧭"}
::caption[old]
::caption[**River** [a\]b]]{short="River"}
:::label{at="sea"}
::alt[not the figure]
:::
::note[]
:::

:::figure{resource="map" note="late note" caption="Second"}
:::
"#
    .replace('\n', "\r\n");
    let b = ":::figure{resource=\"map\" alt=\"\" caption=\"Second\" listCaption=\"S\"}\n:::\n";
    let doc = book(&[&a, b])?;
    let chapter = doc.parse(0)?;
    assert_eq!(chapter.len(), 3);
    let shown = chapter.figure_words("map").unwrap();
    assert_eq!(shown.owner.index, 1);
    let first = chapter.block(1).unwrap().figure.as_ref().unwrap();
    let later = chapter.block(2).unwrap().figure.as_ref().unwrap();
    assert!(Arc::ptr_eq(first.authored.as_ref().unwrap(), later.displayed.as_ref().unwrap()));
    assert_eq!(later.authored.as_ref().unwrap().caption.as_ref().unwrap().text.as_ref(), "Second");
    for field in [ResourceField::Alt, ResourceField::Caption, ResourceField::Note] {
        let w = shown.word(field).unwrap();
        let start = chapter.range(1).unwrap().start.utf16;
        let s = &doc.chapter(0).unwrap().source;
        let offset = |n| s.at_utf16(start + n).unwrap().utf8;
        assert_eq!(&a[offset(w.source.start)..offset(w.source.end)], w.text.as_ref());
    }
    for block in chapter.blocks() {
        let r = doc.block_resource(block).unwrap();
        assert_eq!(r["caption"], r#"**River** [a\]b]"#);
        assert_eq!(r["altText"], "Mapa 🧭");
        assert_eq!(r["note"], "");
        assert_eq!(r["listCaption"], "River");
        assert_eq!(r["bitmap"]["width"], 120);
        assert_eq!(r["anchors"][0]["id"], "sea");
    }
    assert_eq!(chapter.diagnostics.len(), 1);
    let conflict = &chapter.diagnostics[0];
    assert_eq!(conflict.code, "figureWordsShared");
    assert!(conflict.message.contains("caption, note"));
    let at = conflict.source.unwrap();
    assert_eq!(&a[at.start.utf8..at.end.utf8], "late note");
    let ch2 = doc.parse(1)?;
    let alternate = doc.block_resource(ch2.block(0).unwrap()).unwrap();
    assert_eq!(alternate["caption"], "Second");
    assert_eq!(alternate["listCaption"], "S");
    assert_eq!(alternate["note"], "Credit");
    assert_eq!(alternate["altText"], "");
    assert_eq!(doc.resource("map").unwrap().metadata()["caption"], "Catalog");
    Ok(())
}

#[test]
fn one_group_wins_even_when_the_later_figure_adds_a_field() -> Result<()> {
    let md = r#":::figure{resource="map"}
:::
:::figure{resource="map"}
::alt[Mapa]
:::
:::figure{resource="map" alt="Mapa"}
:::
:::figure{resource="map"}
::caption[No]
:::
:::figure{resource="missing"}
::caption[Missing]
:::
"#;
    let doc = book(&[md])?;
    let ch = doc.parse(0)?;
    assert_eq!(ch.diagnostics.len(), 1);
    assert_eq!(ch.figure_words("map").unwrap().owner.index, 1);
    assert_eq!(doc.block_resource(ch.block(3).unwrap()).unwrap()["caption"], "Catalog");
    assert!(matches!(ch.block(4).unwrap().kind, BlockKind::Resource(_)));
    assert!(doc.block_resource(ch.block(4).unwrap()).is_none());
    let view = engine().compose(&doc)?;
    assert!(view.diagnostics().iter().any(|d| d.code == "missing-resource"));
    assert!(view.diagnostics().iter().any(|d| d.code == "figureWordsShared"));
    assert_eq!(view.page(0).unwrap().images().next().unwrap().alt.as_ref(), "Mapa");
    assert!(
        view.pages().flat_map(|p| p.lines()).any(|(_, l)| l.role == LineRole::Caption && l.text().contains("Catalog"))
    );
    Ok(())
}

#[test]
fn markdown_legends_use_chapter_carets_in_every_occurrence() -> Result<()> {
    use postext_engine::{Affinity, Edit, Motion, Position, ResourceTarget, Selection, Target};
    let text = "::resource{id=\"map\"}\n\n:::figure{resource=\"map\" alt=\"Río\"}\n::caption[The **river** bends.]\n::note[An editor.]\n:::\n";
    let doc = book(&[text])?;
    let e = engine();
    let mut session = e.session(doc)?;
    let v = session.compose()?;
    let at = text.find("river").unwrap();
    let start = Position::new(0, at);
    let caret = v.caret(start, Affinity::Downstream).unwrap();
    assert_eq!(caret.position(), start);
    assert_eq!(caret.block.index, 1);
    assert_eq!(v.move_caret(caret, Motion::Next)?.caret.position().byte, at + 1);
    let selected = Selection::new(start, Position::new(0, at + 5));
    let regions = v.highlights(&[selected])?;
    assert_eq!(regions.len(), 2, "{regions:?}");
    assert_eq!(regions, v.visible_highlights(&[selected], 0..v.page_count())?);
    let target = ResourceTarget::new("map", ResourceField::Caption);
    assert!(v.visible_resource_highlights(&target, 0..3, 0..v.page_count())?.is_empty());
    for r in &regions {
        let p = r.bounds.center();
        let hit = v.hit_test(r.location.page, p).unwrap();
        let Target::Text(c) = hit.target else { panic!("{hit:?}") };
        assert_eq!(hit.block, caret.block);
        assert!(hit.source.start.utf8 <= at && at + 5 <= hit.source.end.utf8);
        assert!((at..=at + 5).contains(&c.position().byte));
        assert_eq!(v.chapter_position_at(r.location.page, p), Some(c.position()));
        assert!(v.resource_target(c.line).is_none());
        assert!(v.resource_caret_at(r.location.page, p).is_none());
        assert!(v.resource_caret(r.location, ResourceField::Caption, 0, Affinity::Downstream).is_none());
        let f = v.fragment(r.location).unwrap();
        let alt = v.figure_source(f, ResourceField::Alt).unwrap();
        assert_eq!(&text[alt.start.utf8..alt.end.utf8], "Río");
    }
    let note = text.find("editor").unwrap();
    let p = Position::new(0, note);
    assert_eq!(v.caret(p, Affinity::Downstream).unwrap().position(), p);
    let new = session.edit(Edit::new(&v, 0, at..at + 5, "water"))?.snapshot;
    assert!(new.pages().eq(e.compose(new.document())?.pages()));
    assert_eq!(new.pages().flat_map(|p| p.lines()).filter(|(_, l)| l.text().contains("water")).count(), 2);
    assert_eq!(new.document().resource("map").unwrap().text(ResourceField::Caption), Some("Catalog"));
    assert_eq!(v.pages().flat_map(|p| p.lines()).filter(|(_, l)| l.text().contains("river")).count(), 2);
    Ok(())
}

fn inset_page(mode: &str, frame: &str, dir: &str, height: serde_json::Value) -> Result<Document> {
    let source = "::::page{template=p}\n:::figure{resource=\"map\" slot=\"picture\"}\n::caption[The river.]\n::note[]\n:::\n::::";
    let px = |value| json!({"value":value,"unit":"px"});
    let config = json!({
        "page":{"width":px(1000),"height":px(1400),"margins":{"top":px(54),"bottom":px(76),
            "left":px(90),"right":px(40),"mirror":true}},
        "layout":{"layoutType":"single","writingMode":mode},"direction":dir,
        "bodyText":{"fontFamily":"EB Garamond","fontSize":px(32),"lineHeight":px(42)},
        "resourceTypes":[{"id":"figure","name":"Map","shortLabel":"","numberingTemplate":"","captionPrefix":""}],
        "pageTemplates":[{"id":"p","frames":[{"name":"picture","writingMode":frame,"width":px(360),"height":height,
            "padding":{"left":px(13),"right":px(17),"top":px(7),"bottom":px(11)}}]}]
    });
    book(&[source])?.with_config(config)
}

#[test]
fn upright_figures_retain_physical_hits_and_source_when_page_axes_change() -> Result<()> {
    use postext_engine::{Rect, Target};
    let e = engine();
    let horizontal = "horizontal-tb";
    let vertical = "vertical-rl";
    let height = json!({"value":280,"unit":"px"});
    for (mode, frame, dir, h, area) in [
        (horizontal, horizontal, "ltr", height.clone(), Rect::new(103., 61., 240., 120.)),
        (horizontal, horizontal, "rtl", height.clone(), Rect::new(657., 61., 240., 120.)),
        (vertical, vertical, "ltr", height.clone(), Rect::new(663., 67., 240., 120.)),
        (vertical, vertical, "ltr", json!("auto"), Rect::new(663., 67., 240., 120.)),
        (horizontal, vertical, "ltr", height.clone(), Rect::new(203., 67., 240., 120.)),
        (horizontal, vertical, "rtl", height.clone(), Rect::new(663., 67., 240., 120.)),
        (vertical, horizontal, "ltr", height.clone(), Rect::new(643., 61., 240., 120.)),
    ] {
        let d = inset_page(mode, frame, dir, h)?;
        let view = e.compose(&d)?;
        let p = view.page(0).unwrap();
        let image = p.images().next().unwrap();
        assert_eq!(image.bounds, area, "{mode} {frame} {dir}");
        assert_eq!(view.hit_test(0, area.center()).unwrap().target, Target::Image);
        let style = &view.styles().page;
        let flow = style.page_to_flow(p.trim);
        assert_eq!(style.flow_to_page(p.trim).bounds(flow.bounds(area)), area);
        let (f, caption) = p.lines().find(|(_, l)| l.role == LineRole::Caption).unwrap();
        let point = f.transform.apply(caption.advance_bounds().center());
        let target = view.hit_test(0, point).unwrap();
        assert!(matches!(target.target, Target::Text(_)), "{mode} {frame} {dir}");
        let span = view.figure_source(f, ResourceField::Caption).unwrap();
        let pos = view.chapter_position_at(0, point).unwrap();
        assert!((span.start.utf8..=span.end.utf8).contains(&pos.byte));
        assert_eq!(d.chapter(0).unwrap().source.slice(span.bytes())?, "The river.");
    }
    Ok(())
}

#[test]
fn own_line_is_generated_while_caption_and_note_keep_their_source() -> Result<()> {
    use postext_engine::{Affinity, Brush, Color, Command, Path, Position, Selection};
    let text = ":::figure{resource=\"map\"}\n::caption[The **river**.]\n::note[An editor.]\n:::\n";
    let px = |value| json!({"value":value,"unit":"px"});
    let config = json!({
        "locale":"ja-JP", "bodyText":{"fontFamily":"EB Garamond","fontSize":px(20),"lineHeight":px(28)},
        "layout":{"layoutType":"single"},
        "resourceTypes":[{"id":"figure","name":"Map","shortLabel":"M.","numberingTemplate":"{n}",
            "captionPrefix":"Map","captionStyle":{"color":"#010203","fontSize":px(40),
                "align":"center","position":"above","gap":px(9),"note":{"italic":true}}}],
        "captionStyle":{"labelLine":"own","labelAlign":"right","labelBold":false,"labelColor":"#319975",
            "backgroundEnabled":true,"background":"#e7e8e9","padding":px(11)}
    });
    let doc = book(&[text])?.with_config(config)?;
    let v = engine().compose(&doc)?;
    let page = v.page(0).unwrap();
    let mut lines = page.lines();
    let (f, label) = lines.next().unwrap();
    let (_, desc) = lines.next().unwrap();
    let (_, note) = lines.next().unwrap();
    let &(band, fill) = f.caption_background.as_deref().unwrap();
    assert_eq!(fill, Color::rgb(231, 232, 233));
    assert_eq!(label.text(), "Map1");
    assert_eq!(label.line.source, 0..0);
    assert_eq!(desc.text(), "The river.");
    assert_eq!(note.role, LineRole::ResourceNote);
    assert_eq!(note.text(), "An editor.");
    assert_eq!(f.caption.as_ref().unwrap().original(desc.line.plain.start), Some(0));
    assert!(label.line.runs.iter().all(|r| r.color == Color::rgb(49, 153, 117)));
    assert!(desc.line.runs.iter().all(|r| r.color == Color::rgb(1, 2, 3) && r.size == 40.));
    assert!(note.line.runs.iter().all(|r| r.color == Color::rgb(1, 2, 3) && r.size == 34. && r.italic));
    let image = page.images().next().unwrap();
    assert!((image.bounds.y - band.bottom() - 9.).abs() < 1e-6);
    assert!((label.advance_bounds().right() + 11. - band.right()).abs() < 1e-6);
    assert!((label.bounds.y - band.y - 11.).abs() < 1e-6);
    assert!((desc.advance_bounds().center().x - band.center().x).abs() < 1e-6);
    assert!((desc.bounds.bottom() + 11. - band.bottom()).abs() < 1e-6);
    assert!(note.bounds.y > image.bounds.bottom());
    let mut fills = vec![];
    v.paint(0, None, |cmd| {
        if let Command::Path(Path::Rect(rect), Brush::Fill(color, _)) = cmd
            && color == fill
        {
            fills.push(rect);
        }
        Ok(())
    })?;
    assert_eq!(fills, [band]);
    for (word, line) in [("river", desc), ("editor", note)] {
        let start = Position::new(0, text.find(word).unwrap());
        assert_eq!(v.caret(start, Affinity::Downstream).unwrap().position(), start);
        let selected = Selection::new(start, Position::new(0, start.byte + word.len()));
        let regions = v.highlights(&[selected])?;
        assert_eq!(regions.len(), 1);
        assert!(line.advance_bounds().intersects(regions[0].bounds));
        assert!(!label.advance_bounds().intersects(regions[0].bounds));
    }
    Ok(())
}

#[test]
fn explicit_note_metrics_and_colour_survive_type_overrides() -> Result<()> {
    let source = "::resource{id=\"map\"}";
    let doc = book(&[source])?.with_config(json!({
        "bodyText":{"fontFamily":"EB Garamond"},
        "captionStyle":{"fontSize":{"value":12,"unit":"pt"},"note":{
            "fontSize":{"value":16,"unit":"px"},"lineHeight":{"value":21,"unit":"px"},"color":"#102030"}},
        "resourceTypes":[{"id":"figure","captionPrefix":"Figure","numberingTemplate":"{n}",
            "captionStyle":{"fontSize":{"value":10,"unit":"pt"},"color":"#012345","labelNumberGap":"-","labelSeparator":" / "}}]
    }))?;
    let v = engine().compose(&doc)?;
    let mut lines = v.page(0).unwrap().lines();
    let (f, cap) = lines.next().unwrap();
    let (_, note) = lines.next().unwrap();
    assert_eq!(cap.text(), "Figure-1 / Catalog");
    assert!(cap.line.runs.iter().all(|r| r.color == postext_engine::Color::rgb(1, 35, 69)));
    assert!(f.caption_background.is_none());
    assert_eq!(note.bounds.height, 21.);
    assert!(note.line.runs.iter().all(|r| r.size == 16. && r.color == postext_engine::Color::rgb(16, 32, 48)));
    Ok(())
}
#[test]
fn catalog_revisions_preserve_target_numbers_without_inventing_caption_text() -> Result<()> {
    let source = "See :ref{id=\"map\"}.\n\n::resource{id=\"map\"}";
    let book = book(&[source])?;
    let e = engine();
    let partial = json!({"resourceTypes":[{"id":"figure","name":"Panel","captionPrefix":""}]});
    let first = book.with_config(partial.clone())?;
    let snapshot = e.compose(&first)?;
    let target = snapshot.reference_target("fig:map").unwrap();
    assert_eq!(&*target.number, "1");
    assert_eq!(&*target.title, "Catalog");
    assert!(target.label.is_empty());
    assert_eq!(first.config(), &partial);
    assert_eq!(first.manifest(), book.manifest());
    let lines = |s: &postext_engine::Snapshot| {
        s.pages().flat_map(|p| p.lines()).map(|(_, l)| l.text().to_owned()).collect::<Vec<_>>()
    };
    let original = lines(&snapshot);
    assert_eq!(original, ["See Panel\u{a0}1.", "Catalog", "Credit"]);
    let second = first.with_config(
        json!({"resourceTypes":[{"id":"figure","name":"Map","captionPrefix":"Pl.  ","numberingTemplate":""}]}),
    )?;
    let without_number = e.compose(&second)?;
    assert_eq!(lines(&without_number), ["See Map.", "Pl. Catalog", "Credit"]);
    assert_eq!(&*without_number.reference_target("map").unwrap().label, "Pl.");
    assert!(without_number.reference_target("map").unwrap().number.is_empty());
    let missing = second.with_config(json!({"resourceTypes":[]}))?;
    let no_type = e.compose(&missing)?;
    assert_eq!(lines(&no_type), ["See ?.", "Catalog", "Credit"]);
    assert_eq!(target.block, no_type.reference_target("map").unwrap().block);
    assert_eq!(lines(&e.compose(&first)?), original);
    assert_eq!(lines(&snapshot), original);
    Ok(())
}

#[test]
fn resource_counter_resets_follow_the_named_heading_and_its_ancestors() -> Result<()> {
    let source = "# One\n\n## North\n\n::resource{id=\"a\"}\n\n### Hill\n\n::resource{id=\"b\"}\n\n## South\n\n::resource{id=\"c\"}\n\n# Two\n\n::resource{id=\"d\"}";
    let resources = ["a", "b", "c", "d"].map(|id| {
        json!({"id":id,"typeId":"plate","kind":"svg","caption":"Map.",
        "placement":{"position":"here"},"svg":{"fileId":"map.svg","width":120,"height":60}})
    });
    let manifest = json!({"id":"test","name":"Test","version":2,"locale":"en","configVersion":CONFIG_VERSION,
        "chapters":[{"file":"a.md","title":""}],"resources":resources});
    let book =
        OpenOptions::default().from_parts(manifest, vec![Chapter::new("a.md", "", source)], Default::default())?;
    let e = engine();
    for (level, expected) in [
        ("never", ["1", "2", "3", "4"]),
        ("h1", ["1", "2", "3", "1"]),
        ("h2", ["1", "2", "1", "1"]),
        ("h3", ["1", "1", "1", "1"]),
    ] {
        let d = book.with_config(
            json!({"resourceTypes":[{"id":"plate","name":"Plate","numberingTemplate":"{n}","resetOn":level}]}),
        )?;
        let s = e.compose(&d)?;
        assert_eq!(["a", "b", "c", "d"].map(|k| s.reference_target(k).unwrap().number.as_ref()), expected, "{level}");
    }
    Ok(())
}

#[test]
fn the_first_placement_owns_the_number_on_both_sides_of_a_reference() -> Result<()> {
    let source = "Read :ref{id=\"map\" style=page}.\n\n:::pagebreak\n\n::resource{id=\"map\"}\n\n:::pagebreak\n\nSee :ref{id=\"fig:map\" style=pageNumber}.\n\n::resource{id=\"map\"}";
    let doc = book(&[source])?.with_config(json!({"layout":{"layoutType":"single"},
        "resourceTypes":[{"id":"figure","name":"map","shortLabel":"mp."}]}))?;
    let e = engine();
    let view = e.compose(&doc)?;
    let loc = view.reference_location("#fig:map").unwrap();
    assert_eq!(loc.page, 1);
    assert_eq!(Some(loc), view.reference_location("map"));
    assert_eq!(view.fragment(loc).unwrap().anchor.as_deref(), Some("map"));
    assert_eq!(view.reference_page("map").unwrap().label.as_ref(), "2");
    assert_eq!(view.statistics().passes, 1);
    let lines = view.pages().flat_map(|p| p.lines()).map(|(_, l)| l.text().to_owned()).collect::<Vec<_>>();
    assert!(lines.contains(&"Read mp.\u{a0}1.".into()), "{lines:?}");
    assert!(lines.contains(&"See mp.\u{a0}1.".into()), "{lines:?}");

    let unplaced = e.compose(&book(&["Read :ref{id=\"fig:map\"}."])?)?;
    assert!(unplaced.reference_target("map").is_some());
    assert!(unplaced.reference_location("map").is_none());
    assert!(unplaced.reference_page("#fig:map").is_none());
    Ok(())
}

#[test]
fn an_inline_destination_belongs_to_the_text_even_if_it_calls_a_later_figure() -> Result<()> {
    let source = "An introduction to our trip round the islands and the cliffs of the northern sea.\n\n:index{term=Maps}The :anchor{#topic}coast is shown in :ref{id=map}.\n\nMore text.\n\n:::index\n:::";
    let pt = |n: u32| json!({"unit":"pt","value":n});
    let config = json!({"layout":{"layoutType":"single"},
        "page":{"dpi":72,"width":pt(230),"height":pt(196),
            "margins":{"top":pt(16),"left":pt(16),"bottom":pt(16),"right":pt(16)}},
        "bodyText":{"fontFamily":"EB Garamond","fontSize":pt(11),"lineHeight":pt(15),"snapToGrid":false},
        "header":{"elements":[]},"footer":{"elements":[]}});
    let manifest = json!({"id":"book","name":"Islands","version":2,"locale":"en","configVersion":CONFIG_VERSION,
        "config":config, "chapters":[{"file":"islands.md","title":""}],
        "resources":[{"id":"map","kind":"svg","typeId":"figure","altText":"Sea","caption":"The coast",
            "placement":{"position":"top","span":"page"},"svg":{"fileId":"coast.svg","width":120,"height":72}}]});
    let chapter = Chapter::new("islands.md", "", source);
    let doc = OpenOptions::default().from_parts(manifest, vec![chapter], Default::default())?;
    let view = engine().compose(&doc)?;
    let figure = view.reference_location("map").unwrap();
    let mark = view.reference_location("index-mark-1-2").unwrap();
    assert_eq!(view.fragment(figure).unwrap().block, view.fragment(mark).unwrap().block);
    assert_eq!(view.fragment(figure).unwrap().role, postext_engine::vdt::Role::Figure);
    assert_eq!(view.fragment(mark).unwrap().role, postext_engine::vdt::Role::Paragraph);
    assert_eq!(view.reference_location("#topic"), Some(mark));
    assert!(mark.page < figure.page, "{mark:?} and {figure:?}");
    assert_eq!(view.document_tree()["indexMarks"][0]["pageIndex"], mark.page);
    Ok(())
}

#[test]
fn the_first_citation_places_a_float_even_when_a_later_chapter_names_it() -> Result<()> {
    let source = "# Coast\n\nSee :ref{id=\"fig:map\"}.";
    let next = "# Islands\n\n::resource{id=\"map\"}\n\nSome islands.";
    let engine = engine();
    let mut session = engine.session(placed_book(&[source, next], "top")?)?;
    let mut view = session.compose()?;
    let owner = |view: &postext_engine::Snapshot| {
        let loc = view.reference_location("map").unwrap();
        let fragment = view.fragment(loc).unwrap();
        assert_eq!(fragment.role, postext_engine::vdt::Role::Figure);
        assert_eq!(
            view.pages().flat_map(|p| p.fragments.iter()).filter(|f| f.anchor.as_deref() == Some("map")).count(),
            1
        );
        fragment.block.chapter
    };
    assert_eq!(owner(&view), 0);
    assert_eq!(owner(&engine.compose(&book(&[source, next])?)?), 1);
    let at = source.find("See").unwrap();
    let mut end = source.len();
    for (replacement, expected) in [("A walk.", 1), (&source[at..], 0)] {
        view = session.edit(postext_engine::Edit::new(&view, 0, at..end, replacement))?.snapshot;
        end = at + replacement.len();
        let clean = engine.compose(view.document())?;
        assert_eq!(owner(&clean), expected);
        assert_eq!(owner(&view), expected);
        assert!(view.pages().eq(clean.pages()));
    }
    Ok(())
}
