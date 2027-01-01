use postext_engine::{
    Affinity, BlockId, Brush, Chapter, Color, Command, Document, Edit, Engine, Path, Position, Snapshot, Target,
    vdt::{Fragment, LineRole, Role},
};
use serde_json::{Value, json};

const INK: &[u8] = include_bytes!("../../../../apps/web/public/fonts/JetBrainsMono-Regular.ttf");
fn engine() -> Engine {
    let mut e = Engine::new();
    for family in ["Source Code Pro", "EB Garamond"] {
        e.register_font(family, INK).unwrap();
    }
    e
}
fn book(src: &str, settings: Value) -> Document {
    let base = json!({
        "page":{"width":{"value":180,"unit":"pt"},"height":{"value":225,"unit":"pt"},
        "margins":{"top":{"value":24,"unit":"pt"},"right":{"value":24,"unit":"pt"},"bottom":{"value":24,"unit":"pt"},"left":{"value":24,"unit":"pt"}}},
        "layout":{"layoutType":"single"},"header":{"elements":[]},"footer":{"elements":[]}
    });
    Document::book(
        "Listings",
        "en",
        vec![Chapter::new("one.md", "Chapter", src)],
        postext_engine::merge_config(&base, &settings),
    )
    .unwrap()
}
fn code(v: &Snapshot) -> &Fragment {
    v.pages().flat_map(|p| p.fragments.iter()).find(|f| f.role == Role::Code).unwrap()
}
const FENCE: &str =
    "```txt {start=-2 highlight=\"2,5-3\" title=\"An example\"}\r\n\ta  =  2\r\n\r\n  é = 42\r\n\tok\r\n```";
#[test]
fn literal_rows_keep_markers_and_highlights_out_of_the_source() {
    let v = engine().compose(&book(FENCE, json!({}))).unwrap();
    let f = code(&v);
    let frame = &v.page(0).unwrap().fragments[f.parent.unwrap()];
    let c = frame.callout.as_ref().unwrap();
    assert_eq!(frame.block, f.block);
    assert_eq!(v.interchange_index(frame), 0);
    assert_eq!(v.interchange_index(f), 1);
    assert_eq!(c.highlights.len(), 3);
    let mut bands = Vec::new();
    let shade = Color::rgb(255, 244, 194);
    v.paint(0, None, |cmd| {
        if let Command::Path(Path::Rect(rect), Brush::Fill(color, _)) = cmd
            && color == shade
        {
            bands.push(rect);
        }
        Ok(())
    })
    .unwrap();
    assert_eq!(bands.len(), 3);
    assert!(bands.iter().all(|b| b.width == frame.bounds.width));
    let rows: Vec<_> = f.lines.iter().filter(|l| l.role == LineRole::Body).collect();
    assert_eq!(rows.iter().map(|l| l.text()).collect::<Vec<_>>(), ["\ta  =  2", "", "  é = 42", "\tok"]);
    assert!((rows[0].line.runs[0].advance - 4. * rows[0].line.runs[1].advance / 7.).abs() < 0.001);
    for (i, l) in rows.iter().enumerate() {
        let meta = l.line.listing.as_ref().unwrap();
        assert_eq!(meta.row, i);
        assert_eq!(meta.number, Some(i as i64 - 2));
        let range = v.line_source(f, l).unwrap();
        assert_eq!(&FENCE[range.bytes()], l.text());
        let caret = v.caret(Position::new(0, range.start.utf8), Affinity::Downstream).unwrap();
        assert_eq!(caret.position().byte, range.start.utf8);
        assert!((caret.center().x - l.bounds.x).abs() < 0.001);
    }
    let marker = &f.lines[0];
    assert_eq!(marker.text(), "-2");
    assert!(matches!(v.hit_test(0, marker.bounds.center()).unwrap().target, Target::Auxiliary(LineRole::Marker)));
    let order: Vec<_> = v.reading_order().collect();
    assert_eq!(order.len(), 1);
    assert_eq!(order[0].parent, None);
    assert_eq!(order[0].first.role, Role::Code);
    assert_eq!(order[0].text.unwrap().value.as_ref(), "\ta  =  2\n\n  é = 42\n\tok");
}

