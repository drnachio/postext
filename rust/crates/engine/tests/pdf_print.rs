//! Pictures, plates and special inks of a print PDF.
#![cfg(all(feature = "pdf", feature = "raster", feature = "press-profiles"))]

use postext_engine::{CONFIG_VERSION, CancellationToken, Engine, ExportOptions, Format, OpenOptions, color};
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::Arc};
#[path = "pdf/streams.rs"]
mod streams;

const FONT: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend((data.len() as u32).to_be_bytes());
    let body = [&kind[..], data].concat();
    out.extend_from_slice(&body);
    out.extend(postext_compress::crc32(&body).to_be_bytes());
}
/// A PNG of one row. `kind` is its colour type: 0 gray, 2 RGB, 6 RGBA.
fn png(kind: u8, row: &[u8], icc: Option<&[u8]>) -> Vec<u8> {
    let channels = [1, 0, 3, 0, 2, 0, 4][usize::from(kind)];
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let width = (row.len() / channels) as u32;
    chunk(&mut out, b"IHDR", &[&width.to_be_bytes()[..], &[0, 0, 0, 1, 8, kind, 0, 0, 0]].concat());
    if let Some(icc) = icc {
        chunk(&mut out, b"iCCP", &[&b"p\0\0"[..], &postext_compress::zlib(icc, 6)].concat());
    }
    chunk(&mut out, b"IDAT", &postext_compress::zlib(&[&[0], row].concat(), 6));
    chunk(&mut out, b"IEND", &[]);
    out
}
/// The markers of a JPEG with no real scan. The writer keeps it unread.
fn jpeg(channels: u8, icc: Option<&[u8]>) -> Vec<u8> {
    let mut out = vec![0xff, 0xd8];
    let mut segment = |tag: u8, data: &[u8]| {
        out.extend([0xff, tag]);
        out.extend((data.len() as u16 + 2).to_be_bytes());
        out.extend_from_slice(data);
    };
    segment(0xee, b"Adobe\0\x64\0\0\0\0\0");
    for (i, part) in icc.unwrap_or(&[]).chunks(60_000).enumerate() {
        let count = icc.unwrap().len().div_ceil(60_000) as u8;
        segment(0xe2, &[&b"ICC_PROFILE\0"[..], &[i as u8 + 1, count], part].concat());
    }
    let planes: Vec<u8> = (1..=channels).flat_map(|i| [i, 0x11, 0]).collect();
    segment(0xc0, &[&[8, 0, 8, 0, 8, channels][..], &planes].concat());
    segment(0xda, &[0; 4]);
    out.extend([0xff, 0xd9]);
    out
}
/// A matrix profile with wide primaries and a gamma of 1.8.
fn wide() -> Vec<u8> {
    let fixed = |v: [f64; 3]| v.map(|n| ((n * 65536.).round() as i32).to_be_bytes()).concat();
    let xyz = |v| [&b"XYZ \0\0\0\0"[..], &fixed(v)].concat();
    let curve = b"curv\0\0\0\0\0\0\0\x01\x01\xcd\0\0".to_vec();
    let tags = [
        (b"wtpt", xyz([0.9642, 1., 0.8249])),
        (b"rXYZ", xyz([0.7977, 0.2880, 0.])),
        (b"gXYZ", xyz([0.1352, 0.7119, 0.])),
        (b"bXYZ", xyz([0.0313, 0.0001, 0.8249])),
        (b"rTRC", curve.clone()),
        (b"gTRC", curve.clone()),
        (b"bTRC", curve),
    ];
    let (mut table, mut data) = (vec![], vec![]);
    let start = 132 + tags.len() * 12;
    for (name, body) in &tags {
        table.extend_from_slice(*name);
        table.extend(((start + data.len()) as u32).to_be_bytes());
        table.extend((body.len() as u32).to_be_bytes());
        data.extend_from_slice(body);
    }
    let mut out = vec![0; 128];
    out[..4].copy_from_slice(&((start + data.len()) as u32).to_be_bytes());
    out[8..10].copy_from_slice(&[2, 0x10]);
    out[12..24].copy_from_slice(b"mntrRGB XYZ ");
    out[36..40].copy_from_slice(b"acsp");
    [out, (tags.len() as u32).to_be_bytes().to_vec(), table, data].concat()
}

