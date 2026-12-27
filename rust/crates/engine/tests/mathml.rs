//! MathML written in the text of a book.
use postext_engine::{Chapter, Document, Edit, Engine, Equation, Page, Position, Selection, Snapshot};
use serde_json::{Value, json};
use std::{sync::Arc, time::Instant};

const ROMAN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
/// `x²` in MathML, and `\frac{a}{b}` as a block.
const SQUARE: &str = "<math><msup><mi>x</mi><mn>2</mn></msup></math>";
const HALF: &str = "<math display=\"block\"><mfrac><mi>a</mi><mi>b</mi></mfrac></math>";

fn engine() -> Engine {
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", ROMAN).unwrap();
    engine
}

fn book(text: &str, config: Value) -> Document {
    Document::book("Test", "en", vec![Chapter::new("0.md", "Chapter", text)], config).unwrap()
}

fn view(text: &str) -> Snapshot {
    engine().compose(&book(text, json!({}))).unwrap()
}

fn formulas(view: &Snapshot) -> Vec<&Arc<Equation>> {
    let lines = view.pages().flat_map(Page::lines);
    lines.flat_map(|(_, l)| l.line.runs.iter()).filter_map(|r| r.equation.as_ref()).collect()
}

fn words(view: &Snapshot) -> Vec<String> {
    view.pages().flat_map(Page::lines).map(|(_, l)| l.text().to_string()).collect()
}

/// Problem, name, start and end of the findings of formulas, in order.
fn problems(view: &Snapshot) -> Vec<(String, String, usize, usize)> {
    let own = view.findings().into_iter().filter(|f| f.kind() == "math");
    let unit = |f: &Value, key: &str| f[key].as_u64().unwrap() as usize;
    let word = |f: &Value, key: &str| f[key].as_str().unwrap_or("").to_owned();
    own.map(|f| f.details)
        .map(|f| (word(&f, "problem"), word(&f, "name"), unit(&f, "sourceStart"), unit(&f, "sourceEnd")))
        .collect()
}

#[test]
fn a_formula_is_read_wherever_the_text_has_words() {
    for (text, tex) in [
        ("Take @ as an area.\n\nMore.", "$x^2$"),
        ("# On @ alone\n\nMore.", "$x^2$"),
        ("- one\n- two @ here\n", "$x^2$"),
        ("> Quoted @ here.\n", "$x^2$"),
        ("| a | b |\n|---|---|\n| @ | c |\n", "$x^2$"),
        (":::callout\nIn a box @ too.\n:::\n", "$x^2$"),
        (":::figure{src=\"none.png\"}\nWords and @ below.\n:::\n", "$x^2$"),
        ("Words[^n].\n\n[^n]: A note with @ in it.\n", "$x^2$"),
    ] {
        let (mathml, typed) = (view(&text.replace('@', SQUARE)), view(&text.replace('@', tex)));
        let (own, expected) = (formulas(&mathml), formulas(&typed));
        assert_eq!(own.len(), expected.len(), "{text}");
        assert!(own.len() == 1 || text.starts_with(":::figure"), "{text}: {}", own.len());
        for (a, b) in own.iter().zip(&expected) {
            assert_eq!(a.layout, b.layout, "{text}");
        }
        assert_eq!(words(&mathml), words(&typed));
        assert!(problems(&mathml).is_empty());
    }
}

#[test]
fn the_setting_leaves_the_markup_as_text() {
    let text = format!("Take {SQUARE} here.");
    let off = engine().compose(&book(&text, json!({"markdown":{"mathml":false}}))).unwrap();
    assert!(formulas(&off).is_empty());
    assert_eq!(formulas(&engine().compose(&book(&text, json!({"markdown":{"mathml":true}}))).unwrap()).len(), 1);
    // Off, it is not a mistake to report either.
    let off = engine().compose(&book("Take <math><mi>x here.", json!({"markdown":{"mathml":false}}))).unwrap();
    assert!(problems(&off).is_empty());
}

#[test]
fn code_and_comments_keep_the_markup() {
    let v = view(&format!("A `{SQUARE}` in code.\n\n```\n{SQUARE}\n```\n\nEnd."));
    assert!(formulas(&v).is_empty());
    assert!(words(&v).iter().any(|l| l.contains("<msup>")));
}

#[test]
fn the_words_beside_a_formula_keep_their_places() {
    let text = format!("Ésta 🌅 {SQUARE} después.\n\n{HALF}\n\nLast word.");
    let v = view(&text);
    let run = |of: &str| (text.find(of).unwrap(), text.find(of).unwrap() + of.len());
    for source in [SQUARE, HALF, "después", "Last"] {
        let (start, end) = run(source);
        let marks = v.highlights(&[Selection::new(Position::new(0, start), Position::new(0, end))]).unwrap();
        assert_eq!(marks.len(), 1, "{source}");
        assert_eq!(marks[0].source.bytes(), start..end, "{source}");
        assert_eq!(marks[0].source.start.utf16, text[..start].encode_utf16().count());
        assert!(marks[0].bounds.width > 1.);
    }
    let formulas = formulas(&v);
    assert_eq!(formulas.iter().map(|e| e.formula.display()).collect::<Vec<_>>(), [false, true]);
}

