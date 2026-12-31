use postext_engine::{
    CancellationToken, Chapter, Color, Command, Document, Engine, Error, OpenOptions, Owner, PreflightOptions,
    Snapshot, Stage,
    color::{ColorSpace, PrintPolicy, Separation, ink_name_problem, printable_ink_name, srgb_profile_bytes},
    media::ImageInfo,
    preflight::{Check, Level},
};
use serde_json::{Value, json};
use std::{cell::Cell, collections::BTreeMap, sync::Arc};
const ROMAN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
fn engine() -> Engine {
    let mut e = Engine::new();
    e.register_font("EB Garamond", ROMAN).unwrap();
    e
}
fn view(text: &str, mut config: Value) -> Snapshot {
    config["footer"] = json!({"elements":[]});
    config["header"] = json!({"elements":[]});
    engine()
        .compose(&Document::book("Checking", "en", vec![Chapter::new("x.md", "Chapter", text)], config).unwrap())
        .unwrap()
}
fn picture(data: Option<&[u8]>, disabled: bool) -> Snapshot {
    let preset = json!({"name":"Album","id":"a","version":2,"configVersion":postext_engine::CONFIG_VERSION,"locale":"en",
        "config":{"print":{"standard":"pdfx1a","preflight":{"enabled":!disabled}},"layout":{"layoutType":"single"},"footer":{"elements":[]}},
        "chapters":[{"file":"x.md","title":"Art"}],
        "resources":[{"id":"pic","kind":"bitmap","typeId":"figure",
            "crop":{"x":0.25,"y":0.25,"width":0.5,"height":0.5},"placement":{"position":"here","align":"right"},
            "bitmap":{"fileId":"art.png","width":600,"height":400,"resolution":150,"format":"png"}}]});
    let mut files = BTreeMap::<String, Arc<[u8]>>::new();
    files.insert("preset.json".into(), serde_json::to_vec(&preset).unwrap().into());
    files.insert("x.md".into(), Arc::from(&b"::resource{id=\"pic\"}\n\n::resource{id=\"pic\"}"[..]));
    if let Some(data) = data {
        files.insert("art.png".into(), Arc::from(data));
    }
    let d = OpenOptions::default().from_provider(Arc::new(files)).unwrap();
    assert_eq!(d.resource("pic").unwrap().file(), Some("art.png"));
    engine().compose(&d).unwrap()
}
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} != {b}")
}
#[test]
fn preflight_tracks_physical_geometry_and_unmodified_offsets() {
    let text = "Árbol and **bold**.\n\n:::pagebreak\n\nLast.";
    let s = view(
        text,
        json!({"layout":{"layoutType":"single"},"bodyText":{"color":{"hex":"#101010","model":"cmyk","cmyk":{"c":85,"m":95,"y":80,"k":100}}},
      "page":{"margins":{"top":{"value":2,"unit":"mm"}}},"print":{"standard":"pdfx4","preflight":{"minOfficeMargin":{"value":8,"unit":"mm"}}}}),
    );
    let report = s
        .preflight_with(&PreflightOptions { page_offset: 9, ..Default::default() }, &CancellationToken::new(), |_| {})
        .unwrap();
    let codes: Vec<_> = report.issues.iter().map(|i| (i.page, i.kind())).collect();
    assert_eq!(
        codes,
        [
            (9, "inkLimit"),
            (9, "smallProcessText"),
            (9, "safeZone"),
            (10, "smallProcessText"),
            (10, "safeZone"),
            (9, "officeMargin"),
            (10, "officeMargin")
        ]
    );
    let issue = &report.issues[1];
    let source = issue.source.unwrap();
    assert_eq!(&text[source.bytes()], "Árbol and **bold**.");
    assert_eq!(issue.to_value()["sourceEnd"], "Árbol and **bold**.".encode_utf16().count());
    assert_eq!(issue.rect, Some(s.page(0).unwrap().fragments[0].lines[0].bounds));
    assert!(matches!(issue.check, Check::SmallProcessText { inks: 4, .. }));
    assert!(matches!(&report.issues[2].check, Check::SafeZone { distance: 2., minimum: 5., .. }));
    assert!(!report.has_critical());
}
#[test]
fn repeated_placements_use_file_pixels_crops_and_one_probe() {
    let s = picture(None, false);
    let count = Cell::new(0);
    let probe = |file: &str| {
        assert_eq!(file, "art.png");
        count.set(count.get() + 1);
        Some(ImageInfo { pixels: Some((300, 200)), space: Some(ColorSpace::Rgb), ..Default::default() })
    };
    let report = s
        .preflight_with(
            &PreflightOptions { image: Some(&probe), ..Default::default() },
            &CancellationToken::new(),
            |_| {},
        )
        .unwrap();
    assert_eq!(count.get(), 1);
    assert_eq!(report.images.len(), 2);
    assert_eq!(
        report.issues.iter().map(|i| i.kind()).collect::<Vec<_>>(),
        ["declaredPixelsMismatch", "lowImageResolution", "rgbImage", "lowImageResolution", "rgbImage"]
    );
    assert_eq!(report.issues[1].severity, Level::Critical);
    assert!(report.has_critical());
    let p = s.page(0).unwrap();
    for img in p.images() {
        near(img.bounds.width, 600.);
        near(img.bounds.height, 400.);
        near(img.bounds.right(), p.content.right());
        near(img.destination().width, 1200.);
        near(img.destination().height, 800.);
        near(img.destination().x, img.bounds.x - 300.);
    }
    assert!(p.fragments[0].lines[0].text().starts_with("Figure"));
    assert_eq!(
        s.display_list(0)
            .unwrap()
            .commands
            .iter()
            .filter(|cmd| matches!(cmd,Command::Push(g)if matches!(g.owner,Owner::ImageCrop)&&g.clip.is_some()))
            .count(),
        2
    );
    near(report.images[0].ppi, 75.);
    let missing = s.preflight().unwrap();
    assert_eq!(missing.diagnostics.len(), 1);
    near(missing.images[0].ppi, 150.);
}
#[test]
fn file_headers_do_not_need_a_raster_backend() {
    let png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x01\x2c\0\0\0\xc8\x08\x02";
    for i in 0..png.len() {
        assert!(ImageInfo::read(&png[..i]).is_none())
    }
    assert_eq!(ImageInfo::read(png).unwrap().pixels, Some((300, 200)));
    let report = picture(Some(png), true).preflight().unwrap();
    assert!(report.issues.is_empty());
    assert!(report.diagnostics.is_empty());
    near(report.images[1].ppi, 75.);
    let gif = b"GIF89a\x13\0\x21\0";
    assert_eq!(ImageInfo::read(gif).unwrap().pixels, Some((19, 33)));
    let webp = b"RIFF\x1e\0\0\0WEBPVP8X\x0a\0\0\0\0\0\0\0\x13\0\0\x21\0\0";
    assert_eq!(ImageInfo::read(webp).unwrap().pixels, Some((20, 34)));
    for b in 0..=255u8 {
        let mut bytes = [0xff; 23];
        bytes[1] = 0xd8;
        bytes[3] = b;
        bytes[4] = 0;
        bytes[5] = b;
        for split in 0..=bytes.len() {
            let _ = ImageInfo::read(&bytes[..split]);
        }
    }
}
#[test]
fn embedded_jpeg_profile_reassembles_out_of_order_chunks() {
    let bytes = srgb_profile_bytes();
    let mut jpeg = vec![0xff, 0xd8];
    let split = bytes.len() / 2;
    for (index, data) in [(2, &bytes[split..]), (1, &bytes[..split])] {
        jpeg.extend([255, 226]);
        jpeg.extend(((data.len() + 16) as u16).to_be_bytes());
        jpeg.extend(b"ICC_PROFILE\0");
        jpeg.extend([index, 2]);
        jpeg.extend(data);
    }
    jpeg.extend([255, 192, 0, 17, 8, 0, 120, 1, 1, 3, 1, 17, 0, 2, 17, 0, 3, 17, 0, 255, 218]);
    let info = ImageInfo::read(&jpeg).unwrap();
    assert_eq!(info.pixels, Some((257, 120)));
    assert_eq!(info.space, Some(ColorSpace::Rgb));
    assert_eq!(&**info.profile.unwrap().bytes(), bytes);
    jpeg[18] = 1;
    assert!(ImageInfo::read(&jpeg).unwrap().profile.is_none());
}
#[test]
fn ink_policy_preserves_aliases_finishes_and_tints() {
    let swatch = Color::rgb(20, 30, 40);
    let mut settings = json!({"print":{"inks":[{"name":"Silver","pdfName":"Silver Metal","aliases":["custom"],"finish":{"kind":"metallic"}}]},
        "bodyText":{"color":{"hex":swatch.hex(),"model":"spot","spot":{"name":"CUSTOM","tint":25,"cmyk":{"k":70}}}}});
    let print = PrintPolicy::resolve(&settings, 300.);
    let Some(Separation::Spot(s)) = print.authored(swatch) else { panic!() };
    assert_eq!(s.name, "Silver Metal");
    assert_eq!(s.finish, Some(("metallic", Some("satin"))));
    near(s.process()[3], 0.175);
    settings["print"]["inks"][0]["output"] = "process".into();
    let policy = PrintPolicy::resolve(&settings, 300.);
    assert_eq!(policy.authored(swatch), Some(&Separation::Process([0., 0., 0., 0.175])));
    assert_eq!(printable_ink_name("Black"), "Black ink");
    assert_eq!(ink_name_problem("None"), Some("reserved"));
    for len in 1..160 {
        let s = "銀".repeat(len);
        let label = printable_ink_name(&s);
        assert!(label.len() <= 127);
        assert_eq!(ink_name_problem(&label), None);
        assert_eq!(label, printable_ink_name(&label))
    }
}
#[test]
fn critical_white_and_extra_painted_checks_are_independent() {
    let s = view(
        "Text",
        json!({"print":{"standard":"pdfx4"},"bodyText":{"color":{"model":"hex","hex":"#ffffff","overprint":true}}}),
    );
    let report = s.preflight().unwrap();
    assert!(report.has_critical());
    assert_eq!(report.issues[0].kind(), "overprintWhite");
    let s =
        view("A **word**.", json!({"layout":{"columnRule":{"enabled":true,"lineWidth":{"value":0.1,"unit":"pt"}}}}));
    assert!(s.preflight().unwrap().issues.is_empty());
    let opts = PreflightOptions { painted_colors: true, all_rules: true, ..Default::default() };
    let report = s.preflight_with(&opts, &CancellationToken::new(), |_| {}).unwrap();
    assert_eq!(report.issues.iter().map(|i| i.kind()).collect::<Vec<_>>(), ["smallProcessText", "thinRule"]);
}
#[test]
fn cancellation_does_not_change_the_retained_snapshot() {
    let s = view("First.\n\n:::pagebreak\n\nSecond.", json!({}));
    let cancel = CancellationToken::new();
    let rev = s.revision();
    let r = s.preflight_with(&PreflightOptions::default(), &cancel, |p| {
        if p.stage == Stage::Preflight && p.completed == 1 {
            cancel.cancel()
        }
    });
    assert_eq!(r, Err(Error::Cancelled));
    assert_eq!(s.revision(), rev);
    assert_eq!(s.preflight().unwrap(), s.preflight().unwrap());
}

