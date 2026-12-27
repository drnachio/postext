//! Public field geometry and editing, including generated continuations.
use super::{Command, Edit, Target, Value, book, engine, id, json};
use postext_engine::{Affinity, LineId, Motion, Position, Selection, Snapshot, vdt::LineRole};

const SOURCE: &str = "Marée.\n\n:::callout{type=\"card\" label=\"First\" title=\"Straße coast\" label=\"Plan Á\"}\nInside.\n:::\n\nAfter.";

fn config() -> Value {
    json!({
        "page":{"dpi":72,"width":{"value":320,"unit":"pt"},"height":{"value":220,"unit":"pt"},
        "margins":{"top":{"value":20,"unit":"pt"},"bottom":{"value":20,"unit":"pt"},
            "left":{"value":20,"unit":"pt"},"right":{"value":20,"unit":"pt"}}},
        "calloutStyles":[{"id":"card","keepTogether":false,"repeatTitle":true,"continuedSuffix":"(continued)",
            "titleStyle":{"fontFamily":"EB Garamond","fontWeight":400,"fontSize":{"value":12,"unit":"pt"},
            "textTransform":"uppercase","lineHeight":{"value":15,"unit":"pt"}},
            "label":{"fontFamily":"EB Garamond","fontSize":{"value":10,"unit":"pt"},
                "position":"top-right","offset":{"value":6,"unit":"pt"},"inset":{"value":8,"unit":"pt"},
                "paddingX":{"value":4,"unit":"pt"},"height":{"value":16,"unit":"pt"},
                "background":{"model":"hex","hex":"#205095"},"rule":{"enabled":true,"width":{"value":1,"unit":"pt"}}}}]
    })
}

fn check(v: &Snapshot, input: &str, title: &str, label: &str) {
    let (at, frame) = v.page(0).unwrap().fragments.iter().enumerate().find(|(_, f)| f.callout.is_some()).unwrap();
    let location = v.locations(frame.block)[0];
    assert_eq!(at, location.fragment);
    assert_eq!(frame.line_count(), 2);
    assert_eq!(frame.positioned_lines().count(), 2);
    assert!(frame.positioned_line(usize::MAX).is_none());
    assert_eq!(frame.lines.len(), 0);
    for (line, word, role) in [(0, title, LineRole::CalloutTitle), (1, label, LineRole::CalloutLabel)] {
        let handle = LineId { location, line };
        let row = v.line(handle).unwrap();
        assert_eq!(row.role, role);
        assert!(v.page(0).unwrap().positioned_lines().any(|(i, l)| i == handle && std::ptr::eq(row, l)));
        let start = input.find(word).unwrap();
        let end = start + word.len();
        let span = v.callout_source(frame, role).unwrap();
        assert_eq!(span.start.utf8..span.end.utf8, start..end);
        assert_eq!(span.start.utf16, input[..start].encode_utf16().count());
        assert_eq!(v.line_range(handle), Some(span));
        assert_eq!(v.line_text(frame, role).unwrap().value.as_ref(), word);
        let hit = v.hit_test(location.page, row.advance_bounds().center()).unwrap();
        let Target::Text(at) = hit.target else { panic!("missing caret in {role:?}") };
        assert_eq!(at.line, handle);
        assert_eq!(hit.source, span);
        assert!((start..=end).contains(&at.offset.utf8));
        let a = Position::new(0, start);
        let b = Position::new(0, end);
        let caret = v.caret(a, Affinity::Downstream).unwrap();
        assert_eq!(caret.line, handle);
        assert_eq!(caret.position(), a);
        assert_eq!(v.move_caret(caret, Motion::Next).unwrap().caret.position(), Position::new(0, start + 1));
        assert_eq!(v.caret(b, Affinity::Upstream).unwrap().position(), b);
        let selected = Selection::new(a, b);
        assert_eq!(v.selected_source(selected, "").unwrap(), word);
        let cells = v.highlights(&[selected]).unwrap();
        assert!(!cells.is_empty());
        assert!(cells.iter().all(|cell| cell.location == location
            && cell.line == Some(line)
            && cell.source.start.utf8 >= start
            && cell.source.end.utf8 <= end));
        assert_eq!(v.visible_highlights(&[selected], 0..1).unwrap(), cells);
    }
    assert!(v.caret(Position::new(0, input.find("First").unwrap()), Affinity::Downstream).is_none());
}

