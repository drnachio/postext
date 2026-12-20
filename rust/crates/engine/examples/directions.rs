//! Emit positioned glyphs and source ranges for the mixed direction corpus.
//! Input rows come from rust/migration/composed/directions.mjs.
#[path = "support/timings.rs"]
mod timings;
use postext_engine::{Alignment, Composer, Document, FontLibrary, Styles, WritingMode};
use serde_json::{Value, json};
use std::io::{self, BufRead};
use timings::Recorder;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut fonts = FontLibrary::new();
    fonts.register("Latin", &include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf")[..])?;
    macro_rules! face {
        ($name:literal,$file:literal) => {
            fonts.register(
                $name,
                &include_bytes!(concat!("../../../../packages/postext-pdf/src/__tests__/fixtures/", $file, ".ttf"))[..],
            )?
        };
    }
    face!("Arabic", "arabic/amiri-subset");
    face!("Hebrew", "bidi/IBMPlexSansHebrew-Regular");
    face!("Japanese", "cjk/noto-serif-jp-vertical");
    let styles = Styles::for_document(&Document::markdown("body"))?;
    let timed = std::env::args().any(|a| a == "--measure");
    let mut worker = Composer::new(fonts.clone());
    for line in io::stdin().lock().lines() {
        let v: Value = serde_json::from_str(&line?)?;
        let source = v["text"].as_str().unwrap();
        let width = v["width"].as_f64().unwrap();
        let mut style = (*styles.body).clone();
        style.text.family = "Latin".into();
        style.text.size = 24.;
        style.text.leading = 36.;
        style.align = Alignment::Left;
        style.hyphenate = false;
        style.first_indent = 0.;
        style.rtl = v["base"] == "rtl";
        style.writing = match v["mode"].as_str() {
            Some("vertical-rl") => WritingMode::VerticalRl,
            Some("vertical-lr") => WritingMode::VerticalLr,
            _ => WritingMode::Horizontal,
        };
        let build = |worker: &mut Composer| worker.plain(source, &style, width);
        let para = build(&mut worker)?;
        let mut samples = Recorder::default();
        if timed && v["timed"] == true {
            for i in 0..106 {
                if i == 5 {
                    samples = Recorder::default();
                }
                assert_eq!(samples.time("retained", || build(&mut worker))?, para);
                assert_eq!(samples.time("cold", || build(&mut Composer::new(fonts.clone())))?, para);
            }
        }
        let lines:Vec<_>=para.lines.iter().map(|l|{
            let runs:Vec<_>=l.runs.iter().map(|r|{
                let face=fonts.get(r.font).unwrap().descriptor();
                let start=l.plain.start+l.text[..r.text.start].encode_utf16().count();
                let text=&l.text[r.text.clone()];
                let glyphs:Vec<_>=l.run_glyphs(r).unwrap().iter().map(|g|json!([g.id,g.source_start,g.source_end,g.advance,g.origin.x,g.origin.y])).collect();
                json!({"start":start,"text":text,"face":face.family.as_ref(),"level":r.level,
                "position":r.start,"width":r.advance,"rotation":r.rotation,"glyphs":glyphs})
            }).collect();
            json!({"text":l.text.as_ref(),"start":l.plain.start,"end":l.plain.end,"advance":l.advance,"width":l.natural,"runs":runs})
        }).collect();
        println!(
            "{}",
            json!({"key":v["key"],"lines":lines,"times":samples.samples,"requests":samples.requests,"bytes":samples.bytes})
        );
    }
    Ok(())
}
