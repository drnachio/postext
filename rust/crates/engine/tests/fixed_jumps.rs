//! Named page flow through the public in-memory API.
use postext_engine::{CancellationToken, Chapter, ComposedFrame, Document, Edit, Engine, Error, Selection, Snapshot};
use serde_json::{Value, json};

fn engine() -> Engine {
    let mut e = Engine::new();
    e.register_font(
        "EB Garamond",
        include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf").as_slice(),
    )
    .unwrap();
    e
}
fn frame(name: &str, width: u32, height: u32) -> Value {
    json!({"name":name,"width":{"value":width,"unit":"px"},"height":{"value":height,"unit":"px"}})
}
fn config(rule: &str, width: u32) -> Value {
    let mut start = frame("body", 300, 132);
    start["overflow"] = json!({"continueIn":rule,"mark":false});
    json!({
        "pageTemplates":[
          {"id":"start","frames":[start]},
          {"id":"middle","frames":[frame("aside",370,300)]},
          {"id":"end","frames":[frame("body",width,600)]}
        ],
        "layout":{"layoutType":"single"},
        "header":{"elements":[]},"footer":{"elements":[]},
        "bodyText":{"hyphenation":{"enabled":false}}
    })
}
fn book(sources: &[&str], settings: Value) -> Document {
    let chapters =
        sources.iter().enumerate().map(|(i, &s)| Chapter::new(format!("{i}.md"), format!("Article {i}"), s)).collect();
    Document::book("Magazine", "en", chapters, settings).unwrap()
}
fn page(template: &str, id: &str, name: &str, text: &str) -> String {
    let content = if text.is_empty() { String::new() } else { format!(":::frame{{slot={name}}}\n{text}\n:::\n") };
    format!("::::page{{template={template} id={id} dest=b}}\n{content}::::")
}
fn origin(text: &str) -> String {
    page("start", "a", "body", text)
}
fn target(text: &str) -> String {
    page("end", "b", "body", text)
}
fn numbered(n: usize) -> String {
    (1..=n).map(|i| format!("Story {i}.")).collect::<Vec<_>>().join("\n\n")
}
fn path(v: &Snapshot, p: usize, name: &str) -> Vec<String> {
    v.page(p)
        .unwrap()
        .frame_content(name)
        .unwrap()
        .iter()
        .flat_map(|f| f.lines.iter())
        .map(|l| l.text().to_string())
        .collect()
}
fn body(v: &Snapshot, p: usize) -> &ComposedFrame {
    v.page(p).unwrap().composed.as_ref().unwrap().frame("body").unwrap()
}
#[test]
fn the_story_skips_an_intervening_sheet_and_preserves_every_original_block() {
    let first = origin(&numbered(8));
    let middle = page("middle", "m", "aside", "Interlude");
    let source = [first, middle, target("")].join("\n\n");
    let doc = book(&[&source], config("page:{attr.dest}#body", 300));
    let v = engine().compose(&doc).unwrap();
    assert_eq!(v.page_count(), 3);
    assert_eq!(path(&v, 0, "body"), ["Story 1.", "Story 2."]);
    assert_eq!(path(&v, 1, "aside"), ["Interlude"]);
    assert_eq!(path(&v, 2, "body").last().unwrap(), "Story 8.");
    assert_eq!(body(&v, 0).continues_to.as_ref(), Some(&body(&v, 2).id));
    assert_eq!(body(&v, 2).continued_from.as_ref(), Some(&body(&v, 0).id));
    assert_eq!(body(&v, 0).continues_to_chapter, None);
    assert_eq!(v.frame_successor(0, "body").unwrap().0.index, 2);
    assert_eq!(v.frame_predecessor(2, "body").unwrap().0.index, 0);
    assert!(v.frame_successor(1, "aside").is_none());
    assert!(v.frame_successor(0, "missing").is_none());
    assert!(v.frame_predecessor(0, "body").is_none());
    let span = v.frame_source(2, "body").unwrap();
    assert!(source[span.bytes()].starts_with("Story 3."));
    let f = &v.page(2).unwrap().frame_content("body").unwrap()[0];
    assert_eq!(v.locations(f.block)[0].page, 2);
    assert_eq!(v.caret_at(2, f.lines[0].bounds.center()).unwrap().block, f.block);
    assert!(v.highlights(&[Selection::from(span)]).unwrap().iter().all(|h| h.location.page == 2));
}

