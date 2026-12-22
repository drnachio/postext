use super::*;

fn reading(view: &Snapshot) -> (String, String, String) {
    let html = String::from_utf8(view.export(Format::HtmlReflowable).unwrap().bytes).unwrap();
    let files = archive(view, Format::Epub);
    graph(&files, view.page_count());
    let chapter = &files["OEBPS/text/chapter-001.xhtml"];
    xml(chapter);
    (
        html,
        String::from_utf8(chapter.clone()).unwrap(),
        String::from_utf8(files["OEBPS/styles/book.css"].clone()).unwrap(),
    )
}

#[test]
fn labels_and_keys_survive_soft_wraps_table_cells_and_page_markers() {
    let v: Value = serde_json::from_str(include_str!("../../../../migration/inline-reader.json")).unwrap();
    let view = compose(&[v["markdown"].as_str().unwrap()], v["config"].clone());
    let (html, xhtml, css) = reading(&view);
    for s in [&html, &xhtml] {
        assert!(!s.contains(['\u{2064}', '\u{e1a0}']));
        assert_eq!(s.matches("class=\"pt-swatch\"").count(), 12);
        assert_eq!(s.matches("class=\"pt-chip ").count(), 24);
        for term in [
            "aria-label=\"#1188aacc\"",
            "aria-label=\"?\"",
            "width:0.727em;height:0.727em;box-sizing:border-box;border:none",
            "border-width:0.1em;border-color:#334455;border-radius:0.2em;margin-inline-end:0.3em",
            "pt-chip-total_2f_20ac",
            "pt-chip-field pt-chip-empty",
            "data-pt-field=\"row.price\"",
            "aria-label=\"answer\"",
            "<strong>hot</strong> &amp; <em>cold</em>",
            "<strong><em>&lt;5 &amp; 7&gt;</em></strong>",
            "dir=\"auto\"",
            "مصر 21",
            "href=\"https://example.org/here\"",
            "href=\"https://example.org/sea\"",
        ] {
            assert!(s.contains(term), "{term}");
        }
        let cells = s.split_once("<tbody>").unwrap().1.split_once("</tbody>").unwrap().0;
        assert!(cells.contains("#092132") && cells.contains("pt-chip-badge"));
        assert_eq!(s.matches("number 13").count(), 1);
    }
    // EPUBCheck CSS-001 requires direction on the markup.
    assert!(!css.contains("unicode-bidi"));
    for term in [
        ".pt-chip-field{",
        "border-bottom:0.667px dashed #999999",
        "min-width:min(5.455em,100%)",
        "padding:0.222em 0.667em 0.111em",
        "font-size:0.818em",
        "background-color:#eeeebb",
        "font-family:\"IBM Plex Sans Arabic\",sans-serif",
    ] {
        assert!(html.contains(term) && css.contains(term), "{term}");
    }
}

#[test]
fn names_and_inks_cannot_break_out_of_css_or_introduce_active_destinations() {
    let style = json!([{"id":"a</style>","fontFamily":"\"</style><script>foo",
        "borderColor":{"hex":"red;url(unsafe)"},"underline":"style;url(unsafe)"}]);
    let raw =
        r#"[:swatch{color="url(unsafe)"}](javascript:bad) :chip[ ]{field="q" tooltip="A & B"} :chip[x]{style=other}"#;
    let (html, chapter, css) = reading(&compose(&[raw], json!({"chipStyles":style})));
    for s in [&html, &chapter] {
        assert!(s.contains("aria-label=\"?\""));
        assert!(s.contains("aria-label=\"A &amp; B\""));
        assert!(s.contains("pt-chip-a_3c_2fstyle_3e"));
        assert!(!s.contains("javascript:"));
    }
    assert_eq!(html.matches("</style>").count(), 1);
    for s in [&html, &chapter, &css] {
        assert!(!s.contains("<script>") && !s.contains("url(unsafe)"));
    }
}

