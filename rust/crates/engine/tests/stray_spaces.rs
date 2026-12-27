//! Untidy manuscripts give the blocks of 1.x. The stored ones have one odd
//! space each, beside a line that opens or closes a construction.
//! `migration/stray-spaces.py` writes them from 1.x.
use postext_engine::{BlockKind, Document, Edit, Engine, Inline, ParsedChapter, Parser, Snapshot, Source, vdt::Role};
use serde_json::{Value, json};

fn read(raw: &str) -> ParsedChapter {
    Parser::new().read(0, &Source::new(raw), &json!({"locale": "en"})).unwrap_or_else(|e| panic!("{raw:?}: {e}"))
}

fn blocks(chapter: &ParsedChapter) -> Value {
    let rows = (0..chapter.len()).map(|i| {
        let (block, range) = (chapter.block(i).unwrap(), chapter.range(i).unwrap());
        let (mut name, mut size) = ("", 0);
        let mut words = &*block.text.value;
        match &block.kind {
            BlockKind::Heading(level) => size = *level,
            BlockKind::ListItem(_, depth, _) => size = *depth,
            BlockKind::Resource(id) => name = id,
            BlockKind::Directive(kind) | BlockKind::Begin(kind) | BlockKind::End(kind) => name = kind,
            BlockKind::Math(tex) => words = tex,
            _ => (),
        }
        name = block.footnote.as_deref().unwrap_or(name);
        json!([block.kind.name(), name, size, words, range.start.utf16, range.end.utf16])
    });
    rows.collect()
}

fn words(raw: &str) -> String {
    read(raw).block(0).unwrap().text.value.to_string()
}

