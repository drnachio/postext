//! Match a matrix of static cuts through direct and shaped native lookups.
#[path = "support/timings.rs"]
mod timings;
use postext_engine::{Composer, Document, FontDescriptor, FontId, FontLibrary, FontMatching, Result, Styles};
use serde_json::json;
use std::io;
use timings::Recorder;

const LATIN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/OpenSans-400.ttf");
const ARABIC: &[u8] =
    include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/bidi/IBMPlexSansArabic-Regular.ttf");

struct Matrix {
    sets: Vec<Vec<i16>>,
    queries: Vec<u16>,
    indices: Vec<usize>,
}
struct Family {
    fonts: FontLibrary,
    ids: Vec<FontId>,
}
impl Family {
    fn new(cuts: &[i16], late: bool, matching: FontMatching) -> Result<Self> {
        let mut fonts = FontLibrary::new();
        fonts.set_matching(matching);
        if late {
            for i in 0..18 {
                fonts.register(format!("Western {i}"), LATIN)?;
            }
        }
        let mut ids = Vec::new();
        for &cut in cuts {
            let face = FontDescriptor::new("Test").style(cut.unsigned_abs(), cut < 0);
            ids.push(fonts.register(face, if late { ARABIC } else { LATIN })?);
        }
        Ok(Self { fonts, ids })
    }
    fn position(&self, id: FontId) -> usize {
        self.ids.iter().position(|&i| i == id).unwrap()
    }
    fn shaped(&self, late: bool, queries: &[u16], output: &mut Vec<usize>) -> Result<()> {
        let mut style = (*Styles::for_document(&Document::markdown("Text"))?.body).clone();
        style.text.family = if late { "Western 0" } else { "Test" }.into();
        let mut worker = Composer::new(self.fonts.clone());
        for italic in [false, true] {
            for &weight in queries {
                style.text.italic = italic;
                style.text.weight = weight;
                let paragraph = worker.plain(if late { "د" } else { "A" }, &style, 240.)?;
                let run = &paragraph.lines[0].runs[0];
                assert_eq!((run.weight, run.italic), (weight, italic));
                assert_eq!(paragraph.missing_glyphs(), 0);
                output.push(self.position(run.font));
            }
        }
        Ok(())
    }
}

fn main() -> Result<()> {
    let mut data: serde_json::Value = serde_json::from_reader(io::stdin().lock()).unwrap();
    let matrix = Matrix {
        sets: serde_json::from_value(data["sets"].take()).unwrap(),
        queries: serde_json::from_value(data["queries"].take()).unwrap(),
        indices: serde_json::from_value(data["indices"].take()).unwrap(),
    };
    let matching = if std::env::args().any(|a| a == "--css") { FontMatching::Css } else { FontMatching::Nearest };
    let families = matrix.sets.iter().map(|cuts| Family::new(cuts, false, matching)).collect::<Result<Vec<_>>>()?;
    let mut placed = Vec::new();
    let mut extended = Vec::new();
    for (f, cuts) in families.iter().zip(&matrix.sets) {
        f.shaped(false, &matrix.queries, &mut placed)?;
        Family::new(cuts, true, matching)?.shaped(true, &matrix.queries, &mut extended)?;
    }
    let mut ids = Vec::with_capacity(families.len() * 2000);
    let mut recorder = Recorder::default();
    for i in 0..106 {
        if i == 5 {
            recorder = Recorder::default();
        }
        ids.clear();
        recorder.time("lookups", || {
            for family in &families {
                for italic in [false, true] {
                    for weight in 1..=1000 {
                        ids.push(family.fonts.select("Test", weight, italic).unwrap());
                    }
                }
            }
        });
        assert_eq!(ids.len(), matrix.indices.len());
        std::hint::black_box(&ids);
    }
    let indices = ids.iter().enumerate().map(|(i, &id)| families[i / 2000].position(id)).collect::<Vec<_>>();
    let mut actual = Vec::new();
    for style in indices.as_chunks::<1000>().0 {
        for &weight in &matrix.queries {
            actual.push(style[weight as usize - 1]);
        }
    }
    assert_eq!(placed, actual);
    assert_eq!(extended, actual);
    println!(
        "{}",
        json!({"indices":indices,"placed":placed,"extended":extended,
        "requests":recorder.requests["lookups"],"bytes":recorder.bytes["lookups"],"ms":recorder.samples["lookups"]})
    );
    Ok(())
}
