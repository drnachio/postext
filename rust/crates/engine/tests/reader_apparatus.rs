//! Notes, generated lists and passages inside the text of reflowable
//! publications.
#![cfg(feature = "publication")]
use postext_engine::{CONFIG_VERSION, Chapter, Engine, Format, OpenOptions};
use serde_json::{Value, json};

fn text(markdown: &str, config: Value) -> String {
    let mut engine = Engine::new();
    engine
        .register_font("EB Garamond", &include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf")[..])
        .unwrap();
    let locale = config["locale"].as_str().unwrap_or("en").to_owned();
    let manifest = json!({"version":1,"id":"text","name":"Text","locale":locale,"configVersion":CONFIG_VERSION,
        "markdown":"one.md","config":config,"resources":[]});
    let doc = OpenOptions::default()
        .from_parts(manifest, vec![Chapter::new("one.md", "", markdown)], Default::default())
        .unwrap();
    String::from_utf8(engine.compose(&doc).unwrap().export(Format::HtmlReflowable).unwrap().bytes).unwrap()
}
fn rule<'a>(out: &'a str, selector: &str) -> &'a str {
    let rest = out.split_once(&format!("\n{selector}{{")).unwrap_or_else(|| panic!("no {selector}")).1;
    &rest[..rest.find('}').unwrap()]
}
fn pt(value: f64) -> Value {
    json!({"value":value,"unit":"pt"})
}
fn ink(hex: &str) -> Value {
    json!({"hex":hex,"model":"hex"})
}
fn has(out: &str, part: &str) {
    assert!(out.contains(part), "no {part} in {}", &out[out.find("<main>").unwrap()..]);
}

#[test]
fn a_highlight_is_one_element_across_its_emphasis() {
    let styles = json!({"markStyles":[{"id":"m","background":ink("#336699"),"color":ink("#ffffff")},
        {"id":"n","backgroundEnabled":false,"line":{"position":"through","style":"wavy"}},{"id":"o"}]});
    let out = text("A :mark[bright *word*]{style=\"m\"} and :mark[plain]{style=\"n\"}.\n", styles);
    has(&out, "<mark class=\"pt-mk-m\">bright <em>word</em></mark>");
    assert!(rule(&out, ".pt-mk-m").starts_with("background-color:#336699;color:#ffffff;"));
    assert!(rule(&out, ".pt-mk-n").contains("text-decoration:line-through wavy;"));
    // Only what the text uses.
    assert!(!out.contains("pt-mk-o") && !out.contains(".pt-dots") && !out.contains(".footnote"));
}

#[test]
fn a_highlight_keeps_its_link_and_its_ink_wins() {
    let styles = json!({"markStyles":[{"id":"m","color":ink("#112233")}],
        "characterStyles":[{"id":"c","color":ink("#aa0000")}]});
    let source = "A [link :mark[in *it*]{style=\"m\"} on](https://example.com) and :mark[a :span[b]{style=\"c\"}].\n";
    let out = text(source, styles);
    has(&out, "<a href=\"https://example.com\">link <mark class=\"pt-mk-m\">in <em>it</em></mark> on</a>");
    let inside = ".pt-mk-m strong,.pt-mk-m em,.pt-mk-m code,.pt-mk-m [class*=pt-cs-],.chapter .pt-mk-m a.pt-ref";
    assert_eq!(rule(&out, inside), "color:inherit");
    // Without styles the page has no highlighter.
    let out = text("A :mark[bare] word.\n", json!({"markStyles":[]}));
    has(&out, "<mark>bare</mark>");
    assert_eq!(rule(&out, "mark:not([class])"), "background:none;color:inherit");
}

