//! Public geometry contracts at the boundary between a raised or sunk
//! initial and the rest of the same attributed paragraph.
use postext_engine::{
    Affinity, CancellationToken, Chapter, Command, Document, Edit, Engine, Error, Fragment, InitialNotice, Position,
    Selection, Snapshot, Target, vdt::LineRole,
};
use serde_json::{Value, json};

const STORY: &str = "Half past six in the morning. The sky at the edge of the city is still grey. A bee leaves the hive and flies towards a garden full of white roses. A second bee comes and then another.";
fn px(n: usize) -> Value {
    json!({"value":n,"unit":"px"})
}
fn engine() -> Engine {
    let mut e = Engine::new();
    e.register_font(
        "EB Garamond",
        include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf").as_slice(),
    )
    .unwrap();
    e
}
fn story(text: &str, cap: Value, height: usize) -> Document {
    let style = json!({"fontSize":px(31),"fontFamily":"EB Garamond","lineHeight":px(42),"fontWeight":400,
        "hyphenation":{"enabled":false},"textAlign":"left","firstLineIndent":px(0)});
    let mut named = style.clone();
    named["id"] = "start".into();
    named["dropCap"] = cap;
    let page = json!({"width":px(656),"height":px(height+132),"margins":{"top":px(66),"bottom":px(66),"left":px(66),"right":px(66)}});
    let config = json!({"page":page,"layout":{"layoutType":"single"},"bodyText":style,"paragraphStyles":[named],
        "header":{"elements":[]},"footer":{"elements":[]}});
    Document::book(
        "Morning",
        "en",
        vec![Chapter::new("one.md", "Garden", format!(":::paragraphs{{style=start}}\n{text}\n:::").as_str())],
        config,
    )
    .unwrap()
}
fn opening(view: &Snapshot) -> &Fragment {
    view.page(0).unwrap().fragments.iter().find(|f| f.opening.is_some()).unwrap()
}
fn cap_lines(v: &Snapshot) -> usize {
    v.pages().flat_map(|p| p.lines()).filter(|(_, l)| l.role == LineRole::Initial).count()
}
fn eq(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} vs {b}");
}

#[test]
fn hung_quote_and_letter_are_editable_outside_the_paragraph() {
    let text = format!("“{STORY}”");
    let v = engine().compose(&story(&text, json!({"lines":4,"sink":2,"punctuation":"hang"}), 630)).unwrap();
    let f = opening(&v);
    let initial = f.opening.as_ref().unwrap().initial.as_ref().unwrap();
    let [left, letter, first, next, ..] = f.lines.as_ref() else { panic!() };
    assert_eq!(left.role, LineRole::Hanging);
    assert_eq!(letter.role, LineRole::Initial);
    assert_eq!(first.role, LineRole::Body);
    assert_eq!(&*initial.word, "“Half");
    assert_eq!(initial.word_rest, 3);
    eq(initial.rise, 84.);
    eq(first.bounds.y, 150.);
    eq(letter.bounds.y + letter.line.baseline, next.bounds.y + next.line.baseline);
    eq(left.bounds.y + left.line.baseline, first.bounds.y + first.line.baseline);
    for (l, word) in [(left, "“"), (letter, "H")] {
        assert_eq!(l.text(), word);
        let source = v.line_source(f, l).unwrap();
        assert_eq!(v.selected_source(Selection::from(source), "").unwrap(), word);
        let position = Position::new(0, source.start.utf8);
        let c = v.caret(position, Affinity::Downstream).unwrap();
        assert_eq!(v.line(c.line).unwrap().role, l.role);
        assert_eq!(v.carets(c.line).unwrap().len(), 2);
        let ink = l.ink_bounds().unwrap();
        let point = postext_engine::Point::new(ink.center().x, ink.y + ink.height * 0.25);
        assert!(!f.bounds.contains(point), "{word} {ink:?} {:?}", f.bounds);
        let picked = v.caret_at(0, point).unwrap();
        assert_eq!(picked.line, c.line);
        let hit = v.hit_test(0, point).unwrap();
        assert!(matches!(hit.target,Target::Text(t) if t.line==c.line));
        assert_eq!(hit.source, source);
        let marks = v.highlights(&[Selection::from(source)]).unwrap();
        assert_eq!(marks.len(), 1);
        assert_eq!(marks[0].line, Some(c.line.line));
        let list = v.display_region(0, ink).unwrap();
        assert!(
            list.commands.iter().any(|cmd| matches!(cmd, Command::Glyphs(g) if g.text==word && !g.glyphs.is_empty()))
        );
    }
}

