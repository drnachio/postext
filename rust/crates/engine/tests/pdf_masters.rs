//! Print masters: PDF files placed as they are in the PDF of the book.
#![cfg(all(feature = "pdf", feature = "raster", feature = "press-profiles"))]

use postext_engine::{CONFIG_VERSION, Engine, Error, Format, OpenOptions, publication::Publication};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fmt::Write, sync::Arc};
#[path = "pdf/streams.rs"]
mod streams;

const FONT: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
const DRAWING: &str =
    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 100"><path fill="#1653b6" d="M0 0h90v90H0z"/></svg>"##;
const INKS: &str = "/ColorSpace << /S [/Separation /Violeta /DeviceCMYK << /FunctionType 2 /Domain [0 1] /N 1 \
    /C0 [0 0 0 0] /C1 [0.5 0.9 0 0] >>] >>";

/// A page that paints `content` with `resources`, and more objects from 5 on.
fn page(content: &str, resources: &str, page: &str, more: &[&str], catalog: &str, trailer: &str) -> Vec<u8> {
    let mut out = String::from("%PDF-1.6\n");
    let mut table = String::from("0000000000 65535 f \n");
    let fixed = [
        format!("<< /Type /Catalog /Pages 2 0 R {catalog} >>"),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R /Resources << {resources} >> {page} >>"
        ),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
    ];
    let all = fixed.iter().map(String::as_str).chain(more.iter().copied());
    let mut count = 1;
    for body in all {
        writeln!(table, "{:010} 00000 n ", out.len()).unwrap();
        write!(out, "{count} 0 obj\n{body}\nendobj\n").unwrap();
        count += 1;
    }
    let start = out.len();
    write!(
        out,
        "xref\n0 {count}\n{table}trailer\n<< /Size {count} /Root 1 0 R {trailer} >>\nstartxref\n{start}\n%%EOF"
    )
    .unwrap();
    out.into_bytes()
}
fn simple(content: &str, resources: &str) -> Vec<u8> {
    page(content, resources, "", &[], "", "")
}

fn book(master: Option<&[u8]>, markdown: &str, config: Value) -> Result<Publication, Error> {
    let manifest = json!({"name":"Masters","id":"masters","version":2,"configVersion":CONFIG_VERSION,"locale":"en",
        "resources":[{"id":"map","kind":"svg","file":"resources/map.svg","pdfFile":"resources/map.pdf",
            "typeId":"figure","width":200,"height":100,"altText":"The bay"},
            {"id":"hours","kind":"table","typeId":"table","table":{"model":{"rows":[
                [{"content":"Site"},{"content":"Bay","image":{"resourceId":"map","width":0.5}}]]}}}],
        "config":config,"chapters":[{"file":"p.md","title":"Test"}]});
    let mut files: BTreeMap<String, Arc<[u8]>> = BTreeMap::from([
        ("preset.json".into(), Arc::from(manifest.to_string().into_bytes())),
        ("p.md".into(), Arc::from(markdown.as_bytes())),
        ("resources/map.svg".into(), Arc::from(DRAWING.as_bytes())),
    ]);
    files.extend(master.map(|m| ("resources/map.pdf".into(), Arc::from(m))));
    let doc = OpenOptions::default().from_provider(Arc::new(files)).unwrap();
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", FONT).unwrap();
    engine.compose(&doc).unwrap().export(Format::Pdf)
}
const FIGURE: &str = "Words.\n\n![Bay](map.svg)\n\n:::pagebreak\n\n![Bay](map.svg)\n";

fn placed(master: &[u8], config: Value) -> (Publication, String, String) {
    let done = book(Some(master), FIGURE, config).unwrap();
    let text = String::from_utf8_lossy(&done.bytes).into_owned();
    let mut content = String::new();
    streams::visit(&done.bytes, |s| {
        content.push_str(s);
        content.push('\n');
    });
    (done, text, content)
}
fn told<'a>(p: &'a Publication, code: &str) -> Vec<&'a str> {
    p.diagnostics.iter().filter(|d| d.code == code).map(|d| d.message.as_str()).collect()
}
fn press(standard: &str) -> Value {
    json!({"print":{"standard":standard}})
}
fn archive(target: &str, conflict: &str) -> Value {
    json!({"pdfGeneration":{"conformance":[target],"archive":{"onConflict":conflict}}})
}

