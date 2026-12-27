//! A link of several runs is one element in every reader format.
#![cfg(feature = "publication")]
#[path = "common/words.rs"]
mod words;
use postext_compress::unzip;
use postext_engine::{CONFIG_VERSION, Chapter, Engine, Format, OpenOptions};
use serde_json::{Value, json};

fn export(markdown: &str, config: Value, format: Format) -> Vec<u8> {
    let mut engine = Engine::new();
    engine
        .register_font("EB Garamond", &include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf")[..])
        .unwrap();
    let manifest = json!({"version":1,"id":"links","name":"Links","locale":"en","configVersion":CONFIG_VERSION,
        "markdown":"one.md","config":config});
    let doc = OpenOptions::default()
        .from_parts(manifest, vec![Chapter::new("one.md", "", markdown)], Default::default())
        .unwrap();
    engine.compose(&doc).unwrap().export(format).unwrap().bytes
}

/// The text of an HTML page, or of the parts of an EPUB, which are XML.
fn read(markdown: &str, config: &Value, format: Format) -> String {
    let bytes = export(markdown, config.clone(), format);
    let out = if matches!(format, Format::Html | Format::HtmlReflowable) {
        let page = String::from_utf8(bytes).unwrap();
        let body = page.split_once("<main").unwrap().1;
        let body = body.split_once("</details>").map_or(body, |(_, pages)| pages);
        let body = if format == Format::Html {
            &words::joined(body).replace(" rel=\"noopener noreferrer\"", "")
        } else {
            body
        };
        // The picture of a page can have links of its own.
        let mut parts = body.split("<svg");
        let mut out = String::from(parts.next().unwrap());
        parts.for_each(|p| out += p.split_once("</svg>").unwrap().1);
        out
    } else {
        let mut out = String::new();
        for part in unzip(&bytes, 0).unwrap() {
            let name = String::from_utf8(part.name).unwrap();
            if name.ends_with(".xhtml") && !name.contains("nav") {
                let text = String::from_utf8(part.data).unwrap();
                let options = roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() };
                let tree = roxmltree::Document::parse_with_options(&text, options).unwrap();
                let anchors = tree.descendants().filter(|n| n.has_tag_name(("http://www.w3.org/1999/xhtml", "a")));
                for a in anchors {
                    assert!(a.ancestors().skip(1).all(|n| n.tag_name().name() != "a"), "a link in a link: {text}");
                }
                out += &text;
            }
        }
        out
    };
    assert_eq!(out.matches("<a ").count(), out.matches("</a>").count());
    out
}
const ALL: [Format; 4] = [Format::Html, Format::HtmlReflowable, Format::Epub, Format::EpubFixed];
const FLOW: [Format; 2] = [Format::HtmlReflowable, Format::Epub];
const FIXED: [Format; 2] = [Format::Html, Format::EpubFixed];

#[track_caller]
fn has(markdown: &str, config: Value, formats: &[Format], parts: &[&str]) {
    for &format in formats {
        let out = read(markdown, &config, format);
        for part in parts {
            assert!(out.contains(part), "no {part} in {format:?}: {out}");
        }
    }
}
fn count(out: &str, href: &str) -> usize {
    out.matches(&format!("<a href=\"{href}\"")).count()
}

#[test]
fn emphasis_code_and_formulas_stay_in_one_link() {
    let source = "One [**bold** plain `code` *it* $x^2$ end](https://a.org/?a=1&b=2) after.\n";
    let one = "One <a href=\"https://a.org/?a=1&amp;b=2\"><strong>bold</strong> plain <code>code</code> <em>it</em> \
        <span class=\"pt-math\"";
    has(source, json!({}), &ALL, &[one, "</math></span></span>", " end</a> after."]);
    let angles = ["<a href=\"https://a.org?q=&lt;2&gt;\">x</a> <a href=\"https://b.org\">y</a>"];
    has("[x](https://a.org?q=<2>) [y](<https://b.org>)\n", json!({}), &ALL, &angles);
    // A link can be a formula alone.
    let alone = ["<a href=\"https://a.org\"><span class=\"pt-math\"", "</math></span></span>", "</a> and"];
    has("[$x$](https://a.org) and.\n", json!({}), &ALL, &alone);
}

#[test]
fn neighbours_with_one_address_are_one_link() {
    let source = "A [**one**](https://a.org)[two](https://a.org) and [a](https://b.org) [b](https://b.org) \
        [c](https://c.org) or [d](https://d.org) to [the **end**](#end).\n\n## End {#end}\n";
    has(
        source,
        json!({}),
        &ALL,
        &[
            "<a href=\"https://a.org\"><strong>one</strong>two</a> and <a href=\"https://b.org\">a b</a> <a href=\"https://c.org\">c</a> or \
                <a href=\"https://d.org\">d</a> to <a href=\"",
            "class=\"pt-ref\">the <strong>end",
        ],
    );
}