struct Printed {
    bytes: Vec<u8>,
    codes: Vec<String>,
}
impl Printed {
    fn content(&self) -> String {
        let mut text = String::new();
        streams::visit(&self.bytes, |s| {
            if s.contains(" cm\n") {
                text.push_str(s)
            }
        });
        text
    }
    /// The colour space and the samples of the first picture.
    fn picture(&self) -> (String, Vec<u8>) {
        let find = |b: &[u8], what: &[u8]| b.windows(what.len()).position(|w| w == what);
        // A mask comes before its picture.
        let mut rest = &self.bytes[..];
        let mut last = None;
        while let Some(at) = find(rest, b"/Subtype /Image ") {
            rest = &rest[at..];
            let end = find(rest, b">>\nstream\n").unwrap();
            let head = String::from_utf8_lossy(&rest[..end]).into_owned();
            let length: usize = head.rsplit_once("/Length ").unwrap().1.trim().parse().unwrap();
            let mut data = rest[end + 10..end + 10 + length].to_vec();
            if head.contains("/FlateDecode") {
                data = postext_compress::unzlib(&data, 1 << 20).unwrap();
            }
            last = Some((self.space(head.split_once("/ColorSpace ").unwrap().1), data));
            if head.contains("/SMask") {
                break;
            }
            rest = &rest[end..];
        }
        last.expect("a picture")
    }
    /// A colour space, followed through its reference.
    fn space(&self, text: &str) -> String {
        let text = text.split(" /Length ").next().unwrap().trim_end_matches(" /Filter /FlateDecode").trim();
        if text.starts_with('/') || text.starts_with('[') {
            return text.into();
        }
        let id = text.split(' ').next().unwrap();
        let all = String::from_utf8_lossy(&self.bytes);
        let body = all.split_once(&format!("\n{id} 0 obj\n")).unwrap().1;
        body.lines().next().unwrap().into()
    }
}