#[test]
fn each_authored_attribute_has_its_own_caret_and_selection_through_edits() {
    let engine = engine();
    let mut session = engine.session(book(SOURCE, config())).unwrap();
    let old = session.compose().unwrap();
    check(&old, SOURCE, "Straße coast", "Plan Á");
    let start = SOURCE.find("Plan Á").unwrap();
    let changed = session.edit(Edit::new(&old, 0, start..start + "Plan Á".len(), "Carte B")).unwrap().snapshot;
    let input = SOURCE.replace("Plan Á", "Carte B");
    check(&changed, &input, "Straße coast", "Carte B");
    let prefix = "A 🦉. ";
    let moved = session.edit(Edit::new(&changed, 0, 0..0, prefix)).unwrap().snapshot;
    check(&moved, &format!("{prefix}{input}"), "Straße coast", "Carte B");
    assert!(moved.pages().eq(engine.compose(moved.document()).unwrap().pages()));
    check(&old, SOURCE, "Straße coast", "Plan Á");
}

#[test]
fn tab_backing_rule_and_ink_use_the_same_geometry_for_region_paint() {
    let v = engine().compose(&book(SOURCE, config())).unwrap();
    let f = v.fragment(v.locations(id(1))[0]).unwrap();
    let frame = f.callout.as_ref().unwrap();
    let tab = frame.label.as_ref().unwrap();
    let (rule, _) = tab.rule.unwrap();
    assert_eq!(frame.backing.y, f.bounds.y + 6.);
    assert_eq!(tab.bounds.y, f.bounds.y);
    assert_eq!(tab.bounds.right(), frame.backing.right() - 8.);
    assert!((tab.line.advance_bounds().x - tab.bounds.x - 4.).abs() < 1e-6);
    assert_eq!(rule.right(), tab.bounds.x);
    assert_eq!(rule.center().y, frame.backing.y);
    assert_eq!(frame.header[0].text(), "STRAßE COAST");
    let mut text = String::new();
    v.paint(0, Some(tab.bounds), |command| {
        if let Command::Glyphs(g) = command {
            text.push_str(g.text);
        }
        Ok(())
    })
    .unwrap();
    assert!(text.contains("Plan Á"), "{text:?}");
    assert!(!text.contains("Inside"));
}

#[test]
fn repeated_headers_and_statement_numbers_never_claim_source_units() {
    let input = SOURCE.replace("Inside.", &"The coast stretched out ahead of them. ".repeat(42));
    let v = engine().compose(&book(&input, config())).unwrap();
    let pieces = v.locations(id(1));
    assert!(pieces.len() > 1);
    for &at in &pieces[1..] {
        let f = v.fragment(at).unwrap();
        let c = f.callout.as_ref().unwrap();
        assert!(c.label.is_none() && c.title_origin.is_none());
        assert_eq!(c.backing, f.bounds);
        let repeated = &c.header[0];
        assert!(v.line_source(f, repeated).is_none());
        assert!(matches!(
            v.hit_test(at.page, repeated.advance_bounds().center()).unwrap().target,
            Target::Auxiliary(LineRole::CalloutTitle)
        ));
    }
    let mut cfg = config();
    cfg["calloutStyles"][0]["numbering"] = json!({"placement":"title","label":"Theorem"});
    let statement = engine().compose(&book(SOURCE, cfg)).unwrap();
    let f = statement.fragment(statement.locations(id(1))[0]).unwrap();
    let span = statement.callout_source(f, LineRole::CalloutTitle).unwrap();
    assert_eq!(&SOURCE[span.start.utf8..span.end.utf8], "Straße coast");
    let first = f.positioned_line(0).unwrap();
    assert!(first.text().contains("THEOREM"), "{}", first.text());
    assert!(statement.line_source(f, first).is_none());
    assert!(statement.caret(Position::new(0, span.start.utf8), Affinity::Downstream).is_none());
}

