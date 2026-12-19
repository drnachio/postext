//! Compare paragraph decisions independently of pagination.
mod support;
use postext_engine::{BlockKind, Chapter, Composer, Document, Parser, Styles};
use serde_json::{Value, json};
use std::io::{self, BufRead};
use support::px;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut composer = Composer::new(support::fonts()?);
    let mut parser = Parser::new();
    let (mut paragraphs, mut lines) = (0, 0);
    for line in io::stdin().lock().lines() {
        let v: Value = serde_json::from_str(&line?)?;
        let source = v["markdown"].as_str().unwrap();
        let doc = Document::book(
            "Probe",
            v["config"]["locale"].as_str().unwrap_or("en"),
            vec![Chapter::new("x.md", "", source)],
            v["config"].clone(),
        )?;
        let styles = Styles::for_document(&doc)?;
        let parsed = parser.chapter(&doc, 0)?;
        let frame = styles.page.frames(0, false)[0];
        let mut result = vec![];
        for (i, b) in parsed.blocks().enumerate() {
            if !matches!(
                b.kind,
                BlockKind::Heading(_) | BlockKind::Paragraph | BlockKind::ListItem(..) | BlockKind::Quote
            ) {
                continue;
            }
            let style = styles.of(b);
            let content = composer.paragraph(b, &style, styles.page.writing.measure(frame))?;
            let start = parsed.range(i).unwrap().start.utf16;
            for l in content.lines.iter() {
                result.push(json!([
                    l.text.as_ref(),
                    l.source.start + start,
                    l.source.end + start,
                    px(l.offset + frame.x),
                    px(l.natural),
                    px(l.height),
                    l.hyphenated,
                    l.space_ratio.map(|v| (v * 1e6).round() as i64)
                ]));
                lines += 1;
            }
            paragraphs += 1;
        }
        println!("{}", json!({"id":v["id"],"lines":result}));
    }
    eprintln!("{paragraphs} paragraphs, {lines} lines");
    Ok(())
}
