//! Boxes, formulas and the numbers of code on the lines of a vertical page.
use postext_engine::{Chapter, Command, Document, Engine, Owner, Snapshot, vdt::LineRole};
use serde_json::json;
const FONT: &[u8] = include_bytes!("../../../../apps/web/public/fonts/Lora-Regular.ttf");
fn view(markdown: &str) -> Snapshot {
    let mut engine = Engine::new();
    for family in ["EB Garamond", "Fira Code"] {
        engine.register_font(family, FONT).unwrap();
    }
    let chapter = Chapter::new("source.md", "", markdown);
    let doc = Document::book("Book", "ja", vec![chapter], json!({"layout":{"writingMode":"vertical-rl"}})).unwrap();
    engine.compose(&doc).unwrap()
}
#[test]
fn boxes_and_formulas_stand_on_the_baseline_of_the_turned_letters() {
    let v = view("Latin :chip[Key] words $x+y$ here.");
    let (mut boxes, mut formulas, mut letters) = (vec![], vec![], vec![]);
    let mut depth = 0;
    v.paint(0, None, |cmd| {
        match cmd {
            Command::Push(g) => {
                if let Owner::Chip(chip, _) = g.owner {
                    boxes.push(g.transform.0[4] - chip.ascent);
                }
                depth += usize::from(depth > 0 || matches!(g.owner, Owner::Chip(..)));
            }
            Command::Pop => depth = usize::saturating_sub(depth, 1),
            Command::Equation(ink) => formulas.push(ink.transform.0[4]),
            Command::Glyphs(r) if depth == 0 => letters.extend(r.glyphs.iter().map(|g| r.placement(g).0[4])),
            _ => (),
        }
        Ok(())
    })
    .unwrap();
    // The number of the page stands at its foot.
    letters.pop();
    let base = letters[0];
    assert_eq!((boxes.len(), formulas.len()), (1, 1));
    assert!(
        letters.iter().chain(&boxes).chain(&formulas).all(|x| (x - base).abs() < 0.01),
        "{letters:?} {boxes:?} {formulas:?}"
    );
}
#[test]
fn the_space_before_a_box_does_not_draw_it_again() {
    let v = view("語と:chip[Key]です。式$x$は。");
    let runs = v.page(0).unwrap().lines().flat_map(|(_, l)| l.line.runs.iter());
    let (boxes, formulas) =
        runs.fold((0, 0), |(a, b), r| (a + usize::from(r.chip.is_some()), b + usize::from(r.equation.is_some())));
    assert_eq!((boxes, formulas), (1, 1));
}
#[test]
fn the_number_of_a_line_of_code_stands_at_its_end() {
    let v = view("```js {#lst:sum callouts=\"yes\"}\nconst a = 1; // <1>\nlet b = 2; // <2>\n```");
    let page = v.page(0).unwrap();
    let all: Vec<_> = page.lines().map(|(_, l)| l).collect();
    let (numbers, code): (Vec<_>, Vec<_>) = all.into_iter().partition(|l| l.role == LineRole::Marker);
    assert_eq!((numbers.len(), code.len()), (2, 2));
    for (n, row) in numbers.iter().zip(&code) {
        assert!(n.line.writing.vertical());
        let (a, b) = (n.bounds, row.bounds);
        assert!((a.center().x - b.center().x).abs() < 1e-6, "{a:?} {b:?}");
        let ink = row.origin().y + row.line.runs.iter().map(|r| r.start + r.advance).fold(0., f64::max);
        assert!(a.y > ink + 100., "{a:?} {ink}");
    }
}