#[test]
fn a_master_is_one_form_in_the_figure_of_the_drawing() {
    let content = "/P <</MCID 0>> BDC /S cs 0.4 scn 0 0 90 90 re f EMC";
    let (p, text, painted) = placed(&simple(content, INKS), json!({}));
    assert!(p.diagnostics.is_empty(), "{:?}", p.diagnostics);
    assert_eq!(text.matches("/Subtype /Form ").count(), 1);
    assert!(text.contains("/BBox [0 0 200 100] /Matrix [ 1 0 0 1 0 0 ]"), "{text}");
    assert!(text.contains("[ /Separation /Violeta /DeviceCMYK <<"));
    assert_eq!(text.matches("/S /Figure ").count(), 2);
    assert_eq!(text.matches("/Alt <FEFF004200610079>").count(), 2);
    // The ink of its author, and none of its structure.
    assert!(painted.contains("/S cs 0.4 scn") && !painted.contains("0.0862745"));
    assert_eq!(painted.matches("/I0 Do").count(), 2);
    assert!(!painted.contains("/P <</MCID 0>>"));
}

#[test]
fn a_turned_page_shows_the_part_that_readers_show() {
    let master = page("0 0 1 rg 20 0 9 9 re f", "", "/CropBox [20 -9 80 100] /Rotate 90", &[], "", "");
    let (_, text, painted) = placed(&master, json!({}));
    assert!(text.contains("/BBox [20 0 80 100] /Matrix [ 0 -1 1 0 0 80 ]"), "{text}");
    // 100 wide and 60 high after the turn, in a place of 2 to 1.
    let line = painted.lines().find(|l| l.contains("/I0 Do")).unwrap();
    let n = line.split(' ').filter_map(|n| n.parse::<f64>().ok()).collect::<Vec<_>>();
    assert!((n[0] * 100. / (-n[3] * 60.) - 2.).abs() < 1e-6, "{line}");
}

#[test]
fn an_offset_master_starts_at_its_visible_origin_in_every_rotation() {
    for (angle, matrix) in
        [(0, "1 0 0 1 -5 -7"), (90, "0 -1 1 0 -7 205"), (180, "-1 0 0 -1 205 107"), (270, "0 1 -1 0 107 -5")]
    {
        let pdf = page("5 7 9 9 re f", "", &format!("/Rotate {angle}"), &[], "", "");
        // Preserve the offsets in the cross-reference table.
        let master = String::from_utf8(pdf).unwrap().replace("[0 0 200 100]", "[5 7 205 107]");
        let (_, text, _) = placed(master.as_bytes(), json!({}));
        assert!(text.contains(&format!("/BBox [5 7 205 107] /Matrix [ {matrix} ]")), "{angle}");
    }
}

#[test]
fn the_drawing_prints_when_the_master_cannot() {
    let secret = page("0 g", "", "", &[], "", "/Encrypt << /Filter /Standard >>");
    let lost = page("0 g", "", "/Contents 9 0 R", &[], "", "");
    // A perfectly readable page can have no Contents key at all.
    let blank = String::from_utf8(simple("0 g", "")).unwrap().replace("/Contents 4 0 R", "               ");
    for (master, why) in [
        (Some(&secret[..]), "it is encrypted"),
        (Some(b"%PDF-1.7 truncated"), "its objects cannot be read"),
        (Some(b"<svg/>"), "it is not a PDF"),
        (Some(&lost), "its page is empty or damaged"),
        (Some(blank.as_bytes()), "its page is empty or damaged"),
        (None, "the file is not in the project"),
    ] {
        let p = book(master, FIGURE, json!({})).unwrap();
        let said = told(&p, "printMasterUnreadable");
        assert_eq!(said.len(), 1, "{why} {:?}", p.diagnostics);
        assert!(said[0].ends_with(why) && said[0].contains("resources/map.svg"), "{said:?}");
        let mut painted = String::new();
        streams::visit(&p.bytes, |s| painted.push_str(s));
        assert!(painted.contains("0.0862745"), "{why}");
    }
}

