//! The effective design role selects elements before measurement and publication.
use postext_engine::{
    CancellationToken, DesignRole, Document, Edit, Engine, Page, Snapshot,
    vdt::{Decoration, PageRole, RunningOwner},
};
use serde_json::{Value, json};

fn engine() -> Engine {
    let mut e = Engine::new();
    let font = include_bytes!("../../../../apps/web/public/fonts/Lora-Regular.ttf");
    for name in ["Lora", "EB Garamond", "Open Sans"] {
        e.register_font(name, &font[..]).unwrap();
    }
    e
}
fn book(raw: &str, config: Value) -> Document {
    Document::markdown(raw).with_config(config).unwrap()
}
fn header(page: &Page) -> Vec<&str> {
    page.decorations
        .iter()
        .filter_map(|d| match d {
            Decoration::Text(l) => Some(l.text()),
            _ => None,
        })
        .collect()
}
fn mark(text: &str, role: &str) -> Value {
    json!({"kind":"text","id":text,"content":text,"pages":role,"fontFamily":"Lora",
           "placement":{"anchor":{"to":"page","edge":"top-left"}}})
}
fn config() -> Value {
    json!({"layout":{"layoutType":"single"},
        "header":{"elements":[mark("Open","opener"),mark("Body","body"),mark("Part","part"),
            mark("Blank","blank"),mark("Plate","plate"),mark("Island","island"),mark("Every","all")]},
        "footer":{"elements":[]}})
}
fn roles(view: &Snapshot) -> Vec<DesignRole<'_>> {
    assert_eq!(view.design_role(view.page_count()), None);
    view.pages().map(|p| view.design_role(p.index).unwrap()).collect()
}

#[test]
fn empty_separators_and_dividers_keep_physical_identity() {
    use DesignRole::*;
    let e = engine();
    let empty = e.compose(&book("", config())).unwrap();
    assert_eq!(roles(&empty), [Blank]);
    assert_eq!(empty.page(0).unwrap().role, PageRole::Body);
    assert_eq!(empty.page(0).unwrap().blank_reason, None);
    assert_eq!(header(empty.page(0).unwrap()), ["Blank", "Every"]);
    let view = e.compose(&book("First.\n\n# Second\n\nText.", config())).unwrap();
    assert_eq!(roles(&view), [Body, Blank, Opener]);
    let padding = view.page(1).unwrap();
    assert_eq!(padding.role, PageRole::Blank);
    assert!(padding.blank_reason.is_some());
    assert_eq!(header(padding), ["Blank", "Every"]);
    assert_eq!(header(view.page(2).unwrap()), ["Open", "Every"]);
    let part = e.compose(&book(":::part{number=\"III\" title=\"Islands\"}\n:::\n\nText.", config())).unwrap();
    assert_eq!(roles(&part), [Part, Body]);
    assert_eq!(header(part.page(0).unwrap()), ["Part", "Every"]);
    assert_eq!(header(part.page(1).unwrap()), ["Body", "Every"]);
}

#[test]
fn the_authored_heading_level_selects_surviving_slots_before_content_attribution() {
    let mut c = config();
    c["headings"] = json!({"levels":[{"level":2,"span":"column","breakBefore":{"enabled":false}}]});
    c["headingStyles"] = json!([{"id":"local","hidden":true,"span":"page","numbered":false,
       "header":{"elements":[mark("Ghost","body"),mark("Sea","opener"),mark("Every","all")]}}]);
    let raw = "## Sea {style=local}";
    let mut session = engine().session(book(raw, c)).unwrap();
    let old = session.compose().unwrap();
    assert_eq!(roles(&old), [DesignRole::Opener]);
    let page = old.page(0).unwrap();
    assert!(page.fragments[0].hidden);
    assert_eq!(header(page), ["Sea", "Every"]);
    assert_eq!(page.running.iter().map(|r| r.ordinal).collect::<Vec<_>>(), [1, 2]);
    assert!(page.running.iter().all(|r| r.owner == RunningOwner::Heading(0)));
    assert_eq!(page.section_content().count(), 2);
    let at = raw.find(" {").unwrap();
    let next = session.edit(Edit::new(&old, 0, at..raw.len(), "")).unwrap().snapshot;
    assert_eq!(roles(&next), [DesignRole::Body]);
    assert_eq!(header(next.page(0).unwrap()), ["Body", "Every"]);
    assert_eq!(roles(&old), [DesignRole::Opener]);
    assert!(next.pages().eq(engine().compose(next.document()).unwrap().pages()));
}

#[test]
fn inherited_roles_side_overrides_and_plates_filter_before_early_delivery() {
    let mut c = config();
    let fixed = |id: &str| format!("::::page{{template={id}}}\n:::frame{{slot=text}}\nInside.\n:::\n::::");
    let raw = [fixed("child"), fixed("child"), fixed("art"), "Outside.".into()].join("\n\n");
    c["pageTemplates"] = json!([
       {"id":"base","role":"island","frames":[{"name":"text","width":{"value":180,"unit":"pt"},"height":{"value":100,"unit":"pt"}}]},
       {"id":"child","extends":"base","variants":{"verso":{"header":{"elements":[mark("West","island"),mark("Lost {pageCount}","body")]}}}},
       {"id":"art","extends":"base","role":"plate"}
    ]);
    c["header"]["elements"].as_array_mut().unwrap().push(mark("Of {totalPages}", "body"));
    let mut shown = Vec::new();
    let view = engine()
        .compose_with(&book(&raw, c), &CancellationToken::new(), |event| {
            if let Some(page) = event.page {
                shown.push((event.total, page.clone()));
            }
        })
        .unwrap();
    use DesignRole::*;
    assert_eq!(roles(&view), [Named("island"), Named("island"), Plate, Body]);
    assert_eq!(shown.iter().map(|x| x.0).collect::<Vec<_>>(), [None, None, None, Some(4)]);
    assert!(shown.iter().map(|x| &x.1).eq(view.pages()));
    assert_eq!(header(&shown[0].1), ["Island", "Every"]);
    assert_eq!(header(&shown[1].1), ["West"]);
    assert!(matches!(shown[1].1.running[0].owner, RunningOwner::Template(_)));
    assert_eq!(header(&shown[2].1), ["Plate"]);
    assert_eq!(header(&shown[3].1), ["Body", "Every", "Of 4"]);
    assert!(!Plate.accepts(None));
    assert!(Body.accepts(None));
    assert!(!Named("island").accepts(Some("Island")));
}

