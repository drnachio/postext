use super::*;
use postext_engine::{Error, Format, publication::word::WordDocument};
use std::collections::BTreeMap;

fn files(bytes: &[u8]) -> BTreeMap<String, Vec<u8>> {
    postext_compress::unzip(bytes, 16 << 20)
        .unwrap()
        .into_iter()
        .map(|part| (String::from_utf8(part.name).unwrap(), part.data))
        .collect()
}

fn linked() -> Value {
    let mut resource = poster();
    resource["video"]["url"] = "https://example.test/sea.mp4?m=4&n=9".into();
    resource["crop"] = json!({"x":0.1,"y":0.25,"width":0.8,"height":0.5});
    resource
}

#[test]
fn a_linked_illustration_survives_each_word_round_trip() -> Result<()> {
    let view = compose(linked(), json!({"position":"here"}))?;
    for format in [Format::DocxSemantic, Format::Docx, Format::DocxFacsimile] {
        let out = view.export(format)?;
        let pkg = files(&out.bytes);
        let story = std::str::from_utf8(&pkg["word/document.xml"]).unwrap();
        let links = std::str::from_utf8(&pkg["word/_rels/document.xml.rels"]).unwrap();
        assert_eq!(story.matches("<a:hlinkClick ").count(), 1);
        assert!(story.contains("Lámpara al amanecer"));
        assert!(!story.contains("a:srcRect l="));
        assert!(links.contains(r#"Target="https://example.test/sea.mp4?m=4&amp;n=9" TargetMode="External""#));
        let svg = std::str::from_utf8(&pkg["word/media/image1.svg"]).unwrap();
        assert!(svg.contains("data:image/png;base64,") && svg.contains("fill=\"#295aa3\""));
        assert!(pkg.values().all(|b| !b.windows(b"playback only".len()).any(|s| s == b"playback only")));
        #[cfg(feature = "raster")]
        {
            let info = postext_engine::media::ImageInfo::read(&pkg["word/media/image2.png"]).unwrap();
            let (w, h) = info.pixels.unwrap();
            assert!(w > 100 && h > 100, "{format:?} {w} {h}");
            assert!(out.diagnostics.iter().all(|d| !d.code.starts_with("svg")));
        }
        let revision = WordDocument::open(out.bytes)?.apply(view.document())?;
        assert!(!revision.changed(), "{format:?}");
    }
    Ok(())
}

#[test]
fn fallback_and_declared_but_unavailable_stills_have_distinct_results() -> Result<()> {
    for name in ["missing.png", "Reel.MP4"] {
        let mut r = poster();
        r["video"]["poster"]["fileId"] = name.into();
        let view = compose(r, json!({"position":"here","width":0.5}))?;
        assert_eq!(view.page(0).unwrap().images().count(), 1);
        for format in [Format::Svg, Format::Html, Format::HtmlReflowable, Format::Epub, Format::Idml] {
            let out = view.export(format);
            if name == "missing.png" {
                // A dark area stands there, as without a poster.
                let found = |d: &postext_engine::Diagnostic| d.code == "missingImage" && d.page == Some(0);
                assert_eq!(out?.diagnostics.iter().filter(|d| found(d)).count(), 1, "{format:?}");
            } else {
                let err = out.unwrap_err();
                assert!(matches!(err, Error::Unsupported(_)), "{format:?} {err:?}");
            }
        }
        for format in [Format::Docx, Format::DocxFacsimile] {
            let out = view.export(format)?;
            assert!(
                out.diagnostics.iter().any(|d| matches!(
                    d.code,
                    "pictureMissing" | "picture-missing" | "pictureFormat" | "picture-format"
                ))
            );
        }
    }
    Ok(())
}

#[test]
fn link_policy_is_separate_from_qr_and_accessibility() -> Result<()> {
    for (enabled, decorative) in [(true, false), (false, false), (true, true)] {
        let mut r = linked();
        r["decorative"] = decorative.into();
        let view = sample(r, json!({"position":"here"}), SOURCE, |cfg| {
            cfg["videoStyle"] = json!({"linkPoster":enabled});
        })?;
        let active = enabled && !decorative;
        let img = art(&view).1;
        assert!(img.video.as_ref().unwrap().qr.is_some());
        for format in [Format::Svg, Format::Html, Format::HtmlReflowable] {
            let out = view.export(format)?;
            let text = std::str::from_utf8(&out.bytes).unwrap();
            assert_eq!(text.contains("href=\"https://example.test/sea.mp4?m=4&amp;n=9\""), active, "{format:?}");
            assert_eq!(text.contains("Lámpara al amanecer"), !decorative);
        }
        let idml = files(&view.export(Format::Idml)?.bytes);
        let map = std::str::from_utf8(&idml["designmap.xml"]).unwrap();
        assert_eq!(map.contains("<HyperlinkPageItemSource "), active);
        assert_eq!(map.contains("DestinationURL=\"https://example.test/sea.mp4?m=4&amp;n=9\""), active);
        #[cfg(feature = "pdf")]
        {
            #[cfg(feature = "raster")]
            let pdf = view.export(Format::Pdf)?;
            #[cfg(not(feature = "raster"))]
            let pdf = {
                assert!(
                    matches!(view.export(Format::Pdf),Err(Error::Unsupported(message))if message.contains("raster"))
                );
                let mut bare = linked();
                bare["video"].as_object_mut().unwrap().shift_remove("poster");
                bare["decorative"] = decorative.into();
                sample(bare, json!({"position":"here"}), SOURCE, |cfg| {
                    cfg["videoStyle"] = json!({"linkPoster":enabled});
                })?
                .export(Format::Pdf)?
            };
            let text = String::from_utf8_lossy(&pdf.bytes);
            assert_eq!(text.contains("/S /URI /URI (https://example.test/sea.mp4?m=4&n=9)"), active);
        }
    }
    Ok(())
}

#[test]
fn repeated_stills_keep_their_own_watch_addresses() -> Result<()> {
    let cfg: Value = serde_json::from_str(include_str!("../../../../migration/composed/reflow.json")).unwrap();
    let mut first = linked();
    first["id"] = "a".into();
    first["typeId"] = "figure".into();
    let mut second = first.clone();
    second["id"] = "b".into();
    second["video"]["url"] = "https://example.test/another.mp4".into();
    let manifest = json!({"name":"Puerto","id":"puerto","locale":"es","markdown":"one.md","version":1,"configVersion":postext_engine::CONFIG_VERSION,
        "config":cfg["config"],"resources":[first,second]});
    let doc = OpenOptions::default().from_parts(
        manifest,
        vec![Chapter::new("one.md", "", "::resource{id=\"a\"}\n\n::resource{id=\"b\"}")],
        [("lamp.png".into(), Arc::from(PNG))].into(),
    )?;
    let mut engine = Engine::new();
    for family in ["Lora", "EB Garamond", "Open Sans"] {
        engine.register_font(family, ROMAN)?;
    }
    let view = engine.compose(&doc)?;
    let epub = files(&view.export(Format::Epub)?.bytes);
    // Each film plays from its own address and has a link to it.
    let text = String::from_utf8_lossy(&epub["OEBPS/text/chapter-001.xhtml"]);
    for address in ["https://example.test/sea.mp4?m=4&amp;n=9", "https://example.test/another.mp4"] {
        assert_eq!(text.matches(&format!("<video src=\"{address}\"")).count(), 1, "{text}");
        assert_eq!(text.matches(&format!("<a href=\"{address}\"")).count(), 1, "{text}");
    }
    Ok(())
}

#[test]
fn the_editable_graphic_owns_the_crop_and_the_only_link_on_turned_pages() -> Result<()> {
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    use postext_engine::{CancellationToken, ExportOptions, publication::idml};
    for placement in [json!({"position":"here"}), json!({"rotate":"cw"}), json!({"rotate":"ccw"})] {
        let v = compose(linked(), placement)?;
        let picture = art(&v).1;
        let runs = picture.video.as_deref().unwrap().qr.as_ref().unwrap().runs().count();
        let wanted = picture.crop.unwrap();
        for link in [false, true] {
            let mut opts = ExportOptions::default();
            opts.idml.link_images = link;
            let out = v.export_with(Format::Idml, &opts, &CancellationToken::new(), |_| {})?;
            assert!(!out.diagnostics.iter().any(|d| d.code == "image.svg"));
            assert_eq!(out.files.len(), usize::from(link));
            if link {
                assert_eq!(out.files[0].name, "Links/lamp.png");
                assert_eq!(out.files[0].bytes, PNG);
            }
            let doc = idml::Document::read(&out.bytes).unwrap();
            assert!(doc.warnings.is_empty(), "{:?}", doc.warnings);
            let index = doc.item_index();
            let crops = index.iter().filter_map(|(_, item)| item.item.graphic_crop()).collect::<Vec<_>>();
            assert_eq!(crops.len(), 1);
            let crop = &crops[0];
            for (a, b) in
                [(crop.x, wanted.x), (crop.y, wanted.y), (crop.width, wanted.width), (crop.height, wanted.height)]
            {
                assert!((a - b).abs() < 0.0001, "{a} {b}");
            }
            let contents = files(&out.bytes);
            let map = std::str::from_utf8(&contents["designmap.xml"]).unwrap();
            assert_eq!(map.matches("<HyperlinkPageItemSource ").count(), 1);
            let spreads = contents
                .iter()
                .filter(|(k, _)| k.starts_with("Spreads/"))
                .map(|(_, data)| std::str::from_utf8(data).unwrap())
                .collect::<String>();
            assert_eq!(spreads.matches("CustomAltText=\"Lámpara al amanecer\"").count(), 1);
            assert_eq!(spreads.matches("ContentType=\"GraphicType\"").count(), 1);
            assert_eq!(spreads.matches("file:Links/lamp.png").count(), 1);
            assert_eq!(spreads.contains(&STANDARD.encode(PNG)), !link);
            assert!(!spreads.contains("vector-") && !spreads.contains("Reel.MP4"));
            assert_eq!(
                spreads
                    .split("</Polygon>")
                    .filter(|s| s
                        .rsplit_once("<Polygon ")
                        .is_some_and(|(_, v)| v.matches("<GeometryPathType ").count() == runs))
                    .count(),
                1
            );
        }
    }
    Ok(())
}
