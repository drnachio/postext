use postext_engine::{BlockKind, Inline, Parser, Source};
use serde_json::json;

#[test]
fn invisible_index_marks_at_block_boundaries_are_not_paragraphs() {
    let md = "Header\n\n:index{term=\"figures\"}:::callout{title=\"Demo\"}\nA :index[diagram]{sort=\"graph\"}.\n:::\n";
    let p = Parser::new().read(0, &Source::new(md), &json!({})).unwrap();
    assert_eq!(p.len(), 4);
    assert_eq!(p.block(1).unwrap().kind, BlockKind::Begin("callout".into()));
    assert_eq!(p.range(1).unwrap().start.utf8, md.find(":::callout").unwrap());
    assert_eq!(&*p.block(2).unwrap().text.value, "A diagram.");
    assert_eq!(&md[p.annotation_units(2, 0).unwrap()], ":index{term=\"figures\"}");
    assert_eq!(&md[p.annotation_units(2, 1).unwrap()], ":index[diagram]{sort=\"graph\"}");
    assert_eq!(p.block(2).unwrap().annotations[1].attrs["sort"], "graph");
    assert_eq!(p.block(3).unwrap().kind, BlockKind::End("callout".into()));
}

#[test]
fn generated_text_keeps_both_the_exchange_map_and_the_authored_expression() {
    let md = ":::terms\nav:\n  short: AV\n  long: audio visual\n:::\n\nUse :gls{av} and :gls{av}, :var{name}.\n";
    let p = Parser::new().read(0, &Source::new(md), &json!({"variables":{"name":"Jane Smith"}})).unwrap();
    let t = &p.block(1).unwrap().text;
    let offset = p.range(1).unwrap().start.utf16;
    assert_eq!(&*t.value, "Use audio visual (AV) and AV, Jane Smith.");
    for word in ["audio", "visual", "Jane", "Smith"] {
        let i = t.value.find(word).unwrap();
        let loc = t.original_range(i..i + word.len()).unwrap();
        assert_eq!(&md[offset + loc.start..offset + loc.end], if i < 20 { ":gls{av}" } else { ":var{name}" });
        assert_eq!(t.original(i), t.original(i + 1));
    }
    assert_eq!(&md[p.annotation_units(1, 1).unwrap()], ":gls{av}");
    assert_eq!(p.block(1).unwrap().annotations[0].attrs["index"], "postext-glossary");
}

#[test]
fn smart_quotes_follow_scopes_and_leave_code_intact() {
    let md = "\"Hello\" and \x60\"quotes\"\x60\n\n:::paragraphs{lang=fr}\n\"Bonjour\"\n:::\n\n'Tis a dog's life.";
    let p = Parser::new().read(0, &Source::new(md), &json!({"typography":{"quotes":"auto"},"locale":"en-us"})).unwrap();
    assert_eq!(&*p.block(0).unwrap().text.value, "“Hello” and \"quotes\"");
    let fr = p.block(2).unwrap();
    assert_eq!(fr.language.as_deref(), Some("fr"));
    assert_eq!(&*fr.text.value, "«\u{202f}Bonjour\u{202f}»");
    assert_eq!(fr.text.original(1), Some(0));
    assert_eq!(fr.text.original_range(2..9), Some(1..8));
    assert_eq!(&*p.block(4).unwrap().text.value, "’Tis a dog’s life.");
}

#[test]
fn exercise_gaps_and_code_callouts_retain_their_answer_and_line() {
    let md = ":::exercise{type=fill}\n1. Choose [[red|(blue)|green]]{mark=circle}.\n:::\n\n~~~rust {callouts}\nlet y = 2; // <1>\nprintln!(\"{y}\"); // <.>\n~~~";
    let p = Parser::new().read(0, &Source::new(md), &json!({})).unwrap();
    let s = &p.block(1).unwrap().text.spans[1];
    assert!(matches!(&s.role,Inline::Object(kind,inner) if &**kind=="gap" && &**inner=="red|(blue)|green"));
    assert_eq!(s.attrs["mark"], "circle");
    let list = p.block(3).unwrap();
    assert_eq!(&*list.text.value, "let y = 2;\nprintln!(\"{y}\");");
    assert_eq!(list.model.as_ref().unwrap()["callouts"][1]["numbers"], json!([2]));
    assert_eq!(list.text.original(11).unwrap() + p.range(3).unwrap().start.utf16, md.find("println").unwrap());
}

#[test]
fn active_variants_resolve_nested_conditions_without_a_scripting_runtime() {
    let md = ":::when{not (locale=de or teacher) and print}\nPrint\n:::\n:::otherwise{teacher}\nStaff\n:::\n:::otherwise\nOther\n:::\n";
    for (role, locale, expected) in
        [("teacher", "en", "Staff"), ("student", "de-AT", "Other"), ("student", "en-GB", "Print")]
    {
        let config = json!({"locale":locale,"conditions":{"axes":{"audience":{"values":["teacher","student"]}},"active":{"audience":role}}});
        let p = Parser::new().read(0, &Source::new(md), &config).unwrap();
        assert_eq!(p.len(), 1);
        assert_eq!(&*p.block(0).unwrap().text.value, expected);
    }
}

#[test]
fn book_glossary_supports_out_of_order_reads_and_dependency_updates() {
    use postext_engine::{Chapter, Document, Edit, Engine};
    let text = ":::terms\nav: {short: AV, long: audio visual}\n:::\n";
    let doc = Document::book(
        "Book",
        "en",
        vec![
            Chapter::new("one.md", "One", "Use :gls{av}."),
            Chapter::new("two.md", "Two", "Repeat :gls{av}."),
            Chapter::new("three.md", "Glossary", text),
        ],
        json!({}),
    )
    .unwrap();
    let line = |book: &Document, c| book.parse(c).unwrap().block(0).unwrap().text.value.clone();
    assert_eq!(&*line(&doc, 1), "Repeat AV.");
    assert_eq!(&*line(&doc, 0), "Use audio visual (AV).");
    let mut config = doc.config().clone();
    config["glossary"] = json!({"firstUse":{"scope":"chapter"}});
    assert_eq!(&*line(&doc.with_config(config).unwrap(), 1), "Repeat audio visual (AV).");
    let mut e = Engine::new();
    e.register_font("EB Garamond", &include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf")[..])
        .unwrap();
    let mut session = e.session(doc.clone()).unwrap();
    let before = session.compose().unwrap();
    let start = text.find("audio visual").unwrap();
    let changed = session.edit(Edit::new(&before, 2, start..start + 12, "amplified voice")).unwrap().snapshot;
    assert_eq!(&*changed.chapter(0).unwrap().block(0).unwrap().text.value, "Use amplified voice (AV).");
    let next = session.edit(Edit::new(&changed, 0, 4..12, "this")).unwrap().snapshot;
    assert_eq!(&*next.chapter(1).unwrap().block(0).unwrap().text.value, "Repeat amplified voice (AV).");
    assert_eq!(next.chapter(1).unwrap().block(0).unwrap().text.value, line(session.document(), 1));
    assert_eq!(&*before.chapter(0).unwrap().block(0).unwrap().text.value, "Use audio visual (AV).");
    assert_eq!(&*line(&doc, 1), "Repeat AV.");
}