#[test]
fn opening_ranges_include_markup_but_glyphs_follow_their_graphemes() {
    let e = engine();
    for letter in ["H", "A\u{301}", "𝔸", "1"] {
        let v = e
            .compose(&story(
                &format!("[{letter}alf past](https://example.org) six in the morning. {STORY}"),
                json!({"leadIn":{"words":3}}),
                812,
            ))
            .unwrap();
        let f = opening(&v);
        let l = &f.lines[0];
        let first = &f.lines[1];
        assert_eq!(l.text(), letter);
        let count = letter.encode_utf16().count();
        assert_eq!(l.line.plain, 0..count);
        assert_eq!(l.line.source, 0..count + 1);
        assert_eq!(first.line.plain.start, count);
        assert_eq!(first.line.source.start, count + 1);
        let source = &v.block(f.block).unwrap().text;
        for l in f.lines.iter() {
            for run in l.line.runs.iter() {
                if let Some(i) = run.span {
                    assert!(source.spans.get(i as usize).is_some(), "{run:?}");
                }
            }
        }
        assert_eq!(l.line.runs[0].hyperlink_span(), Some(0));
        assert_eq!(first.line.runs[0].hyperlink_span(), Some(0));
        let source = v.line_source(f, l).unwrap();
        assert_eq!(v.selected_source(Selection::from(source), "").unwrap(), format!("[{letter}"));
        assert!(!l.line.glyphs.is_empty());
        assert!(l.line.glyphs.iter().all(|g| g.source() == (1..1 + count)));
        let stops =
            v.carets(v.caret(Position::new(0, source.start.utf8 + 1), Affinity::Downstream).unwrap().line).unwrap();
        assert_eq!(stops.len(), 2);
        assert_eq!(stops[0].offset.utf8, source.start.utf8 + 1);
        assert_eq!(stops[1].offset.utf8, source.end.utf8);
    }
}

#[test]
fn short_letters_marks_and_joining_pairs_keep_the_entire_text() {
    let e = engine();
    for (s, reason) in [
        ("A", InitialNotice::EmptyBody),
        ("A\u{301}", InitialNotice::EmptyBody),
        ("— Near", InitialNotice::NoLetter),
        ("بَاب", InitialNotice::JoiningScript),
    ] {
        let v = e.compose(&story(s, json!({}), 420)).unwrap();
        let f = opening(&v);
        assert_eq!(f.opening.as_ref().unwrap().notice, Some(reason));
        assert_eq!(cap_lines(&v), 0);
        assert_eq!(f.lines[0].text(), s);
        let d = v.diagnostics().iter().find(|d| d.code == "dropCap").unwrap();
        assert_eq!(d.page, Some(0));
        assert_eq!(d.source, v.source(f.block));
    }
}

#[test]
fn only_the_first_fragment_has_a_letter_and_its_warning_stops_at_the_cut() {
    let v = engine().compose(&story(STORY, json!({"lines":3}), 85)).unwrap();
    assert!(v.page_count() > 1);
    let f = opening(&v);
    assert_eq!(f.opening.as_ref().unwrap().notice, Some(InitialNotice::Split));
    assert_eq!(cap_lines(&v), 1);
    let d = v.diagnostics().iter().find(|d| d.code == "dropCap").unwrap();
    let span = d.source.unwrap();
    assert_eq!(span.start, v.source(f.block).unwrap().start);
    assert_eq!(span.end, v.line_source(f, f.lines.last().unwrap()).unwrap().end);
    assert!(span.end.utf8 < v.source(f.block).unwrap().end.utf8);
    assert!(v.pages().skip(1).flat_map(|p| p.fragments.iter()).all(|f| f.opening.is_none()));
}