#[test]
fn a_full_destination_keeps_its_own_text_and_appends_the_remainder() {
    let source = [origin(&numbered(8)), target("Independent.")].join("\n\n");
    let v = engine().compose(&book(&[&source], config("page:b", 300))).unwrap();
    assert_eq!(v.page_count(), 3);
    assert_eq!(path(&v, 1, "body"), ["Independent."]);
    assert_eq!(path(&v, 2, "body").len(), 6);
    assert_eq!(body(&v, 2).id.as_ref(), "cp1:body~1");
    assert_eq!(body(&v, 0).continues_to.as_ref(), Some(&body(&v, 2).id));
    assert!(body(&v, 1).continued_from.is_none());
}

#[test]
fn a_missing_or_earlier_target_makes_bounded_progress_and_keeps_all_text() {
    let source = [origin(&numbered(8)), target("")].join("\n\n");
    for id in ["a", "nowhere"] {
        let v = engine().compose(&book(&[&source], config(&format!("page:{id}"), 300))).unwrap();
        assert_eq!(v.page_count(), 5);
        assert_eq!((0..4).flat_map(|p| path(&v, p, "body")).collect::<Vec<_>>().join("\n\n"), numbered(8));
        assert_eq!(v.diagnostics().iter().filter(|d| d.code == "continueTargetMissing").count(), 3);
        assert!(path(&v, 4, "body").is_empty());
    }
}

#[test]
fn an_empty_sender_moves_the_entire_story_including_its_source() {
    let source = [origin(&numbered(8)), target("")].join("\n\n");
    let mut settings = config("page:b", 300);
    settings["pageTemplates"][0]["frames"][0]["overflow"]["mark"] = true.into();
    let v = engine().compose(&book(&[&source], settings)).unwrap();
    assert_eq!(body(&v, 0).rect.height, 0.);
    assert!(v.frame_source(0, "body").is_none());
    assert_eq!(v.frame_predecessor(1, "body").unwrap().0.index, 0);
    assert!(body(&v, 0).marks.is_empty());
    assert_eq!(path(&v, 1, "body").len(), 8);
    assert_eq!(body(&v, 1).continued_from.as_ref(), Some(&body(&v, 0).id));
}

#[test]
fn a_cross_chapter_jump_keeps_the_originating_chapter_even_for_identical_frame_ids() {
    let start = origin(&numbered(8));
    let end = target("");
    let v = engine().compose(&book(&[&start, &end], config("page:b", 300))).unwrap();
    assert_eq!(v.page_count(), 2);
    assert_eq!(body(&v, 0).id, body(&v, 1).id);
    assert_eq!(body(&v, 0).continues_to_chapter, Some(1));
    assert_eq!(body(&v, 1).continued_from_chapter, Some(0));
    let (page, receiver) = v.frame_successor(0, "body").unwrap();
    assert!(std::ptr::eq(receiver, body(&v, 1)));
    let (previous, sender) = v.frame_predecessor(page.index, "body").unwrap();
    assert_eq!(previous.index, 0);
    assert!(std::ptr::eq(sender, body(&v, 0)));
    assert_eq!(v.page_source(1).unwrap().chapter, 1);
    let span = v.frame_source(1, "body").unwrap();
    assert_eq!(span.chapter, 0);
    assert!(start[span.bytes()].starts_with("Story 3."));
}