#[test]
fn a_block_with_an_id_is_numbered_and_named() {
    let area = HALF.replace("<math ", "<math id=\"area\" ");
    let v = view(&format!("See \\eqref{{area}} and $\\eqref{{area}}$.\n\n{area}\n\n{HALF}\n"));
    let typed = view("See \\eqref{area} and $\\eqref{area}$.\n\n$$\\frac{a}{b}\\label{area}$$\n\n$$\\frac{a}{b}$$\n");
    assert_eq!(words(&v), words(&typed));
    let layouts = |v: &Snapshot| formulas(v).iter().map(|e| e.layout.clone()).collect::<Vec<_>>();
    assert_eq!(layouts(&v), layouts(&typed));
    assert_eq!(v.diagnostics().len(), typed.diagnostics().len(), "{:?}", v.diagnostics());
}

#[test]
fn an_annotation_of_tex_is_taken_as_written() {
    let text = "Now <math><semantics><mi>y</mi><annotation encoding=\"application/x-tex\">{\\displaystyle z^{3}}\
        </annotation></semantics></math>.";
    let v = view(text);
    assert_eq!(formulas(&v)[0].layout, formulas(&view("Now $z^{3}$."))[0].layout);
}

#[test]
fn a_hexadecimal_colour_is_painted() {
    let v = view("A <math><mi mathcolor=\"#12abEF\">x</mi></math>.");
    let formulas = formulas(&v);
    assert_eq!(formulas.len(), 1);
    assert!(formulas[0].error.is_none(), "{:?}", formulas[0].error);
    assert_eq!(formulas[0].layout, self::formulas(&view("A $\\textcolor[RGB]{18,171,239}{x}$."))[0].layout);
}

#[test]
fn markup_that_is_not_read_is_reported_at_its_place() {
    let content = "<math><apply><plus/><ci>x</ci></apply></math>";
    let text = format!("😀 <math><mi>x</math> stays.\n\nThen {content} and {SQUARE}.\n\n<math> open.");
    let v = view(&text);
    let unit = |of: &str| text[..text.find(of).unwrap()].encode_utf16().count();
    let found = problems(&v);
    let kinds: Vec<_> = found.iter().map(|p| (p.0.as_str(), p.2)).collect();
    let content_at = unit(content);
    let expected = [("mathmlInvalid", 3), ("mathmlContentOnly", content_at), ("mathmlInvalid", unit("<math> open"))];
    assert_eq!(kinds, expected, "{found:?}");
    assert_eq!(found[1].1, "apply");
    assert_eq!(found[1].3, content_at + content.len());
    assert!(words(&v).iter().any(|l| l.contains("<math><mi>x</math> stays.")));
}

fn same_as_fresh(engine: &Engine, now: &Snapshot) {
    let fresh = engine.compose(now.document()).unwrap();
    assert_eq!(now.page_count(), fresh.page_count());
    assert!(
        now.pages().zip(fresh.pages()).all(|(a, b)| a == b),
        "{}",
        now.document().chapter(0).unwrap().source.text()
    );
    assert_eq!(now.diagnostics(), fresh.diagnostics());
}

#[test]
fn edits_beside_and_inside_a_formula_are_as_a_fresh_composition() {
    let engine = engine();
    let text = format!("One word {SQUARE} here.\n\n{HALF}\n\nAnother <math><mi>y</mi> paragraph.\n\nThe end.");
    let mut session = engine.session(book(&text, json!({}))).unwrap();
    let mut now = session.compose().unwrap();
    for (old, new) in [
        ("One", "Été 🌅"),
        ("here", "there"),
        ("<mn>2</mn>", "<mn>34</mn>"),
        ("</msup>", ""),
        ("<mn>34</mn>", "<mn>34</mn></msup>"),
        ("<mi>y</mi>", "<mi>y</mi></math>"),
        ("</math> paragraph", " paragraph"),
        (" display=\"block\"", ""),
        ("<mfrac>", "<mfrac mathcolor=\"red\">"),
        ("The end", SQUARE),
        ("<math>", ""),
    ] {
        let source = now.document().chapter(0).unwrap().source.text().into_owned();
        let at = source.find(old).unwrap();
        now = session.edit(Edit::new(&now, 0, at..at + old.len(), new)).unwrap().snapshot;
        same_as_fresh(&engine, &now);
    }
}

