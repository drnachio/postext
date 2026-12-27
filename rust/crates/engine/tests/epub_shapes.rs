//! Arabic pages of a fixed EPUB, whose letters are glyphs that the engine
//! has already shaped, under private codes that nobody reads.
#![cfg(feature = "pdf")]
use postext_compress::unzip;
use postext_engine::{
    CancellationToken, Chapter, Engine, ExportOptions, FontDescriptor, Format, OpenOptions, Rect, Snapshot,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const AMIRI: &[u8] = include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/arabic/amiri-subset.ttf");
const JP: &[u8] =
    include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/cjk/noto-serif-jp-vertical.ttf");
const TEXT: &str = "قَالَ عَلِيّ: كَتَبَ سَلِيم رِسَالَة وَكِتَابَ مِنَ الْمَلِكِ، وَهْيَ مَعَ حَسَن (١٢٣).\n\n\
    # كتاب\n\nقال سليم لعلي كل ليلة: سلام عليكم وعلينا وكل من سمع كلامنا من مكتب الملك، ولم يكتب رسالة.\n";

type Files = BTreeMap<String, Vec<u8>>;

fn compose(own: impl Fn(&mut Value), free: bool) -> Snapshot {
    compose_text(own, free, TEXT)
}
fn compose_text(own: impl Fn(&mut Value), free: bool, text: &str) -> Snapshot {
    let pt = |v: i32| json!({"value":v,"unit":"pt"});
    let mut config = json!({"locale":"ar","layout":{"layoutType":"single"},"page":{"width":pt(240),"height":pt(300),"dpi":144,
        "margins":{"left":pt(28),"top":pt(28),"right":pt(28),"bottom":pt(28)}},
        "bodyText":{"fontFamily":"Amiri","fontSize":pt(13),"textAlign":"justify"},"headings":{"fontFamily":"Amiri"}});
    own(&mut config);
    let manifest = json!({"name":"كتاب","version":1,"id":"ar","configVersion":postext_engine::CONFIG_VERSION,
        "locale":"ar","markdown":"x.md","config":config});
    let doc =
        OpenOptions::default().from_parts(manifest, vec![Chapter::new("x.md", "", text)], BTreeMap::new()).unwrap();
    let mut engine = Engine::new();
    for weight in [400, 700] {
        let mut face = FontDescriptor::new("Amiri").style(weight, false);
        face.redistributable = free;
        engine.register_font(face, AMIRI).unwrap();
    }
    let mut face = FontDescriptor::new("Noto Serif JP");
    face.redistributable = free;
    engine.register_font(face, JP).unwrap();
    engine.compose(&doc).unwrap()
}
fn export(view: &Snapshot, embed: bool) -> Files {
    let options = ExportOptions { embed_fonts: embed, ..ExportOptions::default() };
    let epub = view.export_with(Format::EpubFixed, &options, &CancellationToken::default(), |_| ()).unwrap();
    unzip(&epub.bytes, 0).unwrap().into_iter().map(|m| (String::from_utf8(m.name).unwrap(), m.data)).collect()
}
fn text(files: &Files, part: &str) -> String {
    let own = files.iter().filter(|(name, _)| name.contains(part));
    own.map(|(_, bytes)| String::from_utf8_lossy(bytes)).collect()
}
fn private(c: char) -> bool {
    matches!(c, '\u{e000}'..='\u{f8ff}' | '\u{f0000}'..='\u{10ffff}')
}
/// The hidden layers of the pages, and the pages without them.
fn split(files: &Files) -> (String, String) {
    let (mut own, mut left) = (String::new(), text(files, "/page-0"));
    while let Some(start) = left.find("<div class=\"shapes\"") {
        let end = start + left[start..].find("</div>").unwrap() + 6;
        own.extend(left.drain(start..end));
    }
    (own, left)
}
fn between<'a>(s: &'a str, a: &str, b: &str) -> Option<&'a str> {
    s.split_once(a)?.1.split_once(b).map(|s| s.0)
}