#[test]
fn raised_and_lowered_words_stay_in_the_link() {
    let source = "A [a^2^ b~3~ c](https://a.org), [^x^](https://b.org) and x^[up b](https://c.org)^ or 2^3^ \
        and y^[up **b**](https://d.org)^.\n";
    let parts = [
        "<a href=\"https://a.org\">a<sup>2</sup> b<sub>3</sub> c</a>, <a href=\"https://b.org\"><sup>x</sup></a> and",
        " and x<a href=\"https://c.org\"><sup>up b</sup></a> or 2<sup>3</sup> and y",
        // Bold words inside part the raised ones, as in 1.x.
        "^<a href=\"https://d.org\">up <strong>b</strong></a>^.",
    ];
    has(source, json!({}), &ALL, &parts);
}

#[test]
fn a_link_inside_a_word_has_only_its_letters() {
    // The letters around it are shaped with those of the link.
    let source =
        "Pre[fix](https://a.org)ed ([paren](https://b.org)), co`de`d and x[a](https://c.org)y[b](https://d.org).\n";
    let parts =
        ["Pre<a href=\"https://a.org\">fix</a>ed (<a href=\"https://b.org\">paren</a>), co<code>de</code>d and \
            x<a href=\"https://c.org\">a</a>y<a href=\"https://d.org\">b</a>."];
    has(source, json!({}), &ALL, &parts);
    has("كتب[كلمة](https://a.org)ه.\n", json!({"locale":"ar"}), &ALL, &["كتب<a href=\"https://a.org\">كلمة</a>ه"]);
    has(
        "彼は[文章](https://a.org)と書く。\n",
        json!({"locale":"ja"}),
        &ALL,
        &["彼は<a href=\"https://a.org\">文章</a>と書く。"],
    );
    // Beside a chip each part has a place of its own.
    let page = String::from_utf8(export("A :chip[K] Pre[fix](https://a.org)ed\n", json!({}), Format::Html)).unwrap();
    let place = |word: &str| -> f64 {
        let tag = page.split_once(&format!("%\">{word}</span>")).unwrap().0;
        tag.rsplit_once("left:").unwrap().1.parse().unwrap()
    };
    assert!(place("Pre") < place("fix") && place("fix") < place("ed"), "{page}");
}

#[test]
fn a_word_cut_beside_its_link_keeps_the_hyphen_out() {
    let pt = |n: i32| json!({"value":n,"unit":"pt"});
    let config = json!({"page":{"width":pt(150),"height":pt(300),
        "margins":{"top":pt(30),"bottom":pt(30),"left":pt(20),"right":pt(20)}}});
    let source = "Incomprehensibil[ities](https://a.org) and uncharacteristical[ly](https://b.org) said. ".repeat(6);
    let flow = read(&source, &config, Format::Epub);
    assert_eq!(flow.matches(">ities</a>").count(), 6);
    let fixed = read(&source, &config, Format::EpubFixed);
    let words = |href: &str| -> String {
        let link = format!("<a href=\"{href}\">");
        fixed.split(&*link).skip(1).map(|s| s.split_once("</a>").unwrap().0).collect()
    };
    assert_eq!(words("https://a.org").replace('-', ""), "ities".repeat(6), "{fixed}");
    assert_eq!(words("https://b.org").replace('-', ""), "ly".repeat(6), "{fixed}");
}

#[test]
fn notes_and_references_leave_the_link_around_them() {
    let source = "# Top {#top}\n\nSee [a word[^n] more **b**](https://a.org) here.\n\n[^n]: With [one **b**](https://b.org) x.\n";
    for format in ALL {
        let out = read(source, &json!({}), format);
        assert!(out.contains("<a href=\"https://a.org\">a word</a><a href="), "{format:?}: {out}");
        assert!(out.contains("</a><a href=\"https://a.org\"> more <strong>b</strong></a> here."), "{format:?}: {out}");
        assert!(out.contains("<a href=\"https://b.org\">one <strong>b</strong></a>"), "{format:?}: {out}");
        assert_eq!(out.matches("role=\"doc-noteref\"").count(), 1);
        assert_eq!(out.matches(" id=\"ref-").count(), 1);
    }
}

#[test]
fn passages_stand_inside_the_link_unless_they_go_beyond_it() {
    let config = json!({"markStyles":[{"id":"m"}],"characterStyles":[{"id":"c","italic":true}]});
    let source = "A [link :mark[in *it*]{style=m} on](https://a.org), :mark[a [b *d*](https://b.org) e]{style=m}, \
        :mark[[all *of*](https://c.org)]{style=m} and :span[x [y **z**](https://d.org)]{style=c}.\n";
    has(
        source,
        config,
        &FLOW,
        &[
            "<a href=\"https://a.org\">link <mark class=\"pt-mk-m\">in <em>it</em></mark> on</a>",
            "<mark class=\"pt-mk-m\">a <a href=\"https://b.org\">b <em>d</em></a> e</mark>",
            "<a href=\"https://c.org\"><mark class=\"pt-mk-m\">all <em>of</em></mark></a>",
            "<span class=\"pt-cs-c\">x </span><a href=\"https://d.org\"><span class=\"pt-cs-c\">y <strong>z</strong></span></a>",
        ],
    );
}