#[test]
fn every_wrapped_header_has_its_own_stops_and_borrowed_source() {
    let title = "Three long walks around the coast and the bay";
    let input = SOURCE.replace("Straße coast", title);
    let mut cfg = config();
    cfg["page"]["width"]["value"] = json!(180);
    let v = engine().compose(&book(&input, cfg)).unwrap();
    let location = v.locations(id(1))[0];
    let f = v.fragment(location).unwrap();
    let c = f.callout.as_ref().unwrap();
    assert!(c.header.len() > 1);
    let mut exchange = String::new();
    for (line, l) in c.header.iter().enumerate() {
        let handle = LineId { location, line };
        let r = v.line_range(handle).unwrap();
        assert_eq!(input[r.start.utf8..r.end.utf8].to_uppercase(), l.text());
        let start = Position::new(0, r.start.utf8);
        let end = Position::new(0, r.end.utf8);
        assert_eq!(v.caret(start, Affinity::Downstream).unwrap().line, handle);
        assert_eq!(v.caret(end, Affinity::Upstream).unwrap().line, handle);
        let fields = v.highlights(&[Selection::new(start, end)]).unwrap();
        assert!(!fields.is_empty());
        assert!(fields.iter().all(|h| h.line == Some(line)));
        exchange.push_str(&v.exchange_line_text(f, l));
    }
    assert_eq!(exchange, title.to_uppercase());
    assert_eq!(c.label.as_ref().unwrap().line.text(), "Plan Á");
}

#[test]
fn run_in_uses_no_header_but_keeps_an_independent_tab() {
    let mut cfg = config();
    cfg["calloutStyles"][0]["numbering"] = json!({"placement":"runIn","label":"Theorem"});
    let v = engine().compose(&book(SOURCE, cfg)).unwrap();
    let f = v.fragment(v.locations(id(1))[0]).unwrap();
    assert!(f.callout.as_ref().unwrap().header.is_empty());
    assert_eq!(f.line_count(), 1);
    let label = f.positioned_line(0).unwrap();
    assert_eq!(label.role, LineRole::CalloutLabel);
    let span = v.line_source(f, label).unwrap();
    assert_eq!(&SOURCE[span.start.utf8..span.end.utf8], "Plan Á");
    assert!(v.callout_source(f, LineRole::CalloutTitle).is_none());
}

#[test]
fn low_contrast_on_the_tab_points_only_to_the_label() {
    let mut cfg = config();
    cfg["contrast"] = json!({"mode":"screen","level":"AA"});
    cfg["calloutStyles"][0]["label"]["color"] = json!({"model":"hex","hex":"#205095"});
    let v = engine().compose(&book(SOURCE, cfg)).unwrap();
    let report = v.contrast().unwrap();
    let issue = report.issues.iter().find(|p| p.pair.text == "Plan Á").unwrap();
    assert_eq!(issue.pair.screen, 1.);
    let at = issue.pair.source.unwrap();
    assert_eq!(&SOURCE[at.start.utf8..at.end.utf8], "Plan Á");
}

#[cfg(feature = "publication")]
#[test]
fn idml_and_fixed_html_expose_one_copy_of_each_field() {
    use postext_engine::{Format, publication::idml};
    let v = engine().compose(&book(SOURCE, config())).unwrap();
    let html = String::from_utf8(v.export(Format::Html).unwrap().bytes).unwrap();
    let copy = html.split_once("<div class=\"copy\">").unwrap().1;
    let copy = super::words::joined(copy);
    assert_eq!(copy.matches("Plan Á").count(), 1);
    assert_eq!(copy.matches("STRAßE COAST").count(), 1);
    let bytes = v.export(Format::Idml).unwrap().bytes;
    let book = idml::Document::read(&bytes).unwrap();
    let stories = book.stories.values().map(|s| s.plain_text()).collect::<Vec<_>>();
    // As in 1.x, a box is one story with a paragraph for each field.
    let rows = stories.iter().flat_map(|s| s.lines()).collect::<Vec<_>>();
    for word in ["Plan Á", "STRAßE COAST", "Inside."] {
        assert_eq!(rows.iter().filter(|s| s.trim() == word).count(), 1, "{stories:?}");
    }
}