#[test]
fn a_width_change_preserves_block_local_addresses_and_line_ordinals() {
    let sentence = "A boat comes back when the wind drops and the tide turns. ";
    let s = [origin(&sentence.repeat(6)), target("")].join("\n\n");
    for (width, count) in [(190, 4), (300, 3), (530, 2)] {
        let v = engine().compose(&book(&[&s], config("page:b", width))).unwrap();
        assert_eq!(v.page_count(), count);
        let id = v.page(0).unwrap().fragments[0].block;
        let mut line = 0;
        let mut end = 0;
        assert_eq!(v.locations(id).len(), count);
        for p in v.pages() {
            let f = &p.fragments[0];
            assert_eq!(id, f.block);
            assert_eq!(line, f.first_line);
            assert_eq!(f.last, p.index + 1 == count);
            for row in f.lines.iter() {
                let span = v.line_source(f, row).unwrap();
                assert_eq!(s[span.bytes()].trim_end(), row.text());
                assert!(span.start.utf8 >= end);
                end = span.end.utf8;
                line += 1;
            }
        }
        assert_eq!(end, s.find(sentence).unwrap() + sentence.len() * 6);
    }
}

#[test]
fn an_edit_in_carried_text_changes_its_receiver_and_cancellation_rolls_back() {
    let source = [origin(&numbered(8)), target("")].join("\n\n");
    let e = engine();
    let mut s = e.session(book(&[&source], config("page:b", 300))).unwrap();
    let first = s.compose().unwrap();
    let from = source.find("Story 5.").unwrap();
    let edit = Edit::new(&first, 0, from..from + 8, "Fifth.");
    let token = CancellationToken::new();
    let trial = s.edit_with(edit.clone(), &token, |ev| {
        if ev.page.is_some() {
            token.cancel();
        }
    });
    assert!(matches!(trial, Err(Error::Cancelled)));
    assert_eq!(s.snapshot().unwrap().revision(), first.revision());
    let latest = s.edit(edit).unwrap();
    let full = e.compose(latest.snapshot.document()).unwrap();
    assert!(latest.snapshot.pages().eq(full.pages()));
    assert_eq!(path(&first, 1, "body")[2], "Story 5.");
    assert_eq!(path(&latest.snapshot, 1, "body")[2], "Fifth.");
    assert!(latest.damage.iter().any(|d| d.page == 1));
}

#[test]
fn the_receivers_own_extra_pages_cannot_overwrite_a_waiting_story() {
    let source = [origin(&numbered(8)), target(&numbered(16).replace("Story", "Own"))].join("\n\n");
    let mut settings = config("page:b", 300);
    settings["pageTemplates"][2]["frames"][0]["overflow"] = json!({"continueIn":"next-page","mark":false});
    let v = engine().compose(&book(&[&source], settings)).unwrap();
    assert_eq!(v.page_count(), 4);
    assert_eq!(body(&v, 0).continues_to.as_ref(), Some(&body(&v, 3).id));
    assert_eq!(v.frame_successor(0, "body").unwrap().0.index, 3);
    assert_eq!(v.frame_predecessor(3, "body").unwrap().0.index, 0);
    assert_eq!(body(&v, 1).continues_to.as_ref(), Some(&body(&v, 2).id));
    assert_eq!(body(&v, 3).continued_from.as_ref(), Some(&body(&v, 0).id));
    assert!(path(&v, 2, "body").last().unwrap().ends_with("16."));
    assert_eq!(path(&v, 3, "body")[0], "Story 3.");
}