#[test]
fn a_book_in_one_ink_or_on_few_plates_keeps_its_drawings() {
    let master = simple("0 g 0 0 90 90 re f % master", "");
    let single = json!({"diagramStyle":{"singleInk":true,"inkColor":{"hex":"#295aa3","model":"hex"}}});
    let plates = json!({"print":{"standard":"pdfx4","plates":{"inks":["Black"],"images":["Black"]}}});
    for config in [single, plates] {
        let (p, _, painted) = placed(&master, config);
        assert!(!painted.contains("% master") && told(&p, "printMasterUnreadable").is_empty());
    }
}

#[test]
fn a_press_is_told_what_the_master_brings() {
    let resources = format!(
        "{INKS} /ExtGState << /G << /ca 0.5 >> >> /Font << /F << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> >>"
    );
    let master = simple("1 0 0 rg /G gs 0 0 90 90 re f", &resources);
    let codes = |standard| {
        let (p, text, _) = placed(&master, press(standard));
        assert!(text.contains("/ca 0.5"));
        let codes = p.diagnostics.iter().filter(|d| d.code.starts_with("master"));
        codes.map(|d| (d.code.to_string(), d.message.rsplit(": ").next().unwrap().to_owned())).collect::<Vec<_>>()
    };
    let names = |v: &[(String, String)]| v.iter().map(|c| c.0.clone()).collect::<Vec<_>>();
    let four = codes("pdfx4");
    assert_eq!(names(&four), ["masterFonts", "masterRgb", "masterInks"]);
    assert_eq!((four[0].1.as_str(), four[2].1.as_str()), ("Helvetica", "Violeta"));
    assert_eq!(names(&codes("pdfx1a")), ["masterFonts", "masterRgb", "masterTransparency", "masterInks"]);
    let (p, ..) = placed(&simple("0 0 0 1 k 0 0 9 9 re f", ""), press("pdfx1a"));
    assert!(!p.diagnostics.iter().any(|d| d.code.starts_with("master")), "{:?}", p.diagnostics);
}

#[test]
fn an_archive_mends_a_master_or_takes_the_drawing() {
    let font = simple("BT /F 9 Tf (x) Tj ET", "/Font << /F << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> >>");
    let (p, _, painted) = placed(&font, archive("pdfa-2b", "fix"));
    let said = told(&p, "pdfaPlacedPdf");
    assert!(said[0].contains("font not embedded (Helvetica): its drawing placed instead"), "{said:?}");
    assert!(painted.contains("0.0862745") && !painted.contains("/F 9 Tf"));
    match book(Some(&font), FIGURE, archive("pdfa-2b", "error")) {
        Err(Error::Export(e)) => assert!(e.starts_with("PDF/A-2b: the placed PDF resources/map.pdf holds font"), "{e}"),
        other => panic!("{:?}", other.map(|p| p.diagnostics)),
    }
    let secret = page("0 g", "", "", &[], "", "/Encrypt << >>");
    let (p, ..) = placed(&secret, archive("pdfa-2b", "fix"));
    assert!(told(&p, "pdfaPlacedPdf")[0].contains("holds encryption"));

    // Device RGB gets a profile where the intent is CMYK.
    let red = simple("1 0 0 rg 0 0 90 90 re f", "");
    let mut cmyk = archive("pdfa-2b", "fix");
    cmyk["pdfGeneration"]["forceColorSpace"] = true.into();
    cmyk["pdfGeneration"]["colorSpace"] = "cmyk".into();
    let (p, text, _) = placed(&red, cmyk);
    assert!(text.contains("/DefaultRGB ") && told(&p, "pdfaPlacedPdf")[0].ends_with("fixed in place"));
    let (p, text, _) = placed(&red, archive("pdfa-2b", "fix"));
    assert!(!text.contains("/DefaultRGB ") && told(&p, "pdfaPlacedPdf").is_empty());
    // CMYK has no meaning under an RGB one.
    let (p, ..) = placed(&simple("0 0 0 1 k 0 0 9 9 re f", ""), archive("pdfa-2b", "fix"));
    assert!(told(&p, "pdfaPlacedPdf")[0].contains("DeviceCMYK colour under an RGB output intent"));

    // PDF/A-1 is opaque.
    let faint = simple("/G gs 0 0 90 90 re f", "/ExtGState << /G << /ca 0.5 /BM /Multiply >> >>");
    let (p, text, _) = placed(&faint, archive("pdfa-1b", "fix"));
    assert!(!text.contains("/ca 0.5") && !text.contains("/Multiply") && text.contains("/BM /Normal"));
    assert!(told(&p, "pdfaPlacedPdf")[0].contains("without transparency"));
    assert!(!told(&p, "pdfaTransparency").is_empty());
}

