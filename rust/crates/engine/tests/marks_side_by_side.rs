//! Marks that touch: what follows the bracket of a mark, what a colon or a
//! bracket stands before, and thousands of marks that nothing closes. The
//! texts are those of 1.x.
use postext_engine::{Chapter, Document, Engine, Parser, Source};
use serde_json::json;
use std::time::{Duration, Instant};

const ROMAN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");

fn words(text: &str) -> String {
    let chapter = Parser::new().read(0, &Source::new(text), &json!({"locale": "en"})).unwrap();
    chapter.block(0).map_or(String::new(), |b| b.text.value.to_string())
}

#[test]
fn braces_after_a_mark_that_takes_none_stay() {
    for (text, read) in [
        // A word with its reading is not the attributes of the mark before it.
        (":name[張]{漢|か}", "張漢"),
        (":ruby[張]{漢|か}", "張漢"),
        (":span[w]{漢字|かんじ}", "w漢字"),
        (":ruby[東京]{rt=\"とう|きょう\"}", "東京"),
        (":name[w]{a|b}", "w"),
        (":smallcaps[w]{漢字|かんじ}", "w漢字"),
        (":smallcaps[w]{a}", "w{a}"),
        (":underline[w]{a}", "w{a}"),
        (":tcy[12]{a}", "12{a}"),
        (":mark[w]{a}", "w"),
    ] {
        assert_eq!(words(text), read, "{text}");
    }
}

#[test]
fn a_mark_can_stand_after_a_colon_or_a_bracket() {
    for (text, read) in [
        ("see::ref{id=\"x\"} and", "see:\u{2063} and"),
        ("c::smallcaps[w]", "c:w"),
        ("c:::tab d", "c::\td"),
        ("c::index[w] d", "c::index[w] d"),
        ("post-@fig:one", "post-\u{2063}"),
        ("[a]@fig:one", "[a]\u{2063}"),
        ("[a]@key", "[a]@key"),
        ("a@fig:one", "a@fig:one"),
        (":tab1", "\t1"),
        (":tab漢", ":tab漢"),
    ] {
        assert_eq!(words(text), read, "{text}");
    }
}

/// A picture inside a sentence prints nothing and takes the space before it,
/// but not one that stands before the mark around it.
#[test]
fn a_mark_with_only_a_picture_is_empty() {
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", ROMAN).unwrap();
    for mark in [":ruby[![w](p.png)]{rt=\"r\"}", ":rtl[![w](p.png)]", "**![w](p.png)**", "[![w](p.png)](u)"] {
        let text = format!("pre {mark} post");
        assert_eq!(words(&text), "pre post", "{text}");
        for text in [text, format!("pre {mark}"), mark.to_string()] {
            let doc =
                Document::book("A", "en", vec![Chapter::new("a.md", "A", text)], json!({"locale": "en"})).unwrap();
            engine.compose(&doc).unwrap();
        }
    }
}

#[test]
fn marks_that_nothing_closes_are_read_in_time() {
    for mark in [":index[", ":chip[:index[", "$a](", "$a](<", "$a](b \"", "<", "<a", "<!--", "*", "**", "a *b **"] {
        let text = format!("a *b [x](y) {}", mark.repeat(200_000 / mark.len()));
        let start = Instant::now();
        assert!(!words(&text).is_empty());
        let time = start.elapsed();
        println!("{mark:?}: {time:?}");
        assert!(time < Duration::from_secs(10), "{mark:?}: {time:?}");
    }
}