#[test]
fn print_checks_measure_previews_but_inspect_the_placed_originals_and_spot_inks() {
    let preview = include_bytes!("../../../../packages/postext/src/__tests__/raster/fixtures/src.png");
    let press = include_bytes!("../../../../packages/postext/src/__tests__/raster/fixtures/cmyk.tif");
    let rgb = include_bytes!("../../../../packages/postext/src/__tests__/raster/fixtures/rgb.psd");
    let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
        <rect width="100" height="100" fill="#ac3434" data-spot="Press red"/>
        <path d="M0 0H10V10Z" fill="#400 icc-named-color(P, 'Red, deep', 25%)"/>
        </svg>"##;
    let manifest = json!({"name":"Album","id":"a","version":2,"configVersion":postext_engine::CONFIG_VERSION,"locale":"en",
        "config":{"print":{"standard":"pdfx4"},"layout":{"layoutType":"single"},"footer":{"elements":[]}},
        "chapters":[{"file":"one.md","title":"Art"}],
        "resources":[{"id":"photo","typeId":"figure","kind":"bitmap","placement":{"position":"here"},
                  "bitmap":{"fileId":"preview.png","printFileId":"print","width":900,"height":450,"format":"png"}},
             {"id":"logo","typeId":"figure","kind":"svg","placement":{"position":"here"},
                  "svg":{"fileId":"logo.svg","width":100,"height":100}},
             {"id":"unplaced","typeId":"figure","kind":"svg","svg":{"fileId":"other.svg","width":100,"height":100}}]});
    let text = "::resource{id=\"photo\"}\n\n::resource{id=\"logo\"}\n\n::resource{id=\"logo\"}";
    let cancel = CancellationToken::new();
    for (original, expect_rgb) in [(&press[..], false), (&rgb[..], true)] {
        let files = [
            ("preview.png".into(), Arc::from(&preview[..])),
            ("print".into(), Arc::from(original)),
            ("logo.svg".into(), Arc::from(&svg[..])),
            ("other.svg".into(), Arc::from(&b"<svg data-spot='unused'/>"[..])),
        ]
        .into();
        let d = OpenOptions::default()
            .from_parts(manifest.clone(), vec![Chapter::new("one.md", "Art", text)], files)
            .unwrap();
        let v = engine().compose(&d).unwrap();
        let typed = v.preflight().unwrap().issues.iter().map(|i| i.to_value()).collect::<Vec<_>>();
        let printed = v.tree_preflight(&Default::default(), false, &cancel).unwrap();
        for issues in [typed, printed] {
            let at = |kind: &str| issues.iter().filter(|v| v["kind"] == kind).collect::<Vec<_>>();
            assert_eq!(at("rgbImage").len(), usize::from(expect_rgb), "{issues:?}");
            let size = at("declaredPixelsMismatch")[0];
            let (w, h) = ImageInfo::read(preview).unwrap().pixels.unwrap();
            assert_eq!(size["actual"], json!({"width":w,"height":h}));
            let inks = at("spotInks");
            assert_eq!(inks.len(), 1, "{issues:?}");
            assert_eq!(inks[0]["inks"], json!(["Press red", "Red, deep"]));
            let undefined = at("spotInkUndefined");
            assert_eq!(undefined.len(), 2);
            assert!(undefined.iter().all(|v| v["resourceId"] == "logo" && v["fileId"] == "logo.svg"));
        }
        let count = Cell::new(0);
        let probe = |id: &str| {
            assert_eq!(id, "logo.svg");
            count.set(count.get() + 1);
            vec!["Host".to_string()]
        };
        let opts = PreflightOptions { svg_inks: Some(&probe), read_files: false, ..Default::default() };
        let findings = v.tree_preflight(&opts, false, &cancel).unwrap();
        assert_eq!(count.get(), 1);
        assert!(findings.iter().any(|v| v["inks"] == json!(["Host"])));
    }
}
