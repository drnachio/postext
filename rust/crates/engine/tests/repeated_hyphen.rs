//! A compound that breaks at its hyphen repeats it on the next line. The
//! mark is painted, and it is not part of the words that a reader copies.
#![cfg(feature = "publication")]
use postext_engine::{CONFIG_VERSION, Chapter, Engine, Format, OpenOptions, Snapshot};
use serde_json::{Value, json};

const TEXT: &str = "O guarda-chuva e o vice-presidente vão com a segunda-feira. Um pós-graduado, bem-aventurado, \
    traz o guarda-chuva da vice-presidente à segunda-feira, e a pós-graduada vai com o guarda-chuva.";

fn book(repeat: bool) -> Snapshot {
    let mut engine = Engine::new();
    engine
        .register_font("EB Garamond", &include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf")[..])
        .unwrap();
    let config = json!({"bodyText":{"repeatHyphen":repeat},"layout":{"layoutType":"single"},
        "page":{"sizePreset":"custom","width":{"value":9,"unit":"cm"},"height":{"value":12,"unit":"cm"}}});
    let manifest = json!({"version":1,"id":"text","name":"Text","locale":"pt-PT","configVersion":CONFIG_VERSION,
        "markdown":"one.md","config":config,"resources":[]});
    let doc = OpenOptions::default()
        .from_parts(manifest, vec![Chapter::new("one.md", "", TEXT)], Default::default())
        .unwrap();
    engine.compose(&doc).unwrap()
}

fn lines(book: &Snapshot) -> Vec<Value> {
    let tree = book.document_tree();
    let pages = tree["pages"].as_array().unwrap().iter();
    let columns = pages.flat_map(|p| p["columns"].as_array().unwrap());
    let blocks = columns.flat_map(|c| c["blocks"].as_array().unwrap());
    blocks.flat_map(|b| b["lines"].as_array().unwrap().iter().cloned()).collect()
}

#[test]
fn a_line_opens_with_the_hyphen_of_the_one_before() {
    let opens = |l: &&Value| l["text"].as_str().unwrap().starts_with('-');
    let with = lines(&book(true));
    let marked: Vec<_> = with.iter().filter(opens).collect();
    assert!(!marked.is_empty());
    assert!(marked.iter().all(|l| l["repeatedHyphen"] == true));
    // The line before ends with the hyphen that the author wrote.
    for pair in with.windows(2).filter(|p| p[1]["repeatedHyphen"] == true) {
        assert!(pair[0]["text"].as_str().unwrap().ends_with('-'), "{pair:?}");
    }
    assert_eq!(lines(&book(false)).iter().filter(opens).count(), 0);
}

#[test]
fn a_reader_copies_the_words_as_they_were_written() {
    let book = book(true);
    let html = String::from_utf8(book.export(Format::Html).unwrap().bytes).unwrap();
    assert!(!html.contains(">-"), "a line of the text layer opens with the mark");
    #[cfg(feature = "pdf")]
    {
        let marks = lines(&book).iter().filter(|l| l["repeatedHyphen"] == true).count();
        let pdf = streams(&book.export(Format::Pdf).unwrap().bytes);
        assert!(pdf.matches("/ActualText <FEFF>").count() >= marks);
    }
}

/// The content of a file with its streams open.
#[cfg(feature = "pdf")]
fn streams(bytes: &[u8]) -> String {
    let find = |b: &[u8], w: &[u8]| b.windows(w.len()).position(|s| s == w);
    let mut out = String::new();
    let mut rest = bytes;
    while let Some(at) = find(rest, b"stream\n") {
        rest = &rest[at + 7..];
        let Some(end) = find(rest, b"\nendstream") else { break };
        // Two bytes open a zlib stream and four close it.
        if let Some(Ok(data)) =
            rest[..end].get(2..end.saturating_sub(4)).map(|b| postext_compress::inflate_raw(b, 1 << 22))
        {
            out.push_str(&String::from_utf8_lossy(&data));
        }
        rest = &rest[end + 10..];
    }
    out
}