#[test]
fn reflow_at_a_smaller_measure_keeps_link_indices_and_supplementary_offsets() {
    let linked = "An *opening* paragraph with an introductory explanation and a long [linked phrase that continues through several lines after a change of measure](https://example.org) and a later **note** with a 🪶 quill.";
    let s = [origin(linked), target("")].join("\n\n");
    let v = engine().compose(&book(&[&s], config("page:b", 230))).unwrap();
    let mut matched = 0;
    let mut seen = false;
    for page in v.pages() {
        for (f, l) in page.lines() {
            let span = v.line_source(f, l).unwrap();
            assert_eq!(span.start.utf16, s[..span.start.utf8].encode_utf16().count());
            assert_eq!(span.end.utf16, s[..span.end.utf8].encode_utf16().count());
            seen |= l.text().contains("quill");
            if page.index > 0 {
                let b = v.chapter(f.block.chapter).unwrap().block(f.block.index).unwrap();
                for run in l.line.runs.iter() {
                    if let Some(i) = run.hyperlink_span() {
                        let link = &b.text.spans[i as usize];
                        assert!(matches!(link.role, postext_engine::Inline::Link(_)));
                        matched += 1;
                    }
                }
            }
        }
    }
    assert!(matched > 0 && seen);
}

#[test]
fn isolated_edits_preserve_link_addresses_in_each_snapshot() {
    let source = [origin(&numbered(8)), page("middle", "m", "aside", "Middle."), target("")].join("\n\n");
    let e = engine();
    let mut session = e.session(book(&[&source], config("page:b", 300))).unwrap();
    let before = session.compose().unwrap();
    let at = source.find("Middle.").unwrap();
    let update = session.edit(Edit::new(&before, 0, at..at + 7, "Here.")).unwrap();
    assert_eq!(update.reflow, postext_engine::Reflow::Paragraph);
    for v in [&before, &update.snapshot] {
        let (p, b) = v.frame_successor(0, "body").unwrap();
        assert!(std::ptr::eq(p, v.page(2).unwrap()) && std::ptr::eq(b, body(v, 2)));
        let (q, a) = v.frame_predecessor(p.index, &b.name).unwrap();
        assert!(std::ptr::eq(q, v.page(0).unwrap()) && std::ptr::eq(a, body(v, 0)));
    }
    assert_eq!(path(&before, 1, "aside"), ["Middle."]);
    assert_eq!(path(&update.snapshot, 1, "aside"), ["Here."]);
}

#[test]
fn the_frame_owns_its_style_fences_but_the_line_selects_only_ink() {
    let source = target(":::paragraphs{style=lede}\nOpening 🦊\n:::");
    let e = engine();
    let mut session = e.session(book(&[&source], config("page:b", 300))).unwrap();
    let first = session.compose().unwrap();
    let check = |v: &Snapshot, src: &str, line: &str| {
        let span = v.frame_source(0, "body").unwrap();
        assert_eq!(src[span.bytes()].trim_end(), format!(":::paragraphs{{style=lede}}\n{line}\n:::"));
        let f = &v.page(0).unwrap().frame_content("body").unwrap()[0];
        let r = v.line_source(f, &f.lines[0]).unwrap();
        assert_eq!(&src[r.bytes()], line);
        assert!(span.start.utf16 < r.start.utf16 && r.end.utf16 < span.end.utf16);
    };
    check(&first, &source, "Opening 🦊");
    let from = source.find("Opening").unwrap();
    let edit = Edit::new(&first, 0, from..from + 7, "Overture");
    let next = session.edit(edit).unwrap().snapshot;
    check(&next, &source.replace("Opening", "Overture"), "Overture 🦊");
    check(&first, &source, "Opening 🦊");
    assert_eq!(next.frame_source(0, "body"), e.compose(next.document()).unwrap().frame_source(0, "body"));
}

#[test]
fn the_destination_inherits_the_break_and_closer_from_the_originating_chapter() {
    let source = origin("Start\n\nBefore\n\n:::columnbreak\n\n:::paragraphs{style=lede}\nAfter\n\nEnd\n:::");
    let end = target("");
    let v = engine().compose(&book(&[&source, &end], config("page:b", 300))).unwrap();
    assert_eq!(path(&v, 0, "body"), ["Start", "Before"]);
    assert_eq!(path(&v, 1, "body"), ["After", "End"]);
    let sender = v.frame_source(0, "body").unwrap();
    let receiver = v.frame_source(1, "body").unwrap();
    assert_eq!(receiver.chapter, 0);
    assert_eq!(source[sender.bytes()].trim_end(), "Start\n\nBefore");
    assert_eq!(source[receiver.bytes()].trim_end(), ":::columnbreak\n\n:::paragraphs{style=lede}\nAfter\n\nEnd\n:::");
}

