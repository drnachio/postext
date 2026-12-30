//! Lines of the text beside the holes of a die: on the side with room, once
//! per hole, and under them if no word fits.
use postext_engine::{CONFIG_VERSION, Chapter, Engine, FontDescriptor, OpenOptions, PlacedLine, Rect, Snapshot};
use serde_json::{Value, json};

const FONT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
const TEXT: &str = "The river rises in the hills and runs for many miles through a dry valley before it meets the sea at a \
    wide mouth where boats wait for the evening tide. ";

fn px(value: f64) -> Value {
    json!({"value": value, "unit": "px"})
}

/// A page of 500 by 600 px with margins of 50 px, and holes in some places.
fn compose(text: &str, layout: &str, holes: &[[f64; 4]]) -> Snapshot {
    let names = (0..holes.len()).map(|n| format!("d{n}")).collect::<Vec<_>>();
    let shapes = holes.iter().zip(&names).map(|([x, y, width, height], id)| {
        json!({"id": id, "shape": "rect", "x": px(*x), "y": px(*y), "width": px(*width), "height": px(*height),
            "wrap": {"gap": px(4.)}})
    });
    let pages = names.iter().map(|die| json!({"pages": "1", "die": die}));
    let margins = json!({"top": px(50.), "bottom": px(50.), "left": px(50.), "right": px(50.)});
    let config = json!({
        "page": {"width": px(500.), "height": px(600.), "margins": margins},
        "layout": {"layoutType": layout, "gutterWidth": px(24.)},
        "bodyText": {"fontSize": px(16.), "lineHeight": px(20.)},
        "dieCuts": {"shapes": shapes.collect::<Vec<_>>(), "pages": pages.collect::<Vec<_>>()},
    });
    let manifest = json!({"id": "holes", "name": "Holes", "version": 2, "locale": "en", "configVersion": CONFIG_VERSION,
        "chapters": [{"file": "a.md", "title": "A"}], "config": config, "resources": []});
    let doc = OpenOptions::default().from_parts(manifest, vec![Chapter::new("a.md", "A", text)], Default::default());
    let mut engine = Engine::new();
    engine.register_font(FontDescriptor::new("EB Garamond"), std::fs::read(FONT).unwrap()).unwrap();
    engine.compose(&doc.unwrap()).unwrap()
}

/// The lines of the text of the first page, and those that its holes cut.
fn lines(book: &Snapshot) -> (Vec<Rect>, Vec<String>) {
    let page = book.pages().next().unwrap();
    let holes = &page.die_cut.as_ref().unwrap().holes;
    let crosses = |l: &PlacedLine| {
        let apart = |h: Rect| {
            let b = l.bounds;
            b.right() <= h.x + 0.5 || b.x >= h.right() - 0.5 || b.bottom() <= h.y + 0.5 || b.y >= h.bottom() - 0.5
        };
        !holes.iter().all(|h| apart(h.bounds))
    };
    let all = page.fragments.iter().flat_map(|f| f.lines.iter()).filter(|l| !l.text().trim().is_empty());
    let cut = all.clone().filter(|l| crosses(l)).map(|l| l.text().to_string()).collect();
    (all.map(|l| l.bounds).collect(), cut)
}

#[test]
fn the_text_of_a_part_runs_on_the_wider_side_of_its_page() {
    // The hole is at the right of the first column and at the left of the page.
    let text = format!(":::part{{title=\"A\"}}\n{TEXT}{TEXT}\n:::");
    let (all, cut) = lines(&compose(&text, "double", &[[150., 30., 80., 60.]]));
    assert!(cut.is_empty(), "{cut:?}");
    // The title of the part is higher than a line.
    let beside: Vec<_> = all.iter().filter(|b| b.y < 94. && b.height < 21.).collect();
    assert!(beside.len() == 3 && beside.iter().all(|b| b.x >= 234. - 0.5), "{all:?}");
}

#[test]
fn two_holes_at_one_side_take_the_room_of_the_wider_one() {
    // 1.x adds what both take, and prints words past the edge of the page.
    let (all, cut) = lines(&compose(&TEXT.repeat(4), "single", &[[40., 90., 130., 80.], [60., 110., 150., 80.]]));
    assert!(cut.is_empty(), "{cut:?}");
    let beside: Vec<_> = all.iter().filter(|b| (110. ..186.).contains(&b.y)).collect();
    assert_eq!(beside.len(), 4);
    assert!(beside.iter().all(|b| (b.x - 214.).abs() < 0.5), "{beside:?}");
}

#[test]
fn a_text_without_room_between_two_holes_goes_under_them() {
    // 1.x prints one word, or one letter, over the hole in each line.
    let holes = [[40., 40., 200., 80.], [230., 40., 240., 80.]];
    let (all, cut) = lines(&compose(&TEXT.repeat(2), "single", &holes));
    assert!(cut.is_empty(), "{cut:?}");
    assert!(all.iter().all(|b| b.y >= 124. - 0.5), "{all:?}");
}

#[test]
fn a_text_goes_on_beside_the_taller_of_two_holes() {
    // Between them there is no room. Under the short one there is, beside the
    // tall one, and the text goes no further down than that.
    let holes = [[40., 40., 200., 300.], [235., 40., 240., 30.]];
    let (all, cut) = lines(&compose(&TEXT.repeat(4), "single", &holes));
    assert!(cut.is_empty(), "{cut:?}");
    assert!(all.iter().all(|b| b.y >= 74. - 0.5), "{all:?}");
    let beside: Vec<_> = all.iter().filter(|b| b.y < 324.).collect();
    assert!(beside.len() >= 11 && beside.iter().all(|b| b.x >= 244. - 0.5), "{beside:?}");
}