struct Job {
    print: Value,
    config: Value,
    markdown: &'static str,
    resource: Value,
    files: Vec<(&'static str, Vec<u8>)>,
}
impl Job {
    fn new(print: Value) -> Self {
        Self { print, config: json!({}), markdown: "![Picture](pic.png)", resource: json!({}), files: vec![] }
    }
    fn picture(print: Value, bytes: Vec<u8>) -> (String, Vec<u8>) {
        Self::new(print).with("pic.png", bytes).run().picture()
    }
    fn with(mut self, name: &'static str, bytes: Vec<u8>) -> Self {
        self.files.push((name, bytes));
        self
    }
    fn run(self) -> Printed {
        let mut resource =
            json!({"id":"pic","kind":"bitmap","file":"pic.png","typeId":"figure","width":80,"height":40});
        for (k, v) in self.resource.as_object().unwrap() {
            resource[k] = v.clone();
        }
        let mut config = self.config;
        config["print"] = self.print;
        let manifest = json!({"name":"Print","id":"print","version":2,"configVersion":CONFIG_VERSION,
            "resources":[resource],"config":config,"chapters":[{"file":"p.md","title":"Test"}]});
        let mut files: BTreeMap<String, Arc<[u8]>> = BTreeMap::from([
            ("preset.json".into(), Arc::from(manifest.to_string().into_bytes())),
            ("p.md".into(), Arc::from(self.markdown.as_bytes())),
            ("pic.png".into(), Arc::from(png(2, &[180, 120, 60], None))),
        ]);
        files.extend(self.files.into_iter().map(|(n, b)| (n.to_string(), b.into())));
        let doc = OpenOptions::default().from_provider(Arc::new(files)).unwrap();
        let mut engine = Engine::new();
        engine.register_font("EB Garamond", FONT).unwrap();
        let view = engine.compose(&doc).unwrap();
        let mut options = ExportOptions::default();
        options.pdf.accessible = Some(false);
        let out = view.export_with(Format::Pdf, &options, &CancellationToken::new(), |_| {}).unwrap();
        Printed { bytes: out.bytes, codes: out.diagnostics.iter().map(|d| d.code.to_string()).collect() }
    }
}

const RED: [u8; 6] = [200, 30, 30, 255, 255, 255];

#[test]
fn a_picture_is_read_through_its_profile_when_the_job_says_so() {
    let x4 = |colors: Value| json!({"standard":"pdfx4","imageColor":colors});
    let (space, plain) = Job::picture(x4(json!({})), png(2, &RED, None));
    assert_eq!((&*space, &plain[..]), ("/DeviceCMYK", &[1, 244, 227, 40, 0, 0, 0, 0][..]));
    let icc = wide();
    let ignored = Job::picture(x4(json!({})), png(2, &RED, Some(&icc))).1;
    assert_eq!(ignored, plain);
    let used = Job::picture(x4(json!({"embeddedProfile":"use"})), png(2, &RED, Some(&icc))).1;
    assert_ne!(used, plain);
    let assigned = json!({"assignedRgbProfile":{"name":"Wide","fileId":"wide.icc"}});
    let job = Job::new(x4(assigned.clone())).with("pic.png", png(2, &RED, None)).with("wide.icc", icc.clone());
    assert_eq!(job.run().picture().1, used);
    // What the picture says for itself wins.
    let mut job = Job::new(x4(json!({"embeddedProfile":"use"}))).with("pic.png", png(2, &RED, Some(&icc)));
    job.resource = json!({"printColor":{"embeddedProfile":"ignore"}});
    assert_eq!(job.run().picture().1, plain);
    let lost = Job::new(x4(assigned)).with("pic.png", png(2, &RED, None)).run();
    assert!(lost.picture().1 == plain && lost.codes.contains(&"imageProfileUnavailable".into()));
}

#[test]
fn pictures_left_for_the_printer_say_what_their_values_mean() {
    let keep =
        |standard: &str| json!({"standard":standard,"convertImages":false,"imageColor":{"embeddedProfile":"use"}});
    let icc = wide();
    for file in [png(2, &RED, Some(&icc)), png(2, &RED, None)] {
        let (space, data) = Job::picture(keep("pdfx4"), file);
        assert!(space.starts_with("[/ICCBased "), "{space}");
        // The rows of the PNG, with their filters.
        assert_eq!(data, [&[0][..], &RED].concat());
    }
    let (space, data) = Job::picture(keep("pdfx4"), png(6, &[200, 30, 30, 128], None));
    assert!(space.starts_with("[/ICCBased ") && data == [200, 30, 30]);
    assert_eq!(Job::picture(keep("pdfx4"), png(0, &[0, 128, 255], None)).0, "/DeviceGray");
    // PDF/X-1a takes neither RGB nor a profile.
    assert_eq!(Job::picture(keep("pdfx1a"), png(2, &RED, None)).0, "/DeviceCMYK");
}

#[test]
fn gray_and_separated_files_keep_their_values() {
    let x4 = json!({"standard":"pdfx4"});
    for (channels, device) in [(1, "/DeviceGray"), (4, "/DeviceCMYK /Decode [1 0 1 0 1 0 1 0]")] {
        let file = jpeg(channels, None);
        assert_eq!(Job::picture(x4.clone(), file.clone()), (device.into(), file));
    }
    let gain = |g: Value| {
        Job::picture(json!({"standard":"pdfx4","imageColor":{"grayDotGain":g}}), png(0, &[0, 128, 255], None))
    };
    assert_eq!(gain(json!("profile")), ("/DeviceGray".into(), vec![0, 115, 255]));
    assert_eq!(gain(json!(15)).1, [0, 84, 255]);
    assert_eq!(gain(json!("none")), ("/DeviceGray".into(), vec![0, 128, 255]));

    // Ink for another press, which only the printer can convert.
    let other = color::PressProfile::find("gracol2006").unwrap().load().unwrap();
    let file = jpeg(4, Some(other.bytes()));
    let foreign = |standard: &str, convert: &str| {
        let print = json!({"standard":standard,"imageColor":{"embeddedProfile":"use","cmykProfile":convert}});
        Job::picture(print, file.clone()).0
    };
    assert!(foreign("pdfx4", "convert").starts_with('[') || foreign("pdfx4", "convert").contains(" 0 R"));
    assert!(foreign("pdfx4", "keep").starts_with("/DeviceCMYK"));
    assert!(foreign("pdfx1a", "convert").starts_with("/DeviceCMYK"));
}

#[test]
fn the_original_is_printed_in_place_of_its_preview() {
    let tiff = include_bytes!("../../../../packages/postext/src/__tests__/raster/fixtures/cmyk.tif");
    let job = |bytes: &[u8]| {
        let mut job = Job::new(json!({"standard":"pdfx4"})).with("scan.tif", bytes.to_vec());
        job.resource = json!({"printFile":"scan.tif"});
        job.run()
    };
    let (space, data) = job(tiff).picture();
    assert_eq!((&*space, data.len(), &data[..4]), ("/DeviceCMYK", 800, &[0, 0, 40, 200][..]));
    let broken = job(&tiff[..tiff.len() / 2]);
    assert!(broken.codes.contains(&"pictureOriginalUnreadable".into()));
    assert_eq!(broken.picture().1.len(), 4);
    // The screen PDF shows it too.
    let mut screen = Job::new(json!({})).with("scan.tif", tiff.to_vec());
    screen.resource = json!({"printFile":"scan.tif"});
    let (space, data) = screen.run().picture();
    assert_eq!((&*space, data.len()), ("/DeviceRGB", 600));
}

fn blue() -> Value {
    json!({"hex":"#0033a0","model":"spot","spot":{"name":"PANTONE 286 C","tint":100,"cmyk":{"c":100,"m":66,"y":0,"k":2}}})
}
fn band(id: &str, edge: &str, fill: &Value, width: u32) -> Value {
    json!({"kind":"box","id":id,"backgroundColor":fill,"style":{"backgroundColor":fill},
        "placement":{"anchor":{"to":"container","edge":edge},
            "size":{"width":{"value":width,"unit":"pt"},"height":{"value":60,"unit":"pt"}}}})
}

/// The process colours that the marks of a page take.
fn process(content: &str) -> Vec<[f64; 4]> {
    let mut all = vec![];
    for line in content.lines() {
        let words: Vec<_> = line.split(' ').collect();
        if let [c, m, y, k, "k" | "K"] = words[..] {
            all.push([c, m, y, k].map(|v| v.parse().unwrap()));
        }
    }
    all
}

#[test]
fn a_job_of_two_inks_prints_on_two_plates() {
    let job = |plates: Value| {
        let mut job = Job::new(json!({"standard":"pdfx4","plates":plates})).with("pic.png", png(2, &RED, None));
        let navy = json!({"hex":"#0d1a4d","model":"hex"});
        job.config =
            json!({"header":{"elements":[band("a", "top-left", &navy, 90), band("b", "top-right", &blue(), 40)]}});
        job.markdown = "Text\n\n![Picture](pic.png)";
        job.run()
    };
    let two = json!(["Black", "PANTONE 286 C"]);
    let mono = job(json!({"inks":two}));
    let content = mono.content();
    let ink = process(&content);
    assert!(!ink.is_empty() && ink.iter().all(|c| c[..3] == [0.; 3]), "{ink:?}");
    let text = String::from_utf8_lossy(&mono.bytes).into_owned();
    assert!(text.contains("[/DeviceN [/Black /PANTONE#20286#20C] /DeviceCMYK "));
    assert!(text.contains("[/Separation /PANTONE#20286#20C /DeviceCMYK "));
    assert!(!content.contains("/S0 cs") && content.contains(" cs 1 scn"));
    let (space, data) = mono.picture();
    assert!(space.starts_with("[/Separation /Black "), "{space}");
    assert_eq!(data, [145, 0]);
    let (space, data) = job(json!({"inks":two,"images":two})).picture();
    assert!(space.starts_with("[/DeviceN ") && data == [75, 124, 0, 0], "{space} {data:?}");
    let (_, data) =
        job(json!({"inks":two,"images":["PANTONE 286 C"],"curves":{"PANTONE 286 C":[[0,0],[100,50]]}})).picture();
    assert!(data[0] > 60 && data[0] < 90 && data[1] == 0);
    // Without plates the ink keeps its own, beside the four.
    let plain = job(json!({}));
    assert!(plain.content().contains("/S0 cs 1 scn") && !String::from_utf8_lossy(&plain.bytes).contains("/DeviceN"));
    assert!(process(&plain.content()).iter().any(|c| c[0] > 0.5));
}

fn special(kind: &str) -> Value {
    let (hex, y) = if kind == "white" { ("#fdfdfd", 0) } else { ("#f4f4ee", 10) };
    json!({"hex":hex,"model":"spot","spot":{"name":kind,"cmyk":{"c":0,"m":0,"y":y,"k":0},"finish":{"kind":kind}}})
}
fn layered(print: Value) -> Job {
    let mut job = Job::new(print);
    let red = json!({"hex":"#c8102e","model":"cmyk","cmyk":{"c":0,"m":100,"y":80,"k":5}});
    let photo = json!({"kind":"image","id":"photo","resourceId":"pic","placement":{"anchor":{"to":"container","edge":"top-left"},
        "size":{"width":{"value":120,"unit":"pt"},"height":{"value":60,"unit":"pt"}}}});
    job.config = json!({"header":{"elements":[band("under", "top-left", &special("white"), 60), photo,
        band("gloss", "top-right", &special("varnish"), 60), band("over", "top-right", &red, 60)]}});
    job.markdown = "Text";
    job
}

#[test]
fn white_and_varnish_are_laid_under_and_over_the_page() {
    let printed = layered(json!({"standard":"pdfx4"})).run();
    let content = printed.content();
    let (first, again) = content.split_once("/Artifact BMC\n").expect("a second drawing");
    let fills = |s: &str, n: usize| s.matches(&format!("/S{n} cs 1 scn")).count();
    assert_eq!([fills(first, 0), fills(first, 1), fills(again, 0), fills(again, 1)], [1; 4]);
    assert!(first.contains(" Do") && !again.contains(" Do") && process(again).is_empty());

    // A job that does not print them leaves them out.
    let job = layered(json!({"standard":"pdfx4","plates":{"inks":["Black"]}})).run();
    assert!(!job.content().contains(" scn") && !job.content().contains("/Artifact BMC"));
    assert_eq!(job.codes.iter().filter(|c| *c == "finishInkDropped").count(), 2);

    // On a screen a varnish has no colour.
    let screen = layered(json!({})).run().content();
    let fill = |hex: u32| {
        let c = postext_engine::Color::rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8);
        let [r, g, b] = c.channels();
        screen.contains(&format!("{r} {g} {b} rg"))
    };
    assert!(fill(0xfdfdfd) && !fill(0xf4f4ee));
}