#[test]
#[cfg(feature = "publication")]
fn the_reader_uses_the_placed_title_once_and_embeds_a_label_only_face() {
    const HEAD: &str = "STRAßE COAST</p>\n<p class=\"pt-callout-label\">Plan Á</p>";
    use postext_engine::{Engine, FontDescriptor, Format};
    let mut fonts = Engine::new();
    fonts.register_font("EB Garamond", super::ROMAN).unwrap();
    let mut face = FontDescriptor::new("Tab font");
    face.redistributable = true;
    fonts.register_font(face, super::BOLD).unwrap();
    let mut cfg = config();
    cfg["calloutStyles"][0]["label"]["fontFamily"] = json!("Tab font");
    let source = SOURCE.replace("Inside.", &"The coast stretched out ahead of them. ".repeat(42));
    let view = fonts.compose(&book(&source, cfg)).unwrap();
    assert!(view.locations(id(1)).len() > 1);
    let html = String::from_utf8(view.export(Format::HtmlReflowable).unwrap().bytes).unwrap();
    assert_eq!(html.matches(HEAD).count(), 1);
    assert!(!html.contains("(CONTINUED)"));
    let epub = view.export(Format::Epub).unwrap();
    let entries = postext_compress::unzip(&epub.bytes, 8_000_000).unwrap();
    let story = entries.iter().find(|f| f.name == b"OEBPS/text/chapter-001.xhtml").unwrap();
    let src = std::str::from_utf8(&story.data).unwrap();
    assert_eq!(src.matches(HEAD).count(), 1);
    assert!(!src.contains("(CONTINUED)"));
    let embedded = entries.iter().filter(|f| f.name.starts_with(b"OEBPS/fonts/")).collect::<Vec<_>>();
    assert_eq!(embedded.len(), 1);
    assert_eq!(embedded[0].data.len(), super::BOLD.len());
    assert!(embedded[0].data == super::BOLD);
}

#[test]
#[cfg(feature = "publication")]
fn a_wrapped_heading_and_a_label_without_a_title_keep_their_own_words() {
    use postext_engine::Format;
    let title = "The coast and the sea in a sheltered harbour in the north";
    for (attr, expected) in [
        (
            format!("title=\"{title}\""),
            format!("{}</p>\n<p class=\"pt-callout-label\">A &amp; B", title.to_uppercase()),
        ),
        (String::new(), "A &amp; B".to_string()),
    ] {
        let source = format!(":::callout{{type=\"card\" {attr} label=\"A & B\"}}\nInside.\n:::");
        let view = engine().compose(&book(&source, config())).unwrap();
        if !attr.is_empty() {
            assert!(view.fragment(view.locations(id(0))[0]).unwrap().callout.as_ref().unwrap().header.len() > 1);
        }
        let html = String::from_utf8(view.export(Format::HtmlReflowable).unwrap().bytes).unwrap();
        assert_eq!(html.matches(&expected).count(), 1, "{html}");
        assert!(html.find(&expected).unwrap() < html.find("Inside.").unwrap());
    }
}

#[test]
#[cfg(feature = "pdf")]
fn tagged_title_and_label_precede_the_body_without_repeating_continuations() {
    use postext_engine::Format;
    let input = SOURCE.replace("Inside.", &"The coast stretched out ahead of them. ".repeat(42));
    for targets in [json!(["pdfa-2u", "pdfua-1"]), json!(["pdfa-4", "pdfua-2"])] {
        let mut cfg = config();
        cfg["pdfGeneration"] = json!({"conformance":targets});
        let view = engine().compose(&book(&input, cfg)).unwrap();
        assert!(view.locations(id(1)).len() > 1);
        let pdf = view.export(Format::Pdf).unwrap();
        let data = String::from_utf8_lossy(&pdf.bytes);
        let structure = data.lines().filter(|s| s.contains("/Type /StructElem ")).collect::<Vec<_>>();
        let owner = structure.iter().position(|s| s.contains("/S /Div ")).unwrap();
        assert!(!structure[owner].contains("/MCR"));
        let head = structure[owner + 1];
        assert!(head.contains("/S /P ") && head.contains("/MCID 1 ") && head.contains("/MCID 2 "), "{head}");
        assert_eq!(head.matches("/MCR").count(), 2);
        let body = structure[owner + 2];
        assert!(body.contains("/S /P ") && body.contains("/MCID 3 "), "{body}");
    }
}

