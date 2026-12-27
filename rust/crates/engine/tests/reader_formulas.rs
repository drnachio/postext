//! Formulas in the publications to read: their drawing and their MathML.
#![cfg(feature = "publication")]
use postext_compress::unzip;
use postext_engine::{CONFIG_VERSION, Chapter, Engine, Format, OpenOptions, Snapshot, math::Formula};
use serde_json::{Value, json};

fn book(markdown: &str, math: Value) -> Snapshot {
    let mut engine = Engine::new();
    engine
        .register_font("EB Garamond", &include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf")[..])
        .unwrap();
    let manifest = json!({"version":1,"id":"text","name":"Text","locale":"en","configVersion":CONFIG_VERSION,
        "markdown":"one.md","config":{"math":math}});
    let doc = OpenOptions::default()
        .from_parts(manifest, vec![Chapter::new("one.md", "", markdown)], Default::default())
        .unwrap();
    engine.compose(&doc).unwrap()
}
/// The first document and the package of an EPUB.
fn epub(view: &Snapshot, format: Format) -> (String, String) {
    let bytes = view.export(format).unwrap().bytes;
    let parts = unzip(&bytes, 0).unwrap();
    let page = if format == Format::Epub { "chapter-001.xhtml" } else { "page-0001.xhtml" };
    let [page, package] = [page, ".opf"].map(|name| {
        let part = parts.iter().find(|p| p.name.ends_with(name.as_bytes()));
        let names = || parts.iter().map(|p| String::from_utf8_lossy(&p.name).into_owned()).collect::<Vec<_>>();
        String::from_utf8(part.unwrap_or_else(|| panic!("{name} in {:?}", names())).data.clone()).unwrap()
    });
    (page, package)
}
/// The markup without what the drawings have inside.
fn bare(page: &str) -> String {
    let mut parts = page.split("<svg ");
    let mut out = parts.next().unwrap().to_owned();
    for part in parts {
        out.push_str("<svg/>");
        out.push_str(part.split_once("</svg>").unwrap().1);
    }
    out
}
const X: &str = "<math xmlns=\"http://www.w3.org/1998/Math/MathML\" alttext=\"x\"><semantics><mrow><mi>x</mi></mrow>\
                 <annotation encoding=\"application/x-tex\">x</annotation></semantics></math>";

#[test]
fn a_formula_is_its_drawing_and_its_mathml() {
    let view = book("# On $x$\n\nThen $x$, and\n\n$$x$$\n\n- item $x$[^n]\n\n[^n]: Note $x$.\n", json!({}));
    let (page, package) = epub(&view, Format::Epub);
    let page = bare(&page);
    let one = format!("<span class=\"pt-math\"><svg/><span class=\"pt-sr\">{X}</span></span>\u{2060}");
    assert!(page.contains(&format!("On {one}</h1>")), "{page}");
    assert!(page.contains(&format!("Then {one}, and</p>")));
    assert!(page.contains(&format!("item {one}")) && page.contains(&format!("Note {one}.")));
    let display = X.replace(" alttext", " display=\"block\" alttext");
    assert!(page.contains(&format!("class=\"pt-math-display\"><svg/><span class=\"pt-sr\">{display}</span></div>")));
    assert!(package.contains("properties=\"svg mathml\""));
    for feature in ["MathML", "latex"] {
        assert!(package.contains(&format!("accessibilityFeature\">{feature}<")));
    }
    assert!(!package.contains("describedMath"));
}

#[test]
fn the_drawing_takes_the_size_and_the_colour_of_the_text() {
    // Print sets it a tenth larger than the words, and so does a reader.
    let math = json!({"fontSizeScale":1.1});
    let (page, _) = epub(&book("A $y$ b $\\color{red}{y}$.\n", math), Format::Epub);
    let first = page.split_once("<svg ").unwrap().1.split_once("</svg>").unwrap().0;
    assert!(first.contains("viewBox=\"0 -442 490 647\" width=\"0.539em\" height=\"0.712em\""), "{first}");
    assert!(first.contains("style=\"vertical-align:-0.226em\" fill=\"currentColor\" aria-hidden=\"true\""));
    assert_eq!(first.matches("fill=").count(), 1);
    assert_eq!(page.matches("fill=\"#ff0000\"").count(), 1);
}

#[test]
fn a_book_can_ask_for_one_of_the_two() {
    let source = "Then $x$.\n\n$$x$$\n";
    let (page, package) = epub(&book(source, json!({"output":{"epub":"mathml"}})), Format::Epub);
    assert!(page.contains(&format!("Then <span class=\"pt-math\">{X}</span>\u{2060}.")) && !page.contains("<svg"));
    assert!(package.contains("properties=\"mathml\""));
    let (page, package) = epub(&book(source, json!({"output":{"epub":"svg"}})), Format::Epub);
    assert!(bare(&page).contains("<span class=\"pt-math\"><span role=\"math\" aria-label=\"x\"><svg/></span></span>"));
    assert!(package.contains("properties=\"svg\"") && package.contains("describedMath"));
    let silent = json!({"altText":"none","output":{"epub":"svg"}});
    let (page, package) = epub(&book(source, silent), Format::Epub);
    assert!(bare(&page).contains("<span class=\"pt-math\"><svg/></span>") && !page.contains("role=\"math\""));
    assert!(!package.contains("describedMath"));
    // The setting of the EPUB is not that of a page in HTML.
    let html = book(source, json!({"output":{"epub":"svg"}})).export(Format::HtmlReflowable).unwrap().bytes;
    assert!(String::from_utf8(html).unwrap().contains(X));
}

#[test]
fn a_fixed_page_reads_the_mathml_at_the_place_of_the_ink() {
    for mode in ["mathml+svg", "mathml"] {
        let view = book("Then $x$.\n\n$$x$$\n", json!({"output":{"epub":mode,"html":mode}}));
        let (page, package) = epub(&view, Format::EpubFixed);
        let text =
            format!("<span class=\"pt-math\" style=\"inline-size:0.572em\"><span class=\"pt-sr\">{X}</span></span>");
        assert!(page.contains(&format!("Then {text}.")), "{page}");
        assert!(page.contains("display=\"block\"") && !page.contains("role=\"math\""));
        assert!(package.contains("properties=\"mathml\""));
        let html = String::from_utf8(view.export(Format::Html).unwrap().bytes).unwrap();
        assert!(html.contains(&text) && html.contains(".copy .pt-math{"));
    }
}

#[test]
fn a_formula_that_cannot_be_read_shows_its_source() {
    let (page, _) = epub(&book("Then $\\frac{x$.\n\n$$\\frac{x$$\n", json!({})), Format::Epub);
    let page = bare(&page);
    assert!(page.contains("<span class=\"pt-math\"><span role=\"math\" aria-label=\"\\frac{x\"><svg/></span></span>"));
    assert!(page.contains("class=\"pt-math-display\"><code>\\frac{x</code></div>"), "{page}");
    let (page, package) = epub(&book("Then $x$.\n\n$$x$$\n", json!({"enabled":false})), Format::Epub);
    assert!(page.contains("Then $x$.</p>") && page.contains("<code>x</code>") && !page.contains("<math"));
    assert!(!package.contains("MathML"));
}

#[test]
fn a_box_in_the_line_has_its_formulas() {
    let view = book("A :chip[on $x$ and more] end.\n", json!({}));
    for format in [Format::Epub, Format::EpubFixed] {
        let (page, package) = epub(&view, format);
        let page = bare(&page);
        assert!(package.contains(">MathML<"));
        assert_eq!(page.matches(X).count(), 1, "{page}");
        let (before, after) = page.split_once(X).unwrap();
        assert!(before.contains(">on <") && after.contains(" and more</span>") && !page.contains('\u{fffc}'));
    }
    let line = &view.page(0).unwrap().fragments[0].lines[0].line;
    assert!(line.accessible_text().contains("on x and more"));
}

#[test]
fn an_empty_formula_is_not_read() {
    let view = book("A $ $ b.\n\n$$\n$$\n\nThen $\\hspace{-2em}$ and $\\frac{}{}$.\n", json!({}));
    for format in [Format::Epub, Format::EpubFixed] {
        let (page, _) = epub(&view, format);
        let page = bare(&page);
        assert!(!page.contains("role=\"math\"") && !page.contains("<code>"), "{page}");
        assert_eq!(page.matches("<math ").count(), 2);
    }
}

#[test]
fn a_long_book_is_written_in_the_time_of_its_length() {
    // Each formula looks for its own block among many with the same TeX, and
    // each letter of a long text for its own outline.
    let many = "Then $x$.\n\n".repeat(3000);
    let (page, _) = epub(&book(&many, json!({})), Format::Epub);
    assert_eq!(page.matches(X).count(), 3000);
    let words = format!("Then $\\text{{{}}}$.\n", "aé".repeat(1500));
    let (page, _) = epub(&book(&words, json!({})), Format::Epub);
    let ink = page.split_once("<svg ").unwrap().1.split_once("</svg>").unwrap().0;
    assert_eq!(ink.matches("<path ").count() + ink.matches("<text ").count(), 3000);
}

#[test]
fn a_book_that_asks_for_speech_is_told_that_it_has_none() {
    let told = |markdown, math| {
        let out = book(markdown, math).export(Format::Epub).unwrap();
        out.diagnostics.iter().any(|d| d.code == "math.speech")
    };
    assert!(told("A $x$.\n", json!({"altText":"speech"})));
    assert!(!told("A $x$.\n", json!({})) && !told("A.\n", json!({"altText":"speech"})));
}

#[test]
fn mathml_for_a_document_has_only_what_the_schema_has() {
    let valid = |tex| Formula::parse(tex, false).unwrap().valid_mathml();
    let has = |tex, part: &str| assert!(valid(tex).contains(part), "{}", valid(tex));
    has(r"\mathcal{L}", "<mi mathvariant=\"script\">L</mi>");
    has(r"\mathbfcal{L}", "<mi mathvariant=\"bold-script\">L</mi>");
    has(r"\mathit{ab}", "mathvariant=\"italic\"");
    // An empty base keeps the script in its place.
    has("^2x", "<msup><mrow></mrow><mn>2</mn></msup>");
    has(r"\color{Tomato}{x}", "mathcolor=\"#ff6347\"");
    has(r"\color{red}{x}", "mathcolor=\"red\"");
    has(r"\toggle{a}{b}\endtoggle", "<maction actiontype=\"toggle\">");
    has(r"\cssId{b}{x}", "<mi>x</mi>");
    has(r"\class{one t<wo two}{x}", "<mi class=\"one two\">x</mi>");
    has(r"\class{<}{x}", "<mi>x</mi>");
    has(r"\href{https://example.com}{x}", "<mi href=\"https://example.com\">x</mi>");
    for to in ["javascript:alert(1)", " JavaScript:alert(1)", "data:text/html,a", "#there"] {
        let link = format!(r"\href{{{to}}}{{x}}");
        assert!(Formula::parse(&link, false).unwrap().valid_mathml().contains("<mi>x</mi>"), "{link}");
    }
    assert!(!valid(r"\begin{prooftree}\AxiomC{$A$}\UnaryInfC{$B$}\end{prooftree}").contains(" semantics="));
    // The exchange with other programs keeps the form of 1.x.
    assert!(Formula::parse(r"\mathcal{L}", false).unwrap().mathml().contains("-tex-calligraphic"));
}

#[test]
fn the_answers_of_an_exercise_name_their_formulas() {
    let source = ":::exercise{type=choice}\nWhat is $x$?\n\n- [x] $x = 2$\n- [ ] only $\\frac{4}{2}$ here\n:::\n";
    let page = bare(&epub(&book(source, json!({})), Format::Epub).0);
    assert_eq!(page.matches("<math ").count(), 3);
    assert!(page.contains("<p>a) x = 2</p></details>") && !page.contains('\u{fffc}'), "{page}");
}