#[test]
fn reserved_space_and_declined_initials_survive_edits_and_cancellation() {
    let e = engine();
    let config = json!({"each":true});
    let original = story("Day.\n\nA", config.clone(), 168);
    let mut s = e.session(original).unwrap();
    let old = s.compose().unwrap();
    assert_eq!(old.page_count(), 1);
    assert_eq!(cap_lines(&old), 1);
    let head = opening(&old);
    eq(head.bounds.height, 126.);
    let at = old.source(head.block).unwrap().start.utf8;
    let edit = Edit::new(&old, 0, at..at + 1, "Wi");
    let cancel = CancellationToken::new();
    assert!(matches!(s.edit_with(edit.clone(), &cancel, |_| cancel.cancel()), Err(Error::Cancelled)));
    assert_eq!(s.snapshot().unwrap().revision(), old.revision());
    let after = s.edit(edit).unwrap().snapshot;
    let fresh = e.compose(&story("Wiay.\n\nA", config, 168)).unwrap();
    assert!(after.pages().eq(fresh.pages()));
    assert_eq!(after.diagnostics(), fresh.diagnostics());
    assert_eq!(opening(&after).lines[0].text(), "W");
    assert_eq!(head.lines[0].text(), "D");
}

#[test]
fn preview_and_replace_an_opening_without_counting_it_as_a_body_line() {
    let e = engine();
    for config in
        [json!({}), json!({"punctuation":"hang","leadIn":{"words":3}}), json!({"sink":2,"leadIn":{"words":"line"}})]
    {
        let doc = story(STORY, config, 740);
        let mut session = e.session(doc).unwrap();
        let original = session.compose().unwrap();
        let mut view = original.clone();
        let at = view.source(opening(&view).block).unwrap().start.utf8;
        for (old, new) in [("H", "“H"), ("“H", "“W"), ("“W", "H"), ("sky", "day"), ("day", "sky")] {
            let from = at + if matches!(old, "sky" | "day") { STORY.find("sky").unwrap() } else { 0 };
            let edit = Edit::new(&view, 0, from..from + old.len(), new);
            let preview = session.preview(edit.clone()).unwrap().expect("eligible opening");
            assert!(preview.paragraph.initial().is_some());
            assert_eq!(session.snapshot().unwrap().revision(), view.revision());
            let update = session.edit(edit).unwrap();
            let after = update.snapshot;
            let fresh = e.compose(after.document()).unwrap();
            assert!(after.pages().eq(fresh.pages()), "{old} -> {new}");
            assert_eq!(after.diagnostics(), fresh.diagnostics());
            let fragment = opening(&after);
            assert_eq!(fragment.opening, preview.paragraph.opening);
            assert!(
                fragment
                    .lines
                    .iter()
                    .filter(|l| l.role == LineRole::Body)
                    .map(|l| &l.line)
                    .eq(preview.paragraph.lines.iter())
            );
            assert_eq!(preview.preserves_flow, update.reflow == postext_engine::Reflow::Paragraph);
            if old == "sky" || old == "day" {
                assert!(preview.preserves_flow, "{old} -> {new}");
            }
            if preview.preserves_flow {
                assert_eq!(update.damage[0].block, Some(fragment.block));
                let damage = update.damage[0].bounds;
                for dirty in [opening(&view).paint_bounds(), fragment.paint_bounds()] {
                    assert!(
                        dirty.x >= damage.x
                            && dirty.right() <= damage.right()
                            && dirty.y >= damage.y
                            && dirty.bottom() <= damage.bottom()
                    );
                }
            }
            view = after;
        }
        assert!(original.pages().eq(view.pages()));
    }
}