#[test]
fn character_styles_and_small_capitals_have_classes() {
    let styles = json!({"characterStyles":[{"id":"c","color":ink("#aa0000"),"textTransform":"uppercase"}]});
    let out = text("A :span[styled *word*]{style=\"c\"} and :smallcaps[Small] `code`.\n", styles);
    has(&out, "<span class=\"pt-cs-c\">styled <em>word</em></span>");
    has(&out, "<span class=\"pt-sc\">Small</span>");
    assert_eq!(rule(&out, ".pt-cs-c"), "color:#aa0000;text-transform:uppercase;");
    assert_eq!(rule(&out, ".pt-sc"), "font-variant-caps:small-caps");
    assert_eq!(rule(&out, "code"), "font:inherit");
}

#[test]
fn marks_beside_characters_and_titles_keep_their_passages() {
    let config = json!({"locale":"ja"});
    let out = text(":dots[重点]と:sideline[*二*線]{style=wavy}:name[人]:book[書名]。\n", config);
    has(&out, "<span class=\"pt-dots pt-dots-filled-sesame pt-dots-over\">重点</span>");
    has(&out, "<span class=\"pt-side pt-side-wavy\">");
    has(&out, "<span class=\"pt-proper\">人</span>『書名』。");
    assert!(rule(&out, ".pt-dots-filled-sesame").contains("filled sesame"));
    let lined = text(":book[書名]。\n", json!({"locale":"zh","cjk":{"bookTitleMark":"wavy"}}));
    has(&lined, "<span class=\"pt-book\">書名</span>。");
    assert!(rule(&lined, ".pt-book").contains("underline wavy"));
}

#[test]
fn the_characters_of_a_word_share_a_ruby_and_a_note_keeps_its_brackets() {
    let source = ":ruby[漢字]{rt=\"かん|じ\"}と:ruby[下]{rt=\"した\" pos=under}:warichu[割注]\
        :kunten[未]{kaeri=\"レ\" okuri=\"ダ\"}。\n";
    let out = text(source, json!({"locale":"ja"}));
    has(&out, "<ruby>漢<rt>かん</rt>字<rt>じ</rt></ruby>と<ruby class=\"pt-ruby-under\">下<rt>した</rt></ruby>");
    has(&out, "（<span class=\"pt-warichu\">割注</span>）");
    has(&out, "未<span class=\"pt-okuri\">ダ</span><span class=\"pt-kaeri\" aria-hidden=\"true\">レ</span></span>");
    assert_eq!(rule(&out, "rt"), "font-size:0.5em;");
}

#[test]
fn short_numbers_stand_upright_in_vertical_text() {
    let config = json!({"layout":{"layoutType":"single","writingMode":"vertical-rl"}});
    let source = "Year 12[^a] and :upright[AB].\n\n[^a]: One.\n";
    let out = text(source, config);
    has(&out, "Year <span class=\"pt-tcy\">12</span><a href=");
    // The call is one link, with its number in a cell.
    has(&out, "id=\"ref-0-1\"><sup><span class=\"pt-tcy\">1</span></sup></a>");
    has(&out, "<span class=\"pt-upright\">AB</span>");
    assert!(rule(&out, ".pt-tcy").contains("text-combine-upright:all"));
    assert!(!text(source, json!({})).contains("pt-tcy"));
}

#[test]
fn notes_have_the_type_of_print() {
    let notes =
        json!({"fontSize":pt(4.),"lineHeight":pt(6.),"color":ink("#445566"),"textAlign":"left","spaceBetween":pt(2.)});
    let out = text("Bees[^a].\n\n[^a]: First.\n", json!({"bodyText":{"fontSize":pt(8.)},"footnotes":notes}));
    assert_eq!(rule(&out, ".footnote"), "font-size:0.5em;color:#445566;text-align:start;margin-block-end:0.5em");
}

#[test]
fn a_row_of_the_contents_has_no_page_number() {
    let out = text("Before.\n\n:::toc\n\n# One {subtitle=\"By me\"}\n\nText.\n", json!({}));
    has(&out, "<nav role=\"doc-toc\" class=\"pt-toc\"><ol><li id=\"toc1b2e1\">");
    has(&out, ">One</a>");
    assert!(out.contains(".pt-toc-subtitle"));
}

