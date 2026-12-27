//! Inspect publication independently of the layout projection.
#![cfg(all(feature = "pdf", feature = "raster"))]
#[path = "../examples/support/title_fixture.rs"]
mod input;
use postext_engine::{CancellationToken, Format, Result};

#[test]
fn the_placed_title_and_its_content_illustration_can_be_published() -> Result<()> {
    for span in ["page", "column"] {
        let fixture = input::fixture();
        let (e, doc) = input::book(span, &fixture)?;
        let view = e.compose(&doc)?;
        let p = view.page(0).unwrap();
        let band = p.heading_band(0).unwrap();
        assert_eq!(band.elements.len(), 5);
        assert_eq!(p.fragments[0].lines[1].text(), "Cape Verde");
        let page = view.export(Format::Svg)?;
        assert!(std::str::from_utf8(&page.bytes).unwrap().contains("Brass lantern"));
        for profile in ["ua1.pdf", "ua2.pdf"] {
            let book =
                view.export_with(Format::Pdf, &input::options(&fixture, profile), &CancellationToken::new(), |_| {})?;
            assert!(book.bytes.starts_with(b"%PDF-"));
            assert!(book.diagnostics.is_empty(), "{:?}", book.diagnostics);
        }
    }
    Ok(())
}

use postext_engine::{
    Edit, Snapshot,
    vdt::{HeadingContent, HeadingText},
};
use serde_json::{Value, json};

fn elements(f: &mut Value) -> &mut Vec<Value> {
    f["config"]["headings"]["levels"][0]["advancedDesign"]["slot"]["elements"].as_array_mut().unwrap()
}

fn output(view: &Snapshot, format: Format) -> Result<String> {
    Ok(String::from_utf8_lossy(&view.export(format)?.bytes).into_owned())
}

