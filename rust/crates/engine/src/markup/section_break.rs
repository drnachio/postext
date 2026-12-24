//! What a thematic break prints. The reader takes it as blank lines, and
//! `bodyText.sectionBreak` can set their number or a centred ornament,
//! which is a paragraph of a style of its own.
use super::{At, Attributes, Block, BlockKind, Text};
use serde_json::{Value, json};

const STYLE: &str = "__postext-section-break";

fn ornament(config: &Value) -> Option<&str> {
    let settings = &config["bodyText"]["sectionBreak"];
    (settings["design"] == "ornament")
        .then(|| settings["ornament"].as_str().map(str::trim).filter(|s| !s.is_empty()).unwrap_or("* * *"))
}

/// Whether a block stands for a thematic break of the source.
#[cfg(feature = "publication")]
pub(crate) fn stands(b: &Block) -> bool {
    b.model.as_ref().is_some_and(|m| m["construct"] == "break")
}

/// Whether a block only opens or closes the paragraph of an ornament.
#[cfg(feature = "publication")]
pub(crate) fn fence(b: &Block) -> bool {
    b.attrs.get("style").is_some_and(|style| style == STYLE)
}

/// Add a thematic break to the blocks, as the settings ask for it.
pub(super) fn push((at, mut b): At, config: &Value, blocks: &mut Vec<At>) {
    let Some(text) = ornament(config) else {
        if let Some(n) = config["bodyText"]["sectionBreak"]["lines"].as_f64() {
            b.attrs.insert("lines".into(), n.round().clamp(1., 10.).to_string());
        }
        blocks.push((at, b));
        return;
    };
    let fence = |kind| {
        let attrs = Attributes::from([("style".to_owned(), STYLE.to_owned())]);
        At::from((at, Block { attrs, ..Block::new(kind, b.length) }))
    };
    blocks.push(fence(BlockKind::Begin("paragraphs".into())));
    let close = fence(BlockKind::End("paragraphs".into()));
    b.kind = BlockKind::Paragraph;
    b.text = Text::plain(text, 0);
    // Every character stands for the whole marker.
    b.text.set_map(text.encode_utf16().map(|_| 0));
    blocks.extend([(at, b), close]);
}

/// Declare the paragraph style of the ornament for a document that sets one.
pub(crate) fn declare(settings: &mut Value) {
    if ornament(settings).is_none() {
        return;
    }
    let zero = json!({"value":0,"unit":"em"});
    let style = json!({"id":STYLE,"name":"Section break","textAlign":"center","indent":zero,
        "firstLineIndent":zero,"hangingIndent":zero,"hyphenation":false});
    match &mut settings["paragraphStyles"] {
        Value::Array(list) => list.push(style),
        list => *list = json!([style]),
    }
}
