//! Exercise paragraph fallback before and after the fourth family. Run
//! the release example with no arguments to write one JSON row per case.
#[path = "support/timings.rs"]
mod timings;
use postext_engine::{Composer, Document, FontLibrary, Result, Styles, WritingMode};
use serde_json::json;
use std::sync::Arc;
use timings::Recorder;

const LATIN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
macro_rules! file {
    ($path:literal) => {
        &include_bytes!(concat!("../../../../packages/postext-pdf/src/__tests__/fixtures/", $path, ".ttf"))[..]
    };
}
fn main() -> Result<()> {
    let faces = [
        ("Arabic", file!("arabic/amiri-subset")),
        ("Hebrew", file!("bidi/IBMPlexSansHebrew-Regular")),
        ("Indic", file!("indic/noto-serif-devanagari-subset")),
        ("Thai", file!("thai/noto-serif-thai-subset")),
        ("Japanese", file!("cjk/noto-serif-jp-vertical")),
        ("Books", file!("color/noto-emoji-colrv1-subset")),
    ];
    let style = Styles::for_document(&Document::markdown("body"))?;
    let latin: Arc<[u8]> = LATIN.into();
    for (name, aliases, source) in [
        ("small", 0, "A short sentence in one family."),
        ("latin", 12, "A short sentence in one family."),
        ("early", 0, "Words السلام and more words."),
        ("late", 12, "Words السلام and more words."),
        ("ordered", 12, "Words السلام and more words."),
        ("vertical", 12, "あいう。あいう。"),
        ("supplementary", 12, "Read 📚 now."),
        ("mixed", 12, "One السلام שלום नमस्ते ทย あいう 📚"),
        ("long", 64, "One السلام שלום नमस्ते ทย あいう 📚"),
        ("absent", 12, "A missing \u{0378} and a book 📚."),
    ] {
        let mut fonts = FontLibrary::new();
        fonts.register("Latin", latin.clone())?;
        for i in 0..aliases {
            fonts.register(format!("Latin {i}"), latin.clone())?;
        }
        if name != "small" {
            for (family, data) in faces {
                fonts.register(family, data)?;
            }
        }
        let mut s = (*style.body).clone();
        s.text.family = "Latin".into();
        s.text.size = 24.;
        s.hyphenate = false;
        if name == "vertical" {
            s.writing = WritingMode::VerticalRl;
        }
        if name == "ordered" {
            s.text.fallback = ["Arabic", "Latin", "Books"].map(Arc::from).into();
        }
        let mut worker = Composer::new(fonts.clone());
        let build = |c: &mut Composer| c.plain(source, &s, 265.);
        let first = build(&mut worker)?;
        let mut samples = Recorder::default();
        for n in 0..106 {
            if n == 5 {
                samples = Recorder::default();
            }
            let cold = samples.time("fresh", || build(&mut Composer::new(fonts.clone())))?;
            let warm = samples.time("retained", || build(&mut worker))?;
            assert_eq!(cold, first);
            assert_eq!(warm, first);
        }
        let lines = first
            .lines
            .iter()
            .map(|l| {
                let runs = l
                    .runs
                    .iter()
                    .map(|r| {
                        let face = fonts.get(r.font).unwrap().descriptor();
                        json!([face.family.as_ref(), r.advance, r.glyphs.len()])
                    })
                    .collect::<Vec<_>>();
                json!({"text":l.text.as_ref(),"width":l.natural,"runs":runs,"missing":l.missing_glyphs()})
            })
            .collect::<Vec<_>>();
        println!(
            "{}",
            json!({"key":name,"registered":fonts.len(),"source":source,"lines":lines,
            "times":samples.samples,"requests":samples.requests,"bytes":samples.bytes})
        );
    }
    Ok(())
}