#[test]
fn odd_spaces_beside_a_construction_are_read_as_before() {
    let stored: Value = serde_json::from_str(include_str!("../../../migration/stray-spaces.json")).unwrap();
    let (mut seen, mut wrong) = (0, vec![]);
    for case in stored["cases"].as_array().unwrap() {
        let (name, raw) = (case[0].as_str().unwrap(), case[1].as_str().unwrap());
        let chapter = read(raw);
        // 1.x does not open a listing whose first line has a line separator in
        // it. The line that closes it then opens one to the end of the text.
        if matches!(name, "LS after fence" | "LS after tilde") {
            assert_eq!(case[3], json!(["unclosedCodeBlock"]), "{name}");
            assert!(chapter.diagnostics.is_empty(), "{name}: {:?}", chapter.diagnostics);
            assert!((0..chapter.len()).any(|i| chapter.block(i).unwrap().kind.name() == "code"), "{name}");
            continue;
        }
        seen += 1;
        let issues: Value = chapter.diagnostics.iter().map(|d| d.code).collect();
        let new = blocks(&chapter);
        // 1.x says nothing of a poem that is never closed.
        let poem = name == "NEL before the end of verse";
        let told = if poem { json!(["unclosedContainer"]) } else { case[3].clone() };
        if new != case[2] || issues != told {
            wrong.push(format!("{name} {raw:?}\n  1.x {} {}\n  new {new} {issues}", case[2], case[3]));
        }
    }
    assert_eq!(seen, 412);
    assert!(wrong.is_empty(), "{} of {seen}\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn a_mark_that_nothing_closes_is_text() {
    for (raw, expected) in [
        ("A ~~s, **b**, ~~s end", "A ~~s, b, ~~s end"),
        ("H~a **b** c~ d", "H~a b c~ d"),
        ("A~a ~~b~~ c~ x", "Aa b c x"),
        ("A~a ~~b~~ c", "A~a b c"),
        ("A *sla**bold**, x", "A *slabold, x"),
        ("*a** b", "a* b"),
        // A formula does not go over the address of a link, and one that
        // nothing closes leaves the rest as it is.
        ("He $ words [a](b$c) d $ e [a](b$c) d", "He $ words a d $ e a d"),
        ("a\u{c}b \u{c} c", "a b c"),
        ("a :chip[a :index[b] c] x", "a \u{e1a0} x"),
        (":ruby[base]", "base"),
        ("# Head\t\tgraph", "Head graph"),
        ("Head\t\tgraph", "Head\tgraph"),
    ] {
        assert_eq!(words(raw), expected, "{raw}");
    }
    // The words of a chip end at the first bracket.
    let text = &read("a :chip[b [c] d] x").block(0).unwrap().text.clone();
    assert_eq!(&*text.value, "a \u{e1a0} d] x");
    assert!(text.spans.iter().any(|s| matches!(&s.role, Inline::Object(_, label) if &**label == "b [c")));
}

#[test]
fn a_condition_without_its_brace_is_text() {
    let chapter = read("x\n\n:::when{pe\nAna: hi\n:::\n\nend");
    let words: Vec<_> = (0..chapter.len()).map(|i| chapter.block(i).unwrap().text.value.to_string()).collect();
    assert_eq!(words, ["x", ":::when{pe Ana: hi", ":::", "end"]);
}

#[test]
fn a_joined_line_keeps_the_place_of_its_end() {
    let chapter = read("> q\u{3000}\n> r");
    let text = &chapter.block(0).unwrap().text;
    assert_eq!(&*text.value, "q r");
    assert_eq!((0..3).map(|i| text.original(i).unwrap()).collect::<Vec<_>>(), [2, 4, 7]);
}

#[test]
fn an_empty_line_of_a_quotation_leaves_the_break_after_the_words() {
    for (source, words, places) in [
        ("> a\n>\n> b", "a b", [2, 3, 8]),
        ("> a\n>\n>\n> *b*", "a b", [2, 3, 11]),
        ("> a  \n>  \n> b", "a\u{2028}b", [2, 3, 12]),
    ] {
        let chapter = read(source);
        let text = &chapter.block(0).unwrap().text;
        assert_eq!(&*text.value, words);
        assert_eq!([0, 1, 2].map(|i| text.original(i).unwrap()), places, "{source:?}");
    }
}

/// The page and the words of each note.
fn notes(book: &Snapshot) -> Vec<(usize, String)> {
    let fragments = book.pages().flat_map(|p| p.fragments.iter().map(|f| (p.index, f)));
    let notes = fragments.filter(|(_, f)| matches!(f.role, Role::Note(_)));
    notes.map(|(page, f)| (page, book.line_text(f, f.lines[0].role).unwrap().value.to_string())).collect()
}

#[test]
fn a_call_that_nothing_defines_keeps_its_number_at_the_foot() -> postext_engine::Result<()> {
    let mut engine = Engine::new();
    for family in ["EB Garamond", "Open Sans"] {
        engine
            .register_font(family, &include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf")[..])?;
    }
    let text = "One[^a] and two[^b], and one again[^a].\n\n[^b]: The second.\n";
    let config = json!({"locale": "en"});
    let mut session = engine.session(Document::markdown(text).with_config(config)?)?;
    let before = session.compose()?;
    assert_eq!(notes(&before), [(0, "1\u{2002}".into()), (0, "2\u{2002}The second.".into())]);
    assert_eq!(before.pages().next().unwrap().note_areas.len(), 1);
    // The definition comes later, and goes away again.
    let (end, more) = (text.len(), "\n[^a]: The first.\n");
    let after = session.edit(Edit::new(&before, 0, end..end, more))?.snapshot;
    assert_eq!(notes(&after), [(0, "1\u{2002}The first.".into()), (0, "2\u{2002}The second.".into())]);
    let back = session.edit(Edit::new(&after, 0, end..end + more.len(), ""))?.snapshot;
    assert_eq!(notes(&back), notes(&before));
    let config = json!({"locale": "en", "footnotes": {"placement": "chapterEnd"}});
    let ends = engine.compose(&Document::markdown(text).with_config(config)?)?;
    assert_eq!(notes(&ends), notes(&before));
    Ok(())
}