#[test]
fn the_lists_of_a_font_cannot_be_wrong() {
    let more = [
        "<< /Type /Font /Subtype /Type0 /BaseFont /A /Encoding /Identity-H /DescendantFonts [6 0 R] >>",
        "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /A /FontDescriptor << /FontFile2 4 0 R /CIDSet 4 0 R >> >>",
    ];
    let master = page("BT /F 9 Tf <0001> Tj ET", "/Font << /F 5 0 R >>", "", &more, "", "");
    let (_, text, _) = placed(&master, archive("pdfua-1", "fix"));
    assert!(text.contains("/BaseFont /A /FontDescriptor << /FontFile2 ") && !text.contains("/CIDSet"));
    assert!(text.contains("/CIDToGIDMap /Identity"));
}

#[test]
fn layers_stay_as_their_author_left_them() {
    let layers = "/OCProperties << /OCGs [5 0 R 6 0 R] /D << /OFF [6 0 R] >> >>";
    let more = ["<< /Type /OCG /Name (Map) >>", "<< /Type /OCG /Name (Notes) >>"];
    let content = "/OC /A BDC 0 0 9 9 re f EMC /OC /B BDC 9 9 9 9 re f EMC";
    let resources = "/Properties << /A 5 0 R /B 6 0 R >>";
    let master = page(content, resources, "", &more, layers, "");
    let (p, text, painted) = placed(&master, json!({}));
    assert!(painted.contains("/OC /B BDC"));
    let state = text.split("/OCProperties ").nth(1).unwrap();
    let list = |key: &str| state.split(key).nth(1).unwrap().split(']').next().unwrap().matches(" R").count();
    assert_eq!((list("/OCGs ["), list("/ON ["), list("/OFF [")), (2, 1, 1));
    assert!(p.diagnostics.is_empty());
    // PDF 1.4 shows every layer, so it cannot take this file.
    let (p, text, _) = placed(&master, press("pdfx1a"));
    assert!(told(&p, "printMasterUnreadable")[0].contains("hidden layers") && !text.contains("/OCProperties"));
    let open = page(content, resources, "", &more, "/OCProperties << /OCGs [5 0 R 6 0 R] /D << >> >>", "");
    let (_, text, painted) = placed(&open, press("pdfx1a"));
    assert!(painted.contains("9 9 9 9 re f") && !painted.contains("/OC") && !text.contains("/OCG"));
}

#[test]
fn cells_and_running_heads_print_their_masters() {
    let master = simple("0 g 0 0 90 90 re f % master", "");
    let p = book(Some(&master), "::resource{id=\"hours\"}", json!({})).unwrap();
    let mut painted = String::new();
    streams::visit(&p.bytes, |s| painted.push_str(s));
    assert!(painted.contains("% master") && !painted.contains("0.0862745"));
    let head = json!({"header":{"enabled":true,"elements":[{"id":"logo","kind":"image","resourceId":"map",
        "placement":{"size":{"width":80,"height":40}}}]}});
    let p = book(Some(&master), "Words.", head).unwrap();
    let mut painted = String::new();
    streams::visit(&p.bytes, |s| painted.push_str(s));
    assert!(painted.contains("% master") && !painted.contains("0.0862745"));
}

#[test]
fn a_comic_panel_prints_its_master() {
    let master = simple("0 g 0 0 90 90 re f % master", "");
    let p = book(Some(&master), ":::page{split=\"45~55\"}\n::panel{art=map mirror}\n:::", json!({})).unwrap();
    let mut painted = String::new();
    streams::visit(&p.bytes, |s| painted.push_str(s));
    assert!(painted.contains("% master") && !painted.contains("0.0862745"));
}