#[test]
fn a_wrapped_row_can_cross_pages_without_inserting_a_source_character() {
    let raw = "unit(x);　👩‍🔬é\t ".repeat(45);
    let md = format!("```text {{start=7}}\n{raw}\n```\n\nAfter.");
    let v = engine().compose(&book(&md, json!({}))).unwrap();
    assert!(v.page_count() > 1);
    let mut text = String::new();
    let mut previous = None;
    let mut parts = 0;
    for f in v.pages().flat_map(|p| p.fragments.iter()).filter(|f| f.role == Role::Code) {
        for line in f.lines.iter().filter(|l| l.role == LineRole::Body) {
            let meta = line.line.listing.as_ref().unwrap();
            assert_eq!(meta.row, 0);
            assert_eq!(meta.continued, parts > 0);
            assert_eq!(meta.number, (parts == 0).then_some(7));
            assert!(!line.text().starts_with(['\u{200d}', '🔬', '\u{301}']));
            let range = v.line_source(f, line).unwrap().bytes();
            if let Some(end) = previous {
                assert_eq!(range.start, end);
            }
            assert_eq!(&md[range.clone()], line.text());
            text.push_str(line.text());
            assert_eq!(meta.wrapped, text.len() < raw.len());
            previous = Some(range.end);
            parts += 1;
        }
    }
    assert_eq!(text, raw);
    let last = v.reading_order().last().unwrap();
    assert_eq!(last.id, BlockId { chapter: 0, index: 1 });
    assert_eq!(v.interchange_index(last.first), 3);
}

#[test]
fn cache_identity_includes_fence_attributes_and_edits_do_not_mutate_snapshots() {
    let src = "```text {start=7}\nfoo\nbar\n```\n\nOutside.";
    let engine = engine();
    let mut session = engine.session(book(src, json!({}))).unwrap();
    let first = session.compose().unwrap();
    let at = src.find('7').unwrap();
    let second = session.edit(Edit::new(&first, 0, at..at + 1, "3")).unwrap().snapshot;
    assert_eq!(code(&first).lines[0].text(), "7");
    assert_eq!(code(&second).lines[0].text(), "3");
    assert!(second.pages().eq(engine.compose(second.document()).unwrap().pages()));
    let at = src.find("bar").unwrap();
    let third = session.edit(Edit::new(&second, 0, at..at + 3, "borr\\ed")).unwrap().snapshot;
    assert_eq!(code(&third).lines.last().unwrap().text(), "borr\\ed");
    assert!(third.pages().eq(engine.compose(third.document()).unwrap().pages()));
    assert_eq!(code(&first).lines.last().unwrap().text(), "bar");
}

#[test]
fn clip_is_diagnosed_and_shrink_preserves_the_original_pitch() {
    let src = format!("```\n{}\nend\n```", "abc".repeat(27));
    let e = engine();
    let clipped = e.compose(&book(&src, json!({"codeStyle":{"overflow":"clip"}}))).unwrap();
    let first = &code(&clipped).lines[0].line;
    let deleted = first.listing.as_ref().unwrap().clipped.as_ref().unwrap();
    assert_eq!(deleted.start, first.source.end);
    assert_eq!(deleted.end, 4 + 81);
    assert!(clipped.diagnostics().iter().any(|d| d.code == "listing-clipped"));
    let shrink = e.compose(&book(&src, json!({"codeStyle":{"overflow":"shrink","minFontScale":0.65}}))).unwrap();
    let l = &code(&shrink).lines[0].line;
    assert_eq!(l.height, first.height);
    assert!((l.runs[0].size / first.runs[0].size - 0.65).abs() < 0.00001);
    assert!(l.listing.as_ref().unwrap().wrapped);
}

#[test]
fn disabled_fences_are_parsed_as_inline_punctuation() {
    let v = engine().compose(&book("```text\nprint(1)\n```", json!({"codeStyle":{"blocks":false}}))).unwrap();
    let i = v.reading_order().next().unwrap();
    assert_eq!(i.first.role, Role::Paragraph);
    assert_eq!(i.text.unwrap().value.as_ref(), "`text print(1) `");

    let source = "```text\n**strong** and `` a`b ``\n```";
    let v = engine().compose(&book(source, json!({"codeStyle":{"blocks":false}}))).unwrap();
    let t = v.reading_order().next().unwrap().text.unwrap();
    assert_eq!(t.value.as_ref(), "`text strong and a`b `");
    assert!(t.spans.iter().any(|span| span.marks.bold && span.range == (6..12)));
}

#[cfg(feature = "publication")]
#[test]
fn a_listing_has_one_semantic_anchor_and_no_gutter_in_readable_text() {
    use postext_engine::Format;
    let words = |body: &str| body.split('<').map(|s| s.split_once('>').map_or(s, |p| p.1)).collect::<String>();
    let v = engine().compose(&book(FENCE, json!({}))).unwrap();
    for format in [Format::Html, Format::HtmlReflowable] {
        let html = String::from_utf8(v.export(format).unwrap().bytes).unwrap();
        assert_eq!(html.matches("id=\"c1b1\"").count(), 1);
        assert_eq!(html.matches("<pre ").count(), 1);
        let start = html.find("<pre ").unwrap();
        let body = &html[start..html[start..].find("</pre>").unwrap() + start];
        // A page that reflows has no gutter. Its numbers are only for the eye.
        let hidden = body.contains("<span class=\"pt-code-num\" aria-hidden=\"true\">-2</span>");
        assert_eq!(hidden, format == Format::HtmlReflowable);
        assert_eq!(body.matches(">-2<").count(), usize::from(hidden));
        assert!(words(body).contains("a  =  2"));
        assert!(html.contains("An example"));
    }
}