const TERMS: &str = ":::terms\npdfua:\n  short: PDF/UA\n  long: PDF for Universal Accessibility\n  description: The *ISO* standard.\nkerning:\n  term: kerning\n  description: The space **between** letters.\n:::\n\n";

#[test]
fn a_glossary_is_a_list_of_definitions() {
    let source = format!("{TERMS}We tag for :gls{{pdfua}} and :gls{{kerning}}, then :gls{{pdfua}}.\n\n:::glossary\n");
    let out = text(&source, json!({}));
    has(&out, "<a href=\"#gls1b3e1\" class=\"pt-gls-ref\"><dfn>kerning</dfn></a>");
    has(&out, "<abbr title=\"PDF for Universal Accessibility\">PDF/UA</abbr>.");
    has(
        &out,
        "<section role=\"doc-glossary\" class=\"pt-glossary\"><dl class=\"pt-gls\">\n<div><dt id=\"gls1b3e1\"><dfn><strong>kerning</strong></dfn></dt><dd>",
    );
    has(&out, "letters, <a href=\"#c1b2\" class=\"pt-pageref\">1</a>.</dd></div>");
    has(&out, "</dl></section>\n");
    assert!(rule(&out, ".pt-gls>div").starts_with("padding-inline-start:1.5em;text-indent:-1.5em;"));
}

#[test]
fn a_definition_beside_the_text_follows_its_paragraph() {
    let page = json!({"width":pt(560.),"height":pt(560.),"margins":{"left":pt(140.),"right":pt(140.)}});
    let config = json!({"page":page,"glossary":{"margin":{"enabled":true}}});
    let out = text(&format!("{TERMS}The :gls{{kerning}} here.\n"), config);
    has(&out, "<aside id=\"def1b2e1\" class=\"pt-margin-gloss\"><p><strong>kerning</strong>");
    assert!(rule(&out, ".pt-margin-gloss").contains("font-size:0.8em;"));
    // Without room beside the text it is a note, called after the word.
    let note = text(&format!("{TERMS}The :gls{{kerning}} here.\n"), json!({"glossary":{"margin":{"enabled":true}}}));
    has(&note, "<dfn>kerning</dfn><a href=");
}

#[test]
fn an_index_has_a_paragraph_for_each_term() {
    let source = "A :index{term=\"Bee\"} b :index{term=\"Bee!queen\"} c :index{term=\"Wax\"}.\n\n:::index\n";
    let out = text(source, json!({"index":{"indent":pt(8.),"fontSize":pt(8.)}}));
    has(
        &out,
        "<p class=\"pt-index-group\"><strong>B</strong></p>\n<p class=\"pt-index-entry\" id=\"idx1b2e1\">Bee, <a href=\"#c1b1\" class=\"pt-pageref\">1</a></p>",
    );
    has(&out, "<p class=\"pt-index-group\"><strong>W</strong></p>");
    assert!(rule(&out, "p.pt-index-entry").contains("text-indent:-2em"));
}

#[test]
fn a_citation_leads_to_its_own_entry() {
    let source = "# A\n\nSee [@tinker] and [@bee].\n\n:::bibliography\n\n:::references{format=bibtex}\n\
        @book{tinker, author = {Tinker, Miles}, title = {Print}, publisher = {Iowa}, year = 1963}\n\
        @book{bee, author = {Bee, Ann}, title = {Bees}, publisher = {Hive}, year = 1970}\n:::\n";
    let out = text(source, json!({}));
    has(&out, "<a href=\"#g3\" class=\"pt-cite\">(Tinker, 1963)</a>");
    has(&out, "<p id=\"g1\" class=\"pt-bib-title\">");
    has(&out, "<p id=\"g3\" class=\"pt-bib\">Tinker");
    assert!(rule(&out, "p.pt-bib").contains("padding-inline-start:2em;text-indent:-2em;"));
}