#[test]
fn gray_pngs_print_their_source_values_only_on_black_without_compensation() {
    for standard in ["pdfx1a", "pdfx4"] {
        for gain in [json!({}), json!({"grayDotGain":"none"})] {
            let config = json!({"standard":standard,"imageColor":gain});
            let (space, bytes) = Job::picture(config.clone(), png(0, &[0, 128, 255], None));
            assert_eq!(space, "/DeviceGray");
            assert_eq!(bytes, [0, 128, 255]);
            // RGB stays RGB for separation, even if the pixels are neutral.
            let (space, _) = Job::picture(config, png(2, &[0, 0, 0, 128, 128, 128, 255, 255, 255], None));
            assert_eq!(space, "/DeviceCMYK");
        }
    }
    let print = json!({"standard":"pdfx4"});
    let file = Job::new(print).with("pic.png", png(4, &[0, 255, 128, 192, 255, 32], None)).run();
    let (space, pixels) = file.picture();
    assert!(space.starts_with("/DeviceGray") && file.bytes.windows(7).any(|s| s == b"/SMask "));
    assert_eq!(pixels, [0, 128, 255]);
}

#[test]
fn a_large_dot_gain_preserves_solid_black_and_paper() {
    let source = (0..=255).collect::<Vec<_>>();
    for gain in [0., 15., 25., 25.5, 30., 40., 49.9, 50.] {
        let config = json!({"standard":"pdfx4","imageColor":{"grayDotGain":gain}});
        let (space, values) = Job::picture(config, png(0, &source, None));
        assert_eq!(space, "/DeviceGray");
        assert_eq!((values[0], values[255]), (0, 255), "{gain}");
        assert!(values.windows(2).all(|p| p[0] <= p[1]), "{gain}");
        if gain == 30. {
            assert_eq!(values[128], 127);
        }
    }
}