#[test]
fn the_closing_inset_fence_stays_with_its_last_visible_child() {
    let mut cfg = config("page:b#body", 500);
    cfg["pageTemplates"][0]["frames"][0]["width"] = json!({"unit":"px","value":500});
    cfg["pageTemplates"][0]["frames"][0]["height"] = json!({"unit":"px","value":161});
    cfg["bodyText"]["paragraphSpacing"] = json!({"value":13,"unit":"px"});
    let style = json!({"fontFamily":"EB Garamond","fontSize":{"unit":"px","value":38},
        "lineHeight":{"unit":"px","value":52},"firstLineIndent":{"unit":"px","value":0},
        "snapToGrid":false,"marginTop":0,"marginBottom":0,"textAlign":"left"});
    cfg["paragraphStyles"] = json!([postext_engine::merge_config(&style, &json!({"id":"one","name":"One"}))]);
    let padding = json!({"unit":"px","value":8});
    cfg["calloutStyles"] = json!([{"id":"aside","name":"Aside","body":style,"title":"",
        "padding":{"left":padding,"right":padding,"top":padding,"bottom":padding},
        "marginTop":0,"marginBottom":0,"stripe":{"enabled":false},"border":{"enabled":false},
        "icon":{"kind":"none"},"snapToGrid":false}]);
    let inset = ":::callout{type=aside}\n:::paragraphs{style=one}\nFirst line.\n:::\n\n:::paragraphs{style=one}\nSecond line.\n:::\n:::";
    let story = format!("{inset}\n\nThird line.\n\nFourth line.");
    let input = [origin(&story), target("")].join("\n\n");
    let v = engine().compose(&book(&[&input], cfg)).unwrap();
    assert_eq!(path(&v, 0, "body"), ["First line.", "Second line."]);
    assert_eq!(path(&v, 1, "body"), ["Third line.", "Fourth line."]);
    let a = v.frame_source(0, "body").unwrap();
    let b = v.frame_source(1, "body").unwrap();
    assert_eq!(&input[a.bytes()], inset);
    assert_eq!(&input[a.bytes().end..b.bytes().start], "\n\n");
    assert!(input[b.bytes()].starts_with("Third line."));
    let page = v.page(0).unwrap();
    let i = body(&v, 0).fragments.start;
    let box_area = page.fragments[i].callout.as_ref().unwrap();
    assert_eq!(page.fragment_flow_box(i + 1), Some(box_area.body));
    assert_ne!(page.fragment_flow_box(i), Some(box_area.body));
    assert!(page.fragment_flow_box(usize::MAX).is_none());
    let first = page.fragments[i + 1].lines[0].bounds;
    let second = page.fragments[i + 2].lines[0].bounds;
    assert!((second.y - first.bottom() - 13.).abs() < 1e-8);
}
fn marked_jump() -> Value {
    let mut settings = config("page:b", 360);
    let frame = &mut settings["pageTemplates"][0]["frames"][0];
    frame["height"] = json!({"value":200,"unit":"px"});
    frame["overflow"]["mark"] = "Next {page}".into();
    frame["overflow"]["fromMark"] = "Back {page}".into();
    settings
}