#[test]
fn the_background_of_a_page_is_its_master() {
    let master = simple("0 g 0 0 90 90 re f % master", "");
    let back = json!({"elements":[{"id":"back","kind":"image","resourceId":"map",
        "placement":{"anchor":{"to":"page","edge":"top-left"},"size":{"width":300,"height":150}}}]});
    let sheet = json!({"pageTemplates":[{"id":"p","area":"trim","decoration":back,"frames":[{"name":"body",
        "x":0,"y":0,"width":300,"height":300}]}]});
    let part = json!({"parts":{"design":back}});
    for (markdown, config) in [
        ("::::page{template=p}\n:::frame{name=body}\nWords.\n:::\n::::", sheet),
        (":::part{number=1 title=\"Water\"}\n:::\n\nWords.", part),
    ] {
        let p = book(Some(&master), markdown, config).unwrap();
        let mut painted = String::new();
        streams::visit(&p.bytes, |s| painted.push_str(s));
        assert!(painted.contains("% master") && !painted.contains("0.0862745"), "{markdown}");
    }
}

#[test]
fn a_figure_can_be_a_pdf_itself() {
    let manifest = |config: Value| {
        // The same file is the master of a drawing as well.
        json!({"name":"Figures","id":"figures","version":2,"configVersion":CONFIG_VERSION,
        "resources":[{"id":"leaf","kind":"bitmap","typeId":"figure","altText":"Leaf",
            "bitmap":{"fileId":"leaf.pdf","format":"pdf","width":200,"height":100}},
            {"id":"map","kind":"svg","file":"map.svg","pdfFile":"leaf.pdf","typeId":"figure","width":200,"height":100},
            {"id":"bare","kind":"svg","typeId":"figure",
                "svg":{"fileId":"bare.svg","pdfFileId":"","width":200,"height":100}}],
        "config":config,"chapters":[{"file":"p.md","title":"Test"}]})
    };
    let export = |bytes: &[u8], text: &str, config: Value| {
        let files: BTreeMap<String, Arc<[u8]>> = BTreeMap::from([
            ("preset.json".into(), Arc::from(manifest(config).to_string().into_bytes())),
            ("p.md".into(), Arc::from(text.as_bytes())),
            ("map.svg".into(), Arc::from(DRAWING.as_bytes())),
            ("bare.svg".into(), Arc::from(DRAWING.as_bytes())),
            ("leaf.pdf".into(), Arc::from(bytes)),
        ]);
        let doc = OpenOptions::default().from_provider(Arc::new(files)).unwrap();
        let mut engine = Engine::new();
        engine.register_font("EB Garamond", FONT).unwrap();
        engine.compose(&doc).unwrap().export(Format::Pdf).unwrap()
    };
    let leaf = "::resource{id=\"leaf\"}";
    let p = export(&simple("0 g 0 0 90 90 re f % leaf", ""), leaf, json!({}));
    let mut painted = String::new();
    streams::visit(&p.bytes, |s| painted.push_str(s));
    assert!(painted.contains("% leaf"));
    assert_eq!(told(&export(b"%PDF-1.7 damaged", leaf, json!({})), "missingImage").len(), 1);
    // A master that the archive refuses is still the figure.
    let press = simple("0 0 0 1 k 0 0 90 90 re f % leaf", "");
    let p = export(&press, &format!("::resource{{id=\"map\"}}\n\n{leaf}"), archive("pdfa-2b", "fix"));
    let mut painted = String::new();
    streams::visit(&p.bytes, |s| painted.push_str(s));
    assert!(painted.contains("% leaf") && painted.contains("0.0862745"));
    let said = told(&p, "pdfaPlacedPdf");
    assert!(said.len() == 2 && said[1].contains("placed as it is"), "{said:?}");
    // An empty name is no master.
    let p = export(b"", "::resource{id=\"bare\"}", json!({}));
    assert!(told(&p, "printMasterUnreadable").is_empty());
}