#[test]
fn syntax_styles_survive_wrapping_tabs_and_edits_without_changing_text() {
    let source = "```js\nconst a = 1;\n/* a\tb\nstill a very long comment that wraps */\n```";
    let doc = book(
        source,
        json!({"codeStyle":{
            "color":{"hex":"#112233","model":"hex"},
            "tokens":{"keyword":{"bold":true,"color":{"hex":"#bb1177","model":"hex"}}}
        }}),
    );
    let e = engine();
    let mut session = e.session(doc).unwrap();
    let v = session.compose().unwrap();
    let lines = &code(&v).lines;
    let first = &lines[0].line;
    assert_eq!(first.run_text(&first.runs[0]), Some("const"));
    assert_eq!(first.runs[0].color, Color::rgb(187, 17, 119));
    assert_eq!(first.runs[0].weight, 700);
    let mut found_tab = false;
    let mut wraps = 0;
    for placed in &lines[1..] {
        if placed.role == LineRole::Marker {
            assert_eq!(placed.text(), "»");
            continue;
        }
        let line = &placed.line;
        let meta = line.listing.as_ref().unwrap();
        wraps += usize::from(meta.continued);
        if meta.continued {
            let first = line.runs.iter().find(|r| !r.text.is_empty()).unwrap();
            assert!(first.start > 0., "the generated marker needs its own indentation");
        }
        for r in line.runs.iter() {
            let s = line.run_text(r).unwrap();
            if s.is_empty() {
                assert!(r.glyphs.is_empty());
            } else if s == "\t" {
                found_tab = true;
                assert!(!r.italic);
                assert_eq!(r.color, Color::rgb(17, 34, 51));
            } else {
                assert!(r.italic, "{s:?}");
                assert_eq!(r.color, Color::rgb(122, 127, 135));
            }
        }
        let range = v.line_source(code(&v), placed).unwrap();
        assert_eq!(&source[range.bytes()], placed.text());
    }
    assert!(found_tab && wraps > 0);
    let edit = Edit::new(&v, 0, 3..5, "text");
    let changed = session.edit(edit).unwrap().snapshot;
    let current = &code(&changed).lines[0].line;
    assert_eq!(current.runs.len(), 1);
    assert_eq!(current.runs[0].weight, 400);
    assert_eq!(current.runs[0].color, Color::rgb(17, 34, 51));
    assert_eq!(current.text, first.text);
    let cold = e.compose(changed.document()).unwrap();
    assert_eq!(code(&changed), code(&cold));
    assert_eq!(first.runs[0].weight, 700);
}

#[test]
fn unrecognized_and_disabled_fences_have_the_same_unstyled_runs() {
    let e = engine();
    let src = "```js\nlet s = \"🐚\";\n```";
    let plain = e.compose(&book(&src.replace("js", "text"), json!({}))).unwrap();
    let disabled = e.compose(&book(src, json!({"codeStyle":{"highlight":"none"}}))).unwrap();
    let a = &code(&plain).lines[0].line;
    let b = &code(&disabled).lines[0].line;
    assert_eq!(a.text, b.text);
    assert_eq!(a.runs, b.runs);
    let styled = e.compose(&book(src, json!({}))).unwrap();
    let line = &code(&styled).lines[0].line;
    assert_eq!(line.text, b.text);
    assert!(line.runs.len() > b.runs.len());
    assert_eq!(line.runs[0].color, Color::rgb(139, 44, 143));
    let range = styled.line_source(code(&styled), &code(&styled).lines[0]).unwrap();
    assert_eq!(&src[range.bytes()], line.text.as_ref());
}

#[test]
fn an_uncoloured_console_prompt_uses_the_listing_ink() {
    for italic in [false, true] {
        let doc = book(
            "```console\n$ npm install postext\noutput of the command\n```",
            json!({
                "bodyText":{"boldColor":{"hex":"#ff0000","model":"hex"},"italicColor":{"hex":"#00aa00","model":"hex"}},
                "codeStyle":{"color":{"hex":"#0000ff","model":"hex"},"tokens":{
                    "prompt":{"italic":italic,"bold":!italic}}}
            }),
        );
        let v = engine().compose(&doc).unwrap();
        let l = &code(&v).lines[0].line;
        let first = &l.runs[0];
        assert!(l.run_text(first).unwrap().starts_with('$'));
        assert_eq!(first.color, Color::rgb(0, 0, 255));
        assert_eq!(first.italic, italic);
        assert_eq!(first.weight, if italic { 400 } else { 700 });
    }
}