#[test]
fn a_link_has_one_element_on_each_line_of_a_fixed_page() {
    let words = "many **words in** the middle of it ".repeat(12);
    let source = format!("Go [{}](https://a.org) end.\n", words.trim());
    for format in FIXED {
        let out = read(&source, &json!({}), format);
        let lines = out.split("<span class=\"line").filter(|l| l.contains("https://a.org"));
        let each: Vec<_> = lines.map(|l| count(l, "https://a.org")).collect();
        assert!(each.len() > 3 && each.iter().all(|&n| n == 1), "{each:?}");
        assert!(out.contains("Go <a href=\"https://a.org\">many <strong>"));
    }
    for format in FLOW {
        assert_eq!(count(&read(&source, &json!({}), format), "https://a.org"), 1);
    }
}

#[test]
fn a_page_that_starts_inside_a_link_does_not_divide_it() {
    let pt = |n: i32| json!({"value":n,"unit":"pt"});
    let config = json!({"page":{"width":pt(220),"height":pt(160),
        "margins":{"top":pt(30),"bottom":pt(30),"left":pt(20),"right":pt(20)}}});
    let source = format!("Go [{}](https://a.org) end.\n", "many **words in** it ".repeat(60).trim());
    let out = read(&source, &config, Format::Epub);
    assert_eq!(count(&out, "https://a.org"), 1);
    let link = out.split_once("<a href=\"https://a.org\"").unwrap().1.split_once("</a>").unwrap().0;
    assert!(link.contains("role=\"doc-pagebreak\""));
    // Each page of print has its own.
    for page in read(&source, &config, Format::EpubFixed).split("<div class=\"copy\">").skip(1) {
        assert!(count(page, "https://a.org") > 0);
    }
}

#[test]
fn a_large_initial_is_part_of_the_link_that_starts_in_it() {
    let config = json!({"layout":{"layoutType":"single"},
        "paragraphStyles":[{"id":"intro","fontFamily":"EB Garamond","dropCap":{"lines":2}}]});
    let text = "goes on for some more words so that the paragraph has several lines of its own beside the letter";
    let source = format!(":::paragraphs{{style=intro}}\n“[**H**ello *there*](https://a.org) {text} {text}.\n:::\n");
    let out = read(&source, &config, Format::Epub);
    assert!(out.contains("class=\"pt-dropcap"), "{out}");
    assert_eq!(count(&out, "https://a.org"), 1, "{out}");
    assert!(out.contains("“<strong>H</strong></span>ello <em>there</em></a> goes"), "{out}");
    // As in 1.x, the letter of a fixed page is read without its link.
    assert_eq!(count(&read(&source, &config, Format::EpubFixed), "https://a.org"), 1);
}

#[test]
fn right_to_left_words_and_readings_stay_in_one_link() {
    let source = "A [abc :rtl[سلام **عليكم**] x](https://a.org) and :rtl[سلام [عليكم **x**](https://b.org) سلام].\n";
    has(
        source,
        json!({}),
        &FLOW,
        &[
            "<a href=\"https://a.org\">abc <bdi dir=\"rtl\">سلام <strong>عليكم</strong></bdi> x</a>",
            "<bdi dir=\"rtl\">سلام <a href=\"https://b.org\">عليكم <strong>x</strong></a> سلام</bdi>",
        ],
    );
    for format in FIXED {
        let out = read(source, &json!({}), format);
        assert_eq!((count(&out, "https://a.org"), count(&out, "https://b.org")), (1, 1), "{out}");
    }
    let ruby = "[:ruby[漢字]{rt=\"かん|じ\"}と](https://a.org)\n";
    let one = "<a href=\"https://a.org\"><ruby>漢<rt>かん</rt>字<rt>じ</rt></ruby>と</a>";
    has(ruby, json!({"locale":"ja"}), &FLOW, &[one]);
}

#[cfg(feature = "pdf")]
#[test]
fn a_link_has_one_area_on_each_line_of_the_pdf() {
    let areas = |source: &str| {
        let pdf = export(source, json!({}), Format::Pdf);
        String::from_utf8_lossy(&pdf).matches("/Subtype /Link ").count()
    };
    assert_eq!(areas("One [**bold** plain `code` *it* end](https://a.org) after.\n"), 1);
    assert_eq!(areas("One [see :chip[Key] and *it*](https://a.org) after.\n"), 1);
    // A formula has no area, and a note has its own.
    assert_eq!(areas("One [see $x$ **and** *it*](https://a.org) after.\n"), 2);
    let words = "many **words in** the middle of it ".repeat(12);
    let source = format!("Go [{}](https://a.org) end.\n", words.trim());
    let page = read(&source, &json!({}), Format::Html);
    assert_eq!(areas(&source), count(&page, "https://a.org"));
}