#[test]
fn every_direction_sets_the_formula_of_the_same_tex() {
    let half = HALF.replace("<math ", "<math id=\"e\" ");
    for (language, text) in [
        ("ar", "كلمات @ و @ نص طويل.\n\n# عنوان @\n\n%\n\n- عنصر @\n\nانظر \\eqref{e}"),
        ("he", "שלום @ עולם\n\n%"),
        ("ja", "日本語の文章@と数式@です。\n\n# 題@\n\n%\n\n式\\eqref{e}。"),
    ] {
        for mode in ["horizontal-tb", "vertical-rl"] {
            let set = |square: &str, half: &str| {
                let text = text.replace('@', square).replace('%', half);
                let chapter = Chapter::new("0.md", "Chapter", &*text);
                let config = json!({"layout":{"writingMode":mode}});
                let v = engine().compose(&Document::book("Test", language, vec![chapter], config).unwrap()).unwrap();
                let lines = v.pages().flat_map(Page::lines);
                let bounds: Vec<_> = lines.map(|(_, l)| (l.text().to_string(), format!("{:?}", l.bounds))).collect();
                (bounds, formulas(&v).iter().map(|e| e.layout.clone()).collect::<Vec<_>>())
            };
            let made = set(SQUARE, &half);
            assert!(made.1.len() > 1);
            assert_eq!(made, set("$x^2$", "$$\\frac{a}{b} \\label{e}$$"), "{language} {mode}");
        }
    }
}

/// A formula can come from the value of a variable alone.
#[test]
fn a_variable_can_hold_a_formula() {
    let config = |mathml: bool| json!({"variables":{"f":SQUARE},"markdown":{"mathml":mathml}});
    let v = engine().compose(&book("Take :var{f} here.", config(true))).unwrap();
    assert_eq!(formulas(&v)[0].layout, formulas(&view("$x^2$"))[0].layout);
    assert!(problems(&v).is_empty());
    assert!(formulas(&engine().compose(&book("Take :var{f} here.", config(false))).unwrap()).is_empty());
}

/// Code that opens in one block and closes in another keeps the variables
/// between them as they are written.
#[test]
fn code_across_blocks_takes_the_formulas_of_variables() {
    let engine = engine();
    let text = "A ` mark and :var{f} here.\n\nWords.:var{f} end.\n\nThe end.";
    for value in ["words", "$x$", SQUARE] {
        for (at, _) in text.char_indices() {
            let mut session = engine.session(book(text, json!({"variables":{"f":value}}))).unwrap();
            let mut now = session.compose().unwrap();
            for (range, new) in [(at..at, "`"), (at..at + 1, ""), (at..at, ":var{f}")] {
                now = session.edit(Edit::new(&now, 0, range, new)).unwrap().snapshot;
                same_as_fresh(&engine, &now);
            }
        }
    }
}

#[test]
fn any_edit_of_the_markup_is_as_a_fresh_composition() {
    let pieces = [
        "<math>",
        "</math>",
        "<mi>x</mi>",
        "\n\n",
        "\n",
        "`",
        "```\n",
        "<math/>",
        " word ",
        "$",
        "- ",
        "> ",
        "é😀",
        "\\",
        "<mrow>",
        "</mrow>",
        "<ma",
        "th>",
        "&alpha;",
        "<math display=\"block\">",
        ":::callout\n",
        ":::\n",
        "",
        "",
    ];
    let mut state = 7_u64;
    let mut random = |n: usize| {
        state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (state >> 33) as usize % n
    };
    let engine = engine();
    for _ in 0..25 {
        let mut text: String = (0..random(30) + 5).map(|_| pieces[random(pieces.len())]).collect();
        text += "\n\nWords.\n\n<math display=\"block\">\n<mi>a</mi>\n\n<mi>b</mi>\n</math>\n\nThe end.\n";
        let mut session = engine.session(book(&text, json!({}))).unwrap();
        let mut now = session.compose().unwrap();
        for _ in 0..12 {
            let source = now.document().chapter(0).unwrap().source.text().into_owned();
            let edge = |at: usize| (at.min(source.len())..).find(|n| source.is_char_boundary(*n)).unwrap();
            let start = edge(random(source.len() + 1));
            let end = edge(start + random(2) * random(12));
            now = session.edit(Edit::new(&now, 0, start..end, pieces[random(pieces.len())])).unwrap().snapshot;
            same_as_fresh(&engine, &now);
        }
    }
}

#[test]
fn damaged_markup_never_stops_the_book() {
    let deep = |n: usize| format!("<math>{}x{}</math>", "<mrow>\n".repeat(n), "</mrow>\n".repeat(n));
    let start = Instant::now();
    for text in [
        deep(150),
        deep(1_000),
        "<math>\n".repeat(1_000),
        "<math ".to_owned() + &"a=\"1\" ".repeat(1_000),
        "<math><mi>".to_owned() + &"&#x110000; &bad; & ".repeat(300) + "</mi></math>",
        "<math><mtable>".to_owned() + &"<mtr><mtd/></mtr>".repeat(1_000) + "</mtable></math>",
    ] {
        let v = view(&format!("Before {text} after.\n\nThe end."));
        assert_eq!(words(&v).last().unwrap(), "The end.");
    }
    // Any cut of a formula, and any one character taken from it.
    let whole = "<math display='block' id=\"é\"><mrow><mo>(</mo><mi>&alpha;</mi></mrow><!--c--></math>";
    for (at, c) in whole.char_indices() {
        for text in [whole[..at].to_owned(), format!("{}{}", &whole[..at], &whole[at + c.len_utf8()..])] {
            assert_eq!(words(&view(&format!("{text}\n\nThe end."))).last().unwrap(), "The end.");
        }
    }
    assert!(start.elapsed().as_secs() < 60, "{:?}", start.elapsed());
}