#[test]
fn plain_and_disabled_styles_preserve_authored_scalars_and_no_implicit_style_is_added() {
    let raw = "Author \u{2064} \u{e1a0}";
    let (html, xhtml, css) = reading(&compose(&[raw], json!({})));
    assert!(html.contains(raw) && xhtml.contains(raw));
    assert!(!css.contains(".pt-swatch") && !css.contains(".pt-chip"));
    let (html, xhtml, css) = reading(&compose(&[":chip[**words**]"], json!({"chipStyles":[]})));
    for s in [&html, &xhtml] {
        assert!(s.contains("<strong>words</strong>") && !s.contains("pt-chip-chip"));
    }
    assert!(!css.contains(".pt-chip-chip"));
}

#[test]
fn distinct_style_names_cannot_steal_another_selector_or_the_empty_class() {
    let v = compose(
        &[r#":chip[a]{style="a/b"} :chip[b]{style="a_2fb"} :chip[c]{style=empty}"#],
        json!({"chipStyles":[{"id":"a/b"},{"id":"a_2fb"},{"id":"empty"}]}),
    );
    let (html, xhtml, css) = reading(&v);
    for id in ["a_2fb", "a_2fb_1", "empty_2"] {
        let class = format!("pt-chip-{id}");
        assert!(css.contains(&format!(".{class}{{")));
        for s in [&html, &xhtml] {
            assert_eq!(s.matches(&format!("class=\"pt-chip {class}\"")).count(), 1);
        }
    }
}

#[test]
fn the_face_used_only_in_a_label_must_be_authorised_before_embedding() {
    let arabic =
        include_bytes!("../../../../../packages/postext-pdf/src/__tests__/fixtures/bidi/IBMPlexSansArabic-Regular.ttf");
    for allowed in [false, true] {
        let mut engine = Engine::new();
        engine.register_font("EB Garamond", ROMAN).unwrap();
        let mut face = postext_engine::FontDescriptor::new("Label");
        face.redistributable = allowed;
        engine.register_font(face, arabic.as_slice()).unwrap();
        let config = json!({"chipStyles":[{"id":"rtl","fontFamily":"Label"}]});
        let doc =
            Document::book("Atlas", "en", vec![Chapter::new("one.md", "", "City :chip[بغداد].")], config).unwrap();
        let view = engine.compose(&doc).unwrap();
        let files = archive(&view, Format::Epub);
        let faces = files.iter().filter(|(k, _)| k.contains("/fonts/")).collect::<Vec<_>>();
        assert_eq!(faces.len(), usize::from(allowed));
        if allowed {
            assert_eq!(faces[0].1.as_slice(), arabic.as_slice());
        }
        let html = String::from_utf8(view.export(Format::HtmlReflowable).unwrap().bytes).unwrap();
        assert_eq!(html.contains("@font-face{font-family:\"Label\""), allowed);
    }
}

#[test]
fn labelled_objects_in_fixed_formats_keep_the_glyph_order_and_area_of_each_link() {
    let config = json!({"layout":{"layoutType":"single"},"chipStyles":[{"id":"badge"}]});
    let view = compose(
        &[
            "Key [:swatch{color=#18ac}](https://example.net/map) and [:chip[**H** & *C*]](https://example.net/city). Field :chip[ ]{field=q tooltip=\"Your name\"}.",
        ],
        config,
    );
    let files = archive(&view, Format::EpubFixed);
    let html = String::from_utf8(view.export(Format::Html).unwrap().bytes).unwrap();
    for text in [html.as_str(), std::str::from_utf8(&files["OEBPS/pages/page-0001.xhtml"]).unwrap()] {
        assert!(!text.contains(['\u{2064}', '\u{e1a0}']));
        assert_eq!(text.matches("class=\"pt-swatch\"").count(), 1);
        assert!(text.contains("aria-label=\"#1188aacc\"") && text.contains("aria-label=\"Your name\""));
        assert!(text.contains("data-pt-field=\"q\""));
        assert_eq!(text.matches("href=\"https://example.net/").count(), 2);
        assert!(!text.contains("**H**"));
        let overlay = text.split("class=\"copy\"").nth(1).unwrap();
        assert!(!overlay.contains("background-color:#1188aacc"));
    }
    let svg = std::str::from_utf8(&files["OEBPS/art/page-1.svg"]).unwrap();
    assert!(!svg.contains(['\u{2064}', '\u{e1a0}']));
    assert_eq!(svg.matches("H &amp; C").count(), 1);
    assert_eq!(svg.matches("Your name").count(), 1);
}