#[test]
fn nobody_reads_the_private_codes() {
    let view = compose(|_| (), true);
    let files = export(&view, true);
    let (shapes, page) = split(&files);
    assert!(shapes.starts_with(r#"<div class="shapes" dir="ltr" aria-hidden="true">"#));
    // They are only in the values of an attribute, on elements without text.
    assert!(shapes.matches("data-g=").count() >= 5);
    let mut other = shapes.clone();
    while let Some(codes) = between(&other, "data-g=\"", "\"").map(str::to_owned) {
        assert!(codes.chars().all(|c| c == ' ' || private(c)), "{codes}");
        other = other.replacen(&format!("data-g=\"{codes}\""), "", 1);
    }
    assert!(!other.contains(private));
    assert!(shapes.split("<span").skip(1).all(|s| s.contains("\"></span>")));
    // What is left is the page of a book with outlines, letter by letter.
    assert!(!page.contains(private));
    let drawn = export(&view, false);
    assert_eq!(page, text(&drawn, "/page-0"));
    assert!(page.contains("عَلِيّ"));
    // The drawing has no letters, nor their labels.
    let art = text(&files, "art/page-");
    assert!(!art.contains("<use ") && !art.contains("aria-label"));
    assert!(text(&drawn, "art/page-").contains("<use "));
    assert!(text(&files, ".css").contains("content:attr(data-g)"));
    assert!(text(&files, ".opf").contains("fonts/shapes-1.ttf"));
}

#[test]
fn each_line_is_where_the_layout_put_it() {
    let view = compose(|_| (), true);
    let files = export(&view, true);
    let css = text(&files, ".css");
    let font = |name: &str| {
        let file = between(css.split_once(&format!("font-family:{name};src:url(\"")).unwrap().1, "/", "\"").unwrap();
        ttf_parser::Face::parse(&files[&format!("OEBPS/{file}")], 0).unwrap()
    };
    let mut count = 0;
    for page in view.pages() {
        let xhtml =
            String::from_utf8_lossy(&files[&format!("OEBPS/pages/page-{:04}.xhtml", page.index + 1)]).into_owned();
        let width: f64 = between(&xhtml, "content=\"width=", ",").unwrap().parse().unwrap();
        let scale = width / page.bounds.width;
        // The ink of the glyphs, by the height of the line.
        let mut set: BTreeMap<i64, Rect> = BTreeMap::new();
        for span in xhtml.split("<span class=\"s").skip(1).filter(|s| s.contains("data-g=")) {
            let value = |name: &str, end| between(span, name, end).map(|v| v.parse::<f64>().unwrap());
            let (left, top) = (value("left:", "px").unwrap(), value("top:", "px").unwrap());
            let size = value("scale(", ")").unwrap() * 200.;
            let gap = value("word-spacing:", "px").unwrap_or(0.) / 200.;
            let face = font(&format!("s{}", span.split_once('"').unwrap().0));
            let upem = f64::from(face.units_per_em());
            assert_eq!(f64::from(face.ascender()), (0.88 * upem).round());
            let mut pen = 0.;
            for c in between(span, "data-g=\"", "\"").unwrap().chars() {
                let g = face.glyph_index(c).expect("in the face");
                if let Some(b) = face.glyph_bounding_box(g) {
                    let em = |v: i16| f64::from(v) / upem * size;
                    let (x, y) = (left + pen * size + em(b.x_min), top + 0.88 * size - em(b.y_max));
                    let ink = Rect::new(x, y, em(b.x_max) - em(b.x_min), em(b.y_max) - em(b.y_min));
                    set.entry((top * 1e3) as i64).and_modify(|r| *r = r.union(ink)).or_insert(ink);
                }
                pen += f64::from(face.glyph_hor_advance(g).unwrap()) / upem + if c == ' ' { gap } else { 0. };
            }
        }
        // The folio has no line in the text.
        for line in page.fragments.iter().flat_map(|f| f.positioned_lines()) {
            let ink = line.line.runs.iter().filter_map(|r| r.ink).reduce(Rect::union).unwrap();
            let ink = ink.translate(line.origin());
            let near = |a: f64, b: f64| (a - b * scale).abs() < 0.01;
            let same = |r: &Rect| {
                near(r.x, ink.x) && near(r.y, ink.y) && near(r.right(), ink.right()) && near(r.bottom(), ink.bottom())
            };
            assert!(set.values().any(same), "{}: {ink:?} at {scale} in {set:?}", line.text());
            count += 1;
        }
    }
    assert!(count > 4);
}

#[test]
fn a_face_has_the_shapes_and_its_licence() {
    let files = export(&compose(|_| (), true), true);
    let fonts: Vec<_> = files.iter().filter(|(n, _)| n.contains("/shapes-")).collect();
    assert!(!fonts.is_empty());
    for (name, bytes) in fonts {
        assert!(bytes.len() < AMIRI.len() / 2, "{name}: {} of {}", bytes.len(), AMIRI.len());
        let face = ttf_parser::Face::parse(bytes, 0).unwrap();
        // No letter of a language, and no rule to change one glyph for another.
        assert!(face.glyph_index('ك').is_none() && face.glyph_index(' ').is_some());
        assert!(face.tables().gsub.is_none() && face.tables().gpos.is_none());
        let source = ttf_parser::Face::parse(AMIRI, 0).unwrap();
        for id in [0, 13, 14] {
            let find =
                |f: &ttf_parser::Face<'_>| f.names().into_iter().find(|n| n.name_id == id).and_then(|n| n.to_string());
            assert_eq!(find(&face), find(&source), "{id}");
        }
    }
}

#[test]
fn outlines_stay_without_a_font_to_give() {
    for (free, embed) in [(false, true), (true, false)] {
        let files = export(&compose(|_| (), free), embed);
        assert!(!files.keys().any(|n| n.contains("shapes-")));
        assert!(!text(&files, "/page-0").contains("data-g"));
        assert!(text(&files, "art/page-1").contains("<use "));
    }
}

#[test]
fn a_frame_goes_around_the_letters_and_a_panel_over_them() {
    let pt = |v: i32| json!({"value":v,"unit":"pt"});
    let place = json!({"anchor":{"to":"page","edge":"top-left"},"offset":{"x":pt(14),"y":pt(14)},
        "size":{"width":pt(212),"height":pt(272)}});
    let frame = json!({"borderColor":{"hex":"#336699"},"borderWidth":pt(1)});
    let panel = json!({"backgroundColor":{"hex":"#336699"}});
    for (style, shaped) in [(frame, true), (panel, false)] {
        let element = json!({"id":"box","kind":"box","style":style,"placement":place});
        let files = export(&compose(|c| c["header"]["elements"] = json!([element]), true), true);
        let art = text(&files, "art/page-1");
        assert!(art.contains("336699"));
        assert_eq!(text(&files, "/page-0001").contains("data-g"), shaped);
        assert_eq!(art.contains("<use "), !shaped);
    }
}

#[test]
fn the_number_of_threads_leaves_no_trace() {
    let view = compose(|_| (), true);
    postext_engine::set_worker_limit(1);
    let one = export(&view, true);
    postext_engine::set_worker_limit(8);
    assert!(one == export(&view, true));
}

#[test]
fn a_page_drawn_whole_puts_no_letters_in_the_fonts() {
    // The rule goes over the letters, on the only page.
    let files = export(&compose_text(|_| (), true, "قال ~~سليم~~ لعلي\n"), true);
    assert!(text(&files, "art/page-1").contains("<use "));
    assert!(!text(&files, "/page-0001").contains("data-g"));
    assert!(!files.keys().any(|n| n.contains("shapes-")), "{:?}", files.keys());
}

#[test]
fn chinese_in_a_line_from_right_to_left_is_text() {
    let own = |c: &mut Value| c["bodyText"]["fontFamily"] = json!("Amiri, Noto Serif JP");
    let files = export(&compose_text(own, true, "قال سليم 私先生 لعلي\n"), true);
    let (shapes, page) = split(&files);
    assert!(shapes.contains("data-g="));
    assert!(page.contains("class=\"v v") && page.contains(">私先生</span>"), "{page}");
    assert!(!text(&files, "art/page-1").contains("<use "));
}

#[test]
fn a_book_for_kindle_keeps_its_outlines() {
    // That format has no `::before`, and nothing would show the letters.
    let price = json!({"delivery":{"marketplace":"co.uk"}});
    let print = json!({"versions":[{"id":"a","name":"A","binding":"kdp-paperback-cream"}]});
    let other = json!({"versions":[{"id":"a","name":"A","binding":"lulu-paperback"}]});
    for (key, own, kindle) in [
        ("epubGeneration", price, true),
        ("epubGeneration", json!({"images":{"convertWebp":true}}), true),
        ("epubGeneration", json!({"delivery":{"report":false,"warnAboveMb":3},"images":{"optimize":true}}), false),
        ("production", print, true),
        ("production", other, false),
    ] {
        let view = compose_text(
            |c| {
                c["bodyText"]["fontFamily"] = json!("Amiri, Noto Serif JP");
                c[key] = own.clone();
            },
            true,
            "قال سليم 私先生 لعلي\n",
        );
        let out = view.export(Format::EpubFixed).unwrap();
        let files: Files =
            unzip(&out.bytes, 0).unwrap().into_iter().map(|m| (String::from_utf8(m.name).unwrap(), m.data)).collect();
        assert_eq!(files.keys().any(|n| n.contains("shapes-")), !kindle, "{own}");
        assert_eq!(text(&files, "/page-0").contains("data-g"), !kindle);
        assert_eq!(text(&files, "art/page-1").contains("<use "), kindle);
        assert_eq!(out.diagnostics.iter().any(|d| d.code == "epub.lettersInStyles"), !kindle);
        let panels = ExportOptions { kindle_panel_view: true, ..ExportOptions::default() };
        let out = view.export_with(Format::EpubFixed, &panels, &CancellationToken::default(), |_| ()).unwrap();
        assert!(
            !unzip(&out.bytes, 0)
                .unwrap()
                .iter()
                .any(|m| m.name.ends_with(b".ttf") && m.name.windows(7).any(|w| w == b"shapes-"))
        );
        // The letters that are text of the page stay so.
        assert!(text(&files, "/page-0").contains(">私先生</span>"));
    }
}
