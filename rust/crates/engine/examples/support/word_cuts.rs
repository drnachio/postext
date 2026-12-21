//! Observe VDT break flags and preflight independently of line geometry.
use postext_engine::Snapshot;
use serde_json::{Value, json};

pub(super) fn project(doc: &Snapshot) -> Value {
    let (mut words, mut ranges, mut flags, mut overflow) = (vec![], vec![], vec![], vec![]);
    let mut divisions = vec![];
    for page in doc.pages() {
        for f in page.fragments.iter() {
            for l in f.lines.iter() {
                let i = words.len();
                let s = doc.line_source(f, l).unwrap().utf16();
                words.push(json!([page.index, doc.exchange_line_text(f, l)]));
                ranges.push([s.start, s.end]);
                let line = &l.line;
                if line.hyphenated || line.hard_hyphen {
                    flags.push(json!([i, line.hyphenated, line.hard_hyphen]));
                }
                if let Some(reason) = line.word_divided {
                    let kind = match reason {
                        postext_engine::WordDivision::Character => "character",
                        postext_engine::WordDivision::Syllable => "syllable",
                    };
                    divisions.push(json!([i, kind]));
                }
                if line.word_overflow || line.number_overflow {
                    overflow.push(json!([i, line.word_overflow, line.number_overflow]));
                }
            }
        }
    }
    let mut findings = vec![];
    for (i, d) in doc.diagnostics().iter().enumerate() {
        assert_ne!(d.code, "emergency-break", "duplicate or unanchored word finding");
        if !matches!(
            d.code,
            "wordDividedByCharacter" | "wordDividedBySyllable" | "numberOverflow" | "unbreakableWordOverflow"
        ) {
            continue;
        }
        let s = d.source.unwrap().utf16();
        let line = doc.line(doc.diagnostic_line(i).unwrap()).unwrap();
        findings.push(json!([d.code, d.page, s.start, s.end, line.text()]));
    }
    json!({"words":words,"ranges":ranges,"flags":flags,"divisions":divisions,"overflow":overflow,"findings":findings})
}
