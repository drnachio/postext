//! Edits of chapters whose figures ask for a place: a pin, the head of the
//! page that names them, a row at the foot, a common line across the
//! columns, room on the page of their citation, no place under a title that
//! opens a page, or the cut over a page-wide box. Also of sections that
//! start in the middle of a page, of hidden headings, of part pages, of bands
//! that notes or formulas close, of vertical pages with tables and boxes and
//! of what stands in the frames of composed pages.
//! Whatever a session reuses, the pages are those of a new composition.
use postext_engine::{CONFIG_VERSION, Chapter, Edit, Engine, FontDescriptor, OpenOptions, Reflow};
use serde_json::{Value, json};

const FONTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../packages/postext-cli/fonts/");
const GROUPS: [&str; 18] = [
    "pin/",
    "citing/",
    "row/",
    "align/",
    "pull/",
    "opener/",
    "openerfloats/",
    "cut/",
    "end/",
    "break/",
    "of/",
    "section mid: half/",
    "section mid: mirrored/",
    "section notes: half/",
    "hidden heading: double/",
    "#2680 list spacing",
    "#2785 ",
    "frame content: ",
];

fn engine() -> Engine {
    let mut e = Engine::new();
    for (weight, file) in [(400, "EBGaramond-400.ttf"), (700, "EBGaramond-700.ttf")] {
        let bytes = std::fs::read(format!("{FONTS}{file}")).unwrap();
        e.register_font(FontDescriptor::new("EB Garamond").style(weight, false), bytes).unwrap();
    }
    e
}

#[test]
fn an_edit_leaves_the_figures_where_a_new_composition_sets_them() {
    let stored = concat!(env!("CARGO_MANIFEST_DIR"), "/../../migration/openers/chapter-rules.json");
    let file = std::env::var("POSTEXT_RULES").unwrap_or_else(|_| stored.into());
    let data: Value = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
    let asks = |c: &&Value| {
        let key = c["key"].as_str().unwrap();
        GROUPS.iter().any(|g| key.starts_with(g)) && !(key.ends_with("OFF") && !key.starts_with("of/"))
    };
    let cases: Vec<&Value> = data["cases"].as_array().unwrap().iter().filter(asks).collect();
    assert!(!cases.is_empty());
    let failed: Vec<String> = std::thread::scope(|threads| {
        let parts = cases.chunks(cases.len().div_ceil(4)).map(|part| threads.spawn(|| run(part))).collect::<Vec<_>>();
        parts.into_iter().flat_map(|p| p.join().unwrap()).collect()
    });
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

fn run(cases: &[&Value]) -> Vec<String> {
    let engine = engine();
    let mut failed = vec![];
    let (mut local, mut edits) = (0, 0);
    for case in cases {
        let resources = case.get("resources").cloned().unwrap_or(json!([]));
        let locale = case["config"]["locale"].as_str().unwrap_or("en");
        let manifest = json!({"id":"rules","name":"Rules","version":2,"locale":locale,"configVersion":CONFIG_VERSION,
            "chapters":[{"file":"rules.md","title":"Rules"}],"config":case["config"],"resources":resources});
        let mut text = case["markdown"].as_str().unwrap().to_string();
        let doc = OpenOptions::default()
            .from_parts(manifest, vec![Chapter::new("rules.md", "Rules", text.as_str())], Default::default())
            .unwrap();
        let mut session = engine.session(doc).unwrap();
        let mut view = session.compose().unwrap();
        // A fixed sequence of places all over the chapter.
        let mut seed = 0x9e37_79b9_u64;
        for n in 0..10 {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            let from = (seed >> 33) as usize % text.len();
            let word = |i: usize| {
                let b = text.as_bytes();
                i > 0
                    && i + 1 < b.len()
                    && b[i - 1] == b' '
                    && b[i].is_ascii_lowercase()
                    && b[i + 1].is_ascii_lowercase()
            };
            let Some(at) = (from..text.len()).chain(1..from).find(|&i| word(i)) else { break };
            let (range, put) = match n % 3 {
                0 => (at..at, "a "),
                1 => (at..at + 1, "m"),
                _ => (at..at, "considerably more words than before "),
            };
            text.replace_range(range.clone(), put);
            let update = session.edit(Edit::new(&view, 0, range, put)).unwrap();
            edits += 1;
            local += usize::from(!matches!(update.reflow, Reflow::Publication));
            view = update.snapshot;
            let clean = engine.compose(view.document()).unwrap();
            let same = view.page_count() == clean.page_count() && view.pages().zip(clean.pages()).all(|(a, b)| a == b);
            if !same || view.diagnostics() != clean.diagnostics() {
                failed.push(format!("{} edit {n} at {at}, pages alike: {same}", case["key"]));
                break;
            }
        }
    }
    println!("{local} of {edits} edits stayed local");
    failed
}