#[test]
fn the_printed_jump_uses_both_chapter_and_frame_before_delivering_pages() {
    let start = origin(&numbered(8)).replace("id=a", r#"id=a label="A""#);
    let end = target("").replace("id=b", r#"id=b label="B""#);
    let doc = book(&[&start, &end], marked_jump());
    let mut seen = [false; 2];
    let view = engine()
        .compose_with(&doc, &CancellationToken::new(), |event| {
            let Some(p) = event.page else {
                return;
            };
            let sheet = p.composed.as_ref().unwrap();
            let data = sheet.frame("body").unwrap();
            let [m] = sheet.continuation_marks(0) else { panic!("expected a jump mark") };
            assert_eq!(m.incoming, p.index == 1);
            assert!(sheet.continuation_marks(usize::MAX).is_empty());
            assert_eq!(data.marks[m.lines.clone()][0].text(), ["Next B", "Back A"][p.index]);
            seen[p.index] = true;
        })
        .unwrap();
    assert_eq!(seen, [true, true]);
    assert_eq!(body(&view, 0).id, body(&view, 1).id);
    assert_eq!(body(&view, 0).continues_to_chapter, Some(1));
    assert_eq!(body(&view, 1).continued_from_chapter, Some(0));
    assert!(view.pages().flat_map(|p| p.lines()).all(|(_, line)| line.text().starts_with("Story ")));
}

#[test]
fn cancelling_a_label_edit_keeps_the_old_marks_and_replaying_matches_a_cold_build() {
    let start = origin(&numbered(8));
    let end = target("").replace("id=b", r#"id=b label="Close""#);
    let e = engine();
    let mut session = e.session(book(&[&start, &end], marked_jump())).unwrap();
    let old = session.compose().unwrap();
    let at = end.find("Close").unwrap();
    let edit = Edit::new(&old, 1, at..at + 5, "Final");
    let token = CancellationToken::new();
    let interrupted = session.edit_with(edit.clone(), &token, |progress| {
        if let Some(page) = progress.page.filter(|p| p.index == 0) {
            assert_eq!(page.composed.as_ref().unwrap().frames[0].marks[0].text(), "Next Final");
            token.cancel();
        }
    });
    assert!(matches!(interrupted, Err(Error::Cancelled)));
    assert_eq!(session.snapshot().unwrap().revision(), old.revision());
    let after = session.edit(edit).unwrap().snapshot;
    let cold = e.compose(after.document()).unwrap();
    assert_eq!(body(&old, 0).marks[0].text(), "Next Close");
    assert_eq!(body(&after, 0).marks[0].text(), "Next Final");
    assert!(after.pages().eq(cold.pages()));
    assert_eq!(after.diagnostics(), cold.diagnostics());
}

#[cfg(feature = "publication")]
#[test]
fn the_epub_outline_follows_the_spine_when_a_heading_jumps_over_a_chapter() {
    use postext_engine::Format;

    let start = origin(&format!("{}\n\n## Continued\n\n### Detail", numbered(5)));
    let middle = "# Interlude";
    let end = target("");
    let view = engine().compose(&book(&[&start, middle, &end], config("page:b", 300))).unwrap();
    assert_eq!(view.page_count(), 4);
    assert!(path(&view, 3, "body").iter().any(|line| line.contains("Continued")));
    for format in [Format::EpubFixed, Format::Epub] {
        let file = view.export(format).unwrap();
        let entries = postext_compress::unzip(&file.bytes, 8_000_000).unwrap();
        for path in ["OEBPS/nav.xhtml", "OEBPS/toc.ncx"] {
            let item = entries.iter().find(|f| f.name == path.as_bytes()).unwrap();
            let text = std::str::from_utf8(&item.data).unwrap();
            let a = text.find("Continued").unwrap();
            let b = text.find("Interlude").unwrap();
            let c = text.find("Detail").unwrap();
            assert!(a < c);
            assert!(if format == Format::EpubFixed { b < a } else { c < b }, "{format:?} {path}: {text}");
            if format == Format::EpubFixed && path.ends_with("xhtml") {
                let body = text.split("epub:type=\"bodymatter\"").nth(1).unwrap();
                assert!(body.starts_with(" href=\"pages/page-0003.xhtml#"), "{body}");
            }
        }
    }
}