#[test]
fn a_new_warning_disables_local_commit_and_survives_the_next_edit() {
    let e = engine();
    let mut session = e.session(story(STORY, json!({}), 800)).unwrap();
    let view = session.compose().unwrap();
    let at = view.source(opening(&view).block).unwrap().start.utf8;
    for (from, to) in [(STORY, "B"), ("B", STORY), ("H", "\u{10ffff}"), ("\u{10ffff}", "H")] {
        let view = session.snapshot().unwrap().clone();
        let edit = Edit::new(&view, 0, at..at + from.len(), to);
        let preview = session.preview(edit.clone()).unwrap().unwrap();
        assert!(!preview.preserves_flow);
        let update = session.edit(edit).unwrap();
        assert_eq!(update.reflow, postext_engine::Reflow::Publication);
        let fresh = e.compose(update.snapshot.document()).unwrap();
        assert!(update.snapshot.pages().eq(fresh.pages()));
        assert_eq!(update.snapshot.diagnostics(), fresh.diagnostics());
        if to == "B" || to == "\u{10ffff}" {
            assert!(!fresh.diagnostics().is_empty());
        }
    }
}

#[test]
fn the_initial_is_placed_once_across_page_cuts_and_a_cancelled_replacement() {
    let mut e = engine();
    e.options_mut().strict_fonts = true;
    let mut session = e.session(story(&STORY.repeat(3), json!({"punctuation":"hang","lines":2}), 175)).unwrap();
    let original = session.compose().unwrap();
    assert!(original.page_count() > 1);
    let at = original.source(opening(&original).block).unwrap().start.utf8;
    let edit = Edit::new(&original, 0, at..at + 1, "“H");
    let preview = session.preview(edit.clone()).unwrap().unwrap();
    assert!(preview.preserves_flow);
    assert_eq!(&*preview.paragraph.initial().unwrap().hanging.as_ref().unwrap().text, "“");
    let cancel = CancellationToken::new();
    let mut progress = 0;
    let failed = session.edit_with(edit.clone(), &cancel, |event| {
        if event.page.is_some() {
            progress += 1;
            cancel.cancel();
        }
    });
    assert!(matches!(failed, Err(Error::Cancelled)));
    assert_eq!(progress, 1);
    assert_eq!(session.snapshot().unwrap().revision(), original.revision());
    let committed = session.edit(edit.clone()).unwrap();
    assert_eq!(committed.reflow, postext_engine::Reflow::Paragraph);
    let new = committed.snapshot;
    assert_eq!(cap_lines(&new), 1);
    assert_eq!(committed.damage.len(), new.page_count());
    let fresh = e.compose(new.document()).unwrap();
    assert!(new.pages().eq(fresh.pages()));
    assert_eq!(new.diagnostics(), fresh.diagnostics());
    for place in new.locations(opening(&new).block) {
        let f = new.fragment(*place).unwrap();
        for l in f.lines.iter() {
            let span = new.line_source(f, l).unwrap();
            let p = Position::new(0, span.start.utf8);
            assert_eq!(new.caret(p, Affinity::Downstream), fresh.caret(p, Affinity::Downstream));
        }
    }
    assert!(matches!(session.edit(edit), Err(Error::StaleRevision)));
    let missing = Edit::new(&new, 0, at..at + "“H".len(), "\u{20000}");
    let preview = session.preview(missing.clone()).unwrap().unwrap();
    assert!(preview.paragraph.missing_glyphs() > 0 && !preview.preserves_flow);
    assert!(matches!(session.edit(missing), Err(Error::MissingFont(_))));
    assert_eq!(session.snapshot().unwrap().revision(), new.revision());
    assert_eq!(opening(&original).lines[0].text(), "H");
}