#[cfg(feature = "publication")]
#[test]
fn word_sections_and_fixed_pages_omit_inactive_headers() {
    use postext_engine::Format;
    let mut c = config();
    c["header"]["elements"] =
        json!([mark("Ghostword", "plate"), mark("Normalword", "body"), mark("Titleword", "opener")]);
    let view = engine().compose(&book("# Sea\n\nA trip.\n\n:::pagebreak\n\nHarbour.", c)).unwrap();
    assert_eq!(roles(&view), [DesignRole::Opener, DesignRole::Body]);
    for format in [Format::Docx, Format::DocxFacsimile] {
        let zip = view.export(format).unwrap().bytes;
        let mut words = vec![];
        for item in postext_compress::unzip(&zip, 16 << 20).unwrap() {
            if item.name == b"word/document.xml" || item.name.starts_with(b"word/header") {
                let xml = roxmltree::Document::parse(std::str::from_utf8(&item.data).unwrap()).unwrap();
                words.push(xml.descendants().filter(|n| n.is_text()).filter_map(|n| n.text()).collect::<String>());
            }
        }
        let text = words.join(" ");
        assert!(!text.contains("Ghostword"), "{format:?} {text}");
        for word in ["Normalword", "Titleword"] {
            assert_eq!(text.matches(word).count(), 1, "{format:?} {text}");
        }
    }
}

#[cfg(feature = "publication")]
#[test]
fn editable_word_sections_use_the_first_block_of_each_chapter_and_forced_page() {
    use postext_engine::{Chapter, Format};
    let mut c = config();
    c["headings"] = json!({"levels":[{"level":2,"span":"column","breakBefore":{"enabled":false}}]});
    c["headingStyles"] = json!([{"id":"local","span":"page","numbered":false}]);
    c["header"]["elements"] = json!([mark("General", "body"), mark("Opening", "opener"), mark("Division", "part")]);
    for (compatibility, continuous) in [(false, true), (true, true), (false, false), (true, false)] {
        let mut c = c.clone();
        // Keep a chapter-only control, then also exercise the default
        // level-one page break on "Later" inside the first chapter.
        if continuous {
            c["headings"]["levels"]
                .as_array_mut()
                .unwrap()
                .insert(0, json!({"level":1,"span":"page","breakBefore":{"enabled":false}}));
        }
        if compatibility {
            c["header"]["elements"][0]["hideOnFirstPage"] = true.into();
            c["header"]["elements"][1]["hideOnFirstPage"] = true.into();
            c["header"]["elements"].as_array_mut().unwrap().push(mark("Start", "body"));
        }
        let doc = Document::book(
            "Reader",
            "en",
            vec![
                Chapter::new("one.md", "", "Before.\n\n# Later"),
                Chapter::new("two.md", "", "# Second"),
                Chapter::new("three.md", "", "## Standalone {style=local}"),
                Chapter::new("four.md", "", ":::part{title=\"Islands\"}\n:::\n\nText."),
                Chapter::new("five.md", "", "## Small"),
            ],
            c,
        )
        .unwrap();
        let data = engine().compose(&doc).unwrap().export(Format::Docx).unwrap().bytes;
        let items = postext_compress::unzip(&data, 16 << 20).unwrap();
        let read = |name: &str| {
            let bytes = &items.iter().find(|p| p.name == name.as_bytes()).unwrap().data;
            roxmltree::Document::parse(std::str::from_utf8(bytes).unwrap()).unwrap()
        };
        let story = read("word/document.xml");
        let sections = story
            .descendants()
            .filter(|n| n.has_tag_name("sectPr"))
            .map(|s| {
                let first = s.children().find(|h| {
                    h.has_tag_name("headerReference")
                        && h.attributes().any(|a| a.name() == "type" && a.value() == "first")
                });
                assert_eq!(s.children().any(|n| n.has_tag_name("titlePg")), first.is_some());
                first
                    .map(|h| {
                        let id =
                            h.attributes().find(|a| a.name() == "id").unwrap().value().strip_prefix("rIdHdr").unwrap();
                        let xml = read(&format!("word/header{id}.xml"));
                        xml.descendants().filter(|n| n.is_text()).filter_map(|n| n.text()).collect::<String>()
                    })
                    .unwrap_or_default()
            })
            .collect::<Vec<_>>();
        let first = if compatibility { "Start" } else { "" };
        if continuous {
            assert_eq!(sections, [first, "Opening", "Opening", "Division", ""]);
        } else {
            assert_eq!(sections, [first, "Opening", "Opening", "Opening", "Division", ""]);
        }
    }
}