#[test]
fn the_link_is_one_placed_area_and_one_accessible_owner_per_element() -> Result<()> {
    for span in ["column", "page"] {
        let f = input::fixture();
        let (e, d) = input::book(span, &f)?;
        let view = e.compose(&d)?;
        let band = view.page(0).unwrap().heading_band(0).unwrap();
        assert_eq!(band.elements[1].href.as_deref(), Some("https://example.org/lantern"));
        for (index, y, target) in [(0, 20., "#signal"), (1, 38., "https://example.org/lantern")] {
            let hit = view.heading_link_at(0, postext_engine::Point::new(115., y + 9.)).unwrap();
            assert_eq!(hit.bounds, postext_engine::Rect::new(20., y, 96., 15.));
            assert_eq!(hit.href, target);
            assert_eq!(hit.element, index);
            assert_eq!(hit.location.fragment, 0);
            assert!(view.heading_link_at(0, postext_engine::Point::new(117., y + 9.)).is_none());
        }
        assert!(matches!(&band.elements[1].content,
            HeadingContent::Text { origin: HeadingText::Attribute {key, marked:false}, .. } if &**key == "lead"));
        for profile in ["ua1.pdf", "ua2.pdf"] {
            let b = view.export_with(Format::Pdf, &input::options(&f, profile), &CancellationToken::new(), |_| {})?;
            let pdf = String::from_utf8_lossy(&b.bytes);
            for item in ["/Type /OBJR", "/Subtype /Link", "/S /Link"] {
                assert_eq!(pdf.matches(item).count(), 3, "{profile} {item}");
            }
            assert_eq!(pdf.matches("/S /Figure").count(), 1);
            assert_eq!(pdf.matches("https://example.org/lantern").count(), 1);
        }
        let fixed = output(&view, Format::Html)?;
        let mut links = fixed.split("<a href=\"#").filter_map(|s| s.split_once('"'));
        let place = links.find(|(_, rest)| rest.starts_with(" aria-label=\"First light\">")).unwrap().0;
        assert!(fixed.contains(&format!("id=\"{place}\"")), "{place}");
        assert!(fixed.contains(r#"<a href="https://example.org/lantern" aria-label="Cape Verde">"#));
        let copy = fixed.split_once("class=\"copy\"").unwrap().1;
        assert_eq!(copy.matches("aria-label=\"Brass lantern\"").count(), 1);
        let svg = output(&view, Format::Svg)?;
        assert!(svg.contains(r#"<a xlink:href="https://example.org/lantern">"#));
        assert!(!svg.contains("#signal"));
        let flow = output(&view, Format::HtmlReflowable)?;
        assert!(flow.contains(r#"<p class="heading-meta">Cape Verde</p>"#));
        assert_eq!(flow.matches("alt=\"Brass lantern\"").count(), 1);
        assert!(!flow.contains("Navigation"));
    }
    Ok(())
}

#[test]
fn resolve_image_inheritance_and_reject_unsafe_overrides_after_substitution() -> Result<()> {
    let mut f = input::fixture();
    f["resources"][0]["link"] = "https://example.org/plate".into();
    elements(&mut f)[0]["link"] = "#light".into();
    elements(&mut f)[1]["link"] = "<https://example.org/{attr.lead}?a=1&b=2>".into();
    let (e, d) = input::book("page", &f)?;
    let v = e.compose(&d)?;
    let svg = output(&v, Format::Svg)?;
    assert!(svg.contains("xlink:href=\"#pt-fragment-0\"") && svg.contains("id=\"pt-fragment-0\""));
    assert!(svg.contains("https://example.org/Cape%20Verde?a=1&amp;b=2"));
    assert!(svg.contains("https://example.org/plate"));
    let pdf = output(&v, Format::Pdf)?;
    assert_eq!(pdf.matches("/Subtype /Link").count(), 4);
    assert_eq!(pdf.matches("/Type /OBJR").count(), 4);
    assert_eq!(pdf.matches("/S /Figure").count(), 1);
    let list = elements(&mut f);
    list[0]["link"] = "#missing".into();
    list[1]["link"] = "JaVaScRiPt:{attr.slug}".into();
    list[3]["link"] = "data:application/pdf,invalid".into();
    let (e, d) = input::book("page", &f)?;
    let v = e.compose(&d)?;
    let band = v.page(0).unwrap().heading_band(0).unwrap();
    assert!(band.elements[1].href.is_none());
    assert!(band.elements[3].href.is_none());
    let pdf = output(&v, Format::Pdf)?;
    assert_eq!(pdf.matches("/Subtype /Link").count(), 1);
    assert_eq!(pdf.matches("/S /Figure").count(), 1);
    for mode in [Format::Html, Format::Svg] {
        let result = output(&v, mode)?;
        for forbidden in ["#missing", "example.org/plate", "JaVaScRiPt:", "data:application/pdf"] {
            assert!(!result.contains(forbidden));
        }
    }
    Ok(())
}

#[test]
fn retain_title_destination_edits_and_rebuild_the_same_bytes_after_undo() -> Result<()> {
    let f = input::fixture();
    let raw = f["markdown"].as_str().unwrap();
    let at = raw.find("lantern").unwrap();
    let (e, d) = input::book("page", &f)?;
    let mut session = e.session(d)?;
    let original = session.compose()?;
    let changed = session.edit(Edit::new(&original, 0, at..at + 7, "beacon"))?.snapshot;
    let fresh = e.compose(changed.document())?;
    assert!(output(&changed, Format::Html)?.contains("https://example.org/beacon"));
    assert!(output(&original, Format::Html)?.contains("https://example.org/lantern"));
    let undo = session.edit(Edit::new(&changed, 0, at..at + 6, "lantern"))?.snapshot;
    for mode in [Format::Html, Format::HtmlReflowable, Format::Svg, Format::Pdf, Format::Epub, Format::EpubFixed] {
        assert_eq!(changed.export(mode)?.bytes, fresh.export(mode)?.bytes, "{mode:?} after edit");
        assert_eq!(original.export(mode)?.bytes, undo.export(mode)?.bytes, "{mode:?} after undo");
    }
    Ok(())
}

#[test]
fn readers_skip_decorative_pictures_and_report_content_without_descriptions() -> Result<()> {
    for decorative in [true, false] {
        let mut f = input::fixture();
        f["resources"][0]["altText"] = "".into();
        elements(&mut f)[3]["decorative"] = decorative.into();
        let (e, d) = input::book("column", &f)?;
        let view = e.compose(&d)?;
        let b = view.export(Format::Pdf)?;
        let pdf = String::from_utf8_lossy(&b.bytes);
        // PDF/UA has no figure without a description. The warning tells it.
        assert!(!pdf.contains("/S /Figure"));
        assert_eq!(b.diagnostics.iter().any(|d| d.code == "pdfMissingAlt"), !decorative);
        for mode in [Format::Html, Format::HtmlReflowable, Format::EpubFixed, Format::Epub] {
            let r = view.export(mode)?;
            assert_eq!(r.diagnostics.iter().any(|d| d.code == "missing-alt"), !decorative);
        }
        let flow = output(&view, Format::HtmlReflowable)?;
        // A picture without words to say stays out of the flow.
        assert!(!flow.contains("<figure><img "));
    }
    Ok(())
}

#[test]
fn metadata_omits_stacked_titles_decorations_and_repeated_values_and_plates() -> Result<()> {
    let mut f = input::fixture();
    f["markdown"] = f["markdown"]
        .as_str()
        .unwrap()
        .replace(
            "lead=\"Cape Verde\"",
            r#"lead="Cape Verde" part1="First" part2="LIGHT" sky="**Blue** sky" place="Boa Vista" mark="Año""#,
        )
        .into();
    let list = elements(&mut f);
    let mut image = list[3].clone();
    image["id"] = "plate-copy".into();
    list.push(image);
    for (i, attr) in [
        "{attr.part1}",
        "{attr.part2}",
        "{attr.lead}",
        "{attr.unknown}",
        "· {attr.sky}",
        "{attr.mark} / {attr.place}",
        "{attr.lead} {titleText}",
    ]
    .iter()
    .enumerate()
    {
        let mut extra = list[1].clone();
        extra["id"] = format!("alias-{i}").into();
        extra["content"] = (*attr).into();
        extra["inlineMarks"] = true.into();
        extra["link"] = Value::Null;
        list.push(extra);
    }
    let (e, d) = input::book("page", &f)?;
    let v = e.compose(&d)?;
    let flow = output(&v, Format::HtmlReflowable)?;
    let meta = flow.split_once("class=\"heading-meta\">").unwrap().1.split_once("</p>").unwrap().0;
    assert!(!meta.contains("First") && !meta.contains("LIGHT") && !meta.contains("Navigation"), "{meta}");
    assert_eq!(meta.matches("Cape Verde").count(), 1);
    assert_eq!(meta.matches('·').count(), 2, "{meta}");
    assert!(meta.contains("<strong>Blue</strong>") && meta.contains("Año / Boa Vista"), "{meta}");
    assert_eq!(flow.matches("alt=\"Brass lantern\"").count(), 1);
    assert_eq!(output(&v, Format::Pdf)?.matches("/S /Figure").count(), 2);
    Ok(())
}

#[test]
fn a_wrapped_design_action_uses_one_link_and_keeps_all_selectable_lines() -> Result<()> {
    let mut f = input::fixture();
    elements(&mut f)[1]["placement"]["size"]["width"] = json!({"value":31,"unit":"pt"});
    let (e, d) = input::book("column", &f)?;
    let v = e.compose(&d)?;
    let band = v.page(0).unwrap().heading_band(0).unwrap();
    let HeadingContent::Text { lines, .. } = &band.elements[1].content else { panic!() };
    assert!(lines.len() > 1);
    let html = output(&v, Format::Html)?;
    let link = html.split_once(r#"<a href="https://example.org/lantern""#).unwrap().1.split_once("</a>").unwrap().0;
    assert_eq!(link.matches("class=\"line pt-line").count(), lines.len());
    assert_eq!(output(&v, Format::Pdf)?.matches("/Subtype /Link").count(), 3);
    Ok(())
}

#[test]
fn production_output_has_no_live_annotations() -> Result<()> {
    let mut f = input::fixture();
    f["config"]["print"] = json!({"standard":"pdfx4","outputProfile":"fogra39"});
    let (e, d) = input::book("page", &f)?;
    let view = e.compose(&d)?;
    let mut options = input::options(&f, "basic.pdf");
    options.pdf.conformance = Some(vec![]);
    options.pdf.output_profile = Some(include_bytes!("../../../../apps/web/public/icc/fogra39.icc").as_slice().into());
    let b = view.export_with(Format::Pdf, &options, &CancellationToken::new(), |_| {})?;
    let pdf = String::from_utf8_lossy(&b.bytes);
    assert!(pdf.contains("PDF/X-4"));
    assert!(!pdf.contains("/Subtype /Link") && !pdf.contains("https://example.org/lantern"));
    Ok(())
}
