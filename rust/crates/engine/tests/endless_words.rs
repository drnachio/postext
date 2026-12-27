//! A file written in the text is one word of many thousands of letters. The
//! time to set it must not grow with the square of its length.
use postext_engine::{Chapter, Document, Engine};
use serde_json::json;
use std::time::{Duration, Instant};

const ROMAN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");

#[test]
fn a_file_pasted_in_the_text_is_set_in_time() {
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", ROMAN).unwrap();
    let data: String = (0..30_000_u32).map(|i| b"aZ3/kQ+7mTx=-_9c"[(i * i / 7 % 16) as usize] as char).collect();
    let (macros, plain) = ("\\begin{matrix}".repeat(900), "abcdefgh".repeat(3000));
    for (name, text) in [
        ("data", format!("An image: data:image/png;base64,{data} and more words.")),
        ("macros", format!("{{#map width=5{macros}}} and more words.")),
        ("letters", format!("Then {plain} and more words.")),
        ("marked", format!("Then **{data}** and *more* words.")),
        ("numbers", format!("Then tw:val={} and more words.", "\"99999999999\"w:val=".repeat(240))),
        ("brackets", format!("Then {} and more words.", ":index[".repeat(260))),
        ("accents", format!("Then {} and more words.", "é-".repeat(3000))),
        ("khmer", format!("Then {} and more words.", "ស".repeat(4000))),
    ] {
        for locale in ["en", "ca", "ar"] {
            let chapter = Chapter::new("a.md", "A", text.as_str());
            let doc = Document::book("A", locale, vec![chapter], json!({"locale": locale})).unwrap();
            let start = Instant::now();
            let view = engine.compose(&doc).unwrap();
            let time = start.elapsed();
            println!("{name} {locale}: {time:?}, {} pages", view.pages().count());
            assert!(time < Duration::from_secs(20), "{name} {locale}: {time:?}");
            assert!(
                matches!(name, "brackets" | "numbers" | "accents" | "khmer") || view.pages().count() > 1,
                "{name} {locale}"
            );
        }
    }
}