#[test]
fn the_detached_lead_is_inside_the_frame_but_cannot_select_the_list() {
    use postext_engine::vdt::{GeneratedKind, Role};
    let mut cfg = config();
    cfg["calloutStyles"][0]["numbering"] = json!({"label":"Lemma", "suffix":"!"});
    let source = SOURCE.replace("Inside.", "- [ ] Inside.\n- [x] Next.");
    let start = source.find("- [ ]").unwrap();
    let engine = engine();
    let mut session = engine.session(book(&source, cfg)).unwrap();
    let view = session.compose().unwrap();
    let check = |v: &Snapshot| {
        let mut order = v.reading_order().filter(|r| r.id == id(2));
        let lead = order.next().unwrap();
        let body = order.next().unwrap();
        assert!(order.next().is_none());
        assert_eq!(lead.parent, Some(id(1)));
        assert_eq!(lead.first.role, Role::Paragraph);
        let g = lead.first.generated.as_ref().unwrap();
        assert!(g.before && matches!(g.kind, GeneratedKind::Statement));
        assert_eq!(g.source, 0..0);
        assert_eq!(lead.text.unwrap().value.as_ref(), "Lemma\u{a0}1 (Straße coast)!");
        assert_eq!(v.interchange_index(lead.first), 2);
        assert_eq!(v.interchange_index(body.first), 3);
        assert!(matches!(body.first.role, Role::ListItem(_)));
        assert!(body.first.generated.is_none());
        for line in lead.first.lines.iter() {
            assert_eq!(line.role, LineRole::Generated);
            let range = v.line_source(lead.first, line).unwrap();
            assert_eq!(range.bytes(), start..start);
            assert_eq!(range.start.utf16, source[..start].encode_utf16().count());
            let hit = v.hit_test(0, line.advance_bounds().center()).unwrap();
            assert_eq!(hit.target, Target::Auxiliary(LineRole::Generated));
            assert_eq!(hit.source, range);
        }
        let at = source.find("Inside").unwrap();
        let c = v.caret(Position::new(0, at), Affinity::Downstream).unwrap();
        assert!(v.fragment(c.line.location).unwrap().generated.is_none());
    };
    check(&view);
    let insert = "New text.\n\n";
    let prose = session.edit(Edit::new(&view, 0, start..start, insert)).unwrap().snapshot;
    assert!(prose.reading_order().all(|i| i.first.generated.is_none()));
    let first = prose.reading_order().find(|r| r.id == id(2)).unwrap();
    assert_eq!(first.text.unwrap().value.as_ref(), "Lemma\u{a0}1 (Straße coast)! New text.");
    let restored = session.edit(Edit::new(&prose, 0, start..start + insert.len(), "")).unwrap().snapshot;
    check(&restored);
    assert!(view.pages().eq(restored.pages()));
    assert!(engine.compose(prose.document()).unwrap().pages().eq(prose.pages()));
}

#[test]
fn empty_and_nested_boxes_anchor_to_the_next_delimiter() {
    let mut cfg = config();
    cfg["calloutStyles"][0]["numbering"] = json!({"label":"Lemma"});
    let input = ":::callout{type=\"card\"}\n:::callout{type=\"card\"}\n:::\n:::";
    let v = engine().compose(&book(input, cfg)).unwrap();
    let rows = v.reading_order().filter(|r| r.first.generated.is_some()).collect::<Vec<_>>();
    assert_eq!(rows.len(), 2);
    for (i, row) in rows.iter().enumerate() {
        let at = input.match_indices(":::").nth(i + 1).unwrap().0;
        assert_eq!(row.parent, Some(id(i)));
        assert_eq!(row.id, id(i + 1));
        assert_eq!(row.first.generated.as_ref().unwrap().ordinal, i);
        assert_eq!(v.interchange_index(row.first), 2 * i + 1);
        assert_eq!(v.fragment_source(row.first).unwrap().bytes(), at..at);
    }
}
