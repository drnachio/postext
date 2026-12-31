//! What a reader gets from the lines of a PDF that hold words from right to
//! left: characters, their order and their language. And the elements of the
//! structure that only some books have.
#![cfg(feature = "pdf")]
#[path = "common/pages.rs"]
mod pages;
#[path = "pdf/streams.rs"]
mod streams;

use postext_engine::{Format, Publication, Snapshot};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const PLEX: &[u8] =
    include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/bidi/IBMPlexSansArabic-Regular.ttf");
const AR: &str = "تُكْتَبُ ٱلْعَرَبِيَّةُ مِنَ ٱلْيَمِينِ إِلَى ٱلْيَسَارِ، وَفِيهَا جَدَاوِلُ كَثِيرَةٌ";

fn arabic(markdown: &str, more: Value) -> Snapshot {
    let mut own = json!({"pdfGeneration": {"conformance": ["pdfua-1"]},
        "bodyText": {"fontFamily": "Plex", "fontSize": pages::px(18.), "lineHeight": pages::px(24.), "fontWeight": 400,
            "firstLineIndent": pages::px(0.), "hyphenation": {"enabled": false}}});
    for (key, value) in more.as_object().unwrap() {
        own[key] = value.clone();
    }
    let mut engine = pages::engine();
    engine.register_font("Plex", PLEX).unwrap();
    engine.compose(&pages::document(markdown, own, &[])).unwrap()
}

fn write(view: &Snapshot) -> Publication {
    view.export(Format::Pdf).unwrap()
}
fn count(pdf: &Publication, what: &str) -> usize {
    pdf.bytes.windows(what.len()).filter(|part| *part == what.as_bytes()).count()
}

fn units(hex: &str) -> String {
    let units: Vec<u16> =
        (0..hex.len() / 4).map(|i| u16::from_str_radix(&hex[4 * i..4 * i + 4], 16).unwrap()).collect();
    String::from_utf16(&units).unwrap()
}
fn rtl(s: &str) -> bool {
    s.chars().any(|c| ('\u{590}'..='\u{8ff}').contains(&c))
}

/// The marked sections of a file with one face: the language or type of each
/// one, its words in the order of the file, and its small replacements.
struct Read {
    parts: Vec<(String, String)>,
    spans: Vec<String>,
    unread: Vec<String>,
}
fn read(pdf: &Publication) -> Read {
    let mut map = BTreeMap::new();
    let mut page = String::new();
    streams::visit(&pdf.bytes, |s| {
        if s.contains("beginbfchar") {
            for line in s.lines() {
                if let Some((cid, value)) = line.strip_prefix('<').and_then(|l| l.strip_suffix('>')?.split_once("> <"))
                {
                    map.insert(cid.to_owned(), units(value));
                }
            }
        } else if s.contains(" Tf\n") {
            page.push_str(s);
        }
    });
    let mut out = Read { parts: vec![], spans: vec![], unread: vec![] };
    // Clusters of the open text object, as they are painted.
    let mut shown: Vec<String> = vec![];
    let mut inside = false;
    for line in page.lines() {
        if let Some((kind, _)) = line.strip_prefix('/').and_then(|l| l.split_once(" << /MCID")) {
            out.parts.push((kind.to_owned(), String::new()));
        } else if let Some(at) = line.find("/ActualText <FEFF") {
            let hex = &line[at + 17..];
            let value = units(&hex[..hex.find('>').unwrap()]);
            shown.push(value.clone());
            out.spans.push(value);
            inside = true;
        } else if line == "EMC" {
            inside = false;
        } else if line == "ET" {
            if shown.iter().any(|s| rtl(s)) {
                // From left to right within each word.
                let words: Vec<_> =
                    shown.split(|s| s == " ").map(|w| w.iter().rev().cloned().collect::<String>()).collect();
                shown = vec![words.join(" ")];
            }
            if let Some(part) = out.parts.last_mut() {
                part.1.extend(shown.drain(..));
            }
            shown.clear();
        } else if line.ends_with("TJ") || line.ends_with("Tj") {
            for hex in line.split('<').skip(1).map(|s| &s[..s.find('>').unwrap()]) {
                for i in 0..hex.len() / 4 {
                    let cid = &hex[4 * i..4 * i + 4];
                    match map.get(cid) {
                        // A mapping of several letters is in the order of the
                        // ink too.
                        Some(own) if !inside && rtl(own) => shown.push(own.chars().rev().collect()),
                        Some(own) if !inside => shown.push(own.clone()),
                        Some(_) => (),
                        None => out.unread.push(cid.to_owned()),
                    }
                }
            }
        }
    }
    out
}

#[test]
fn vocalised_words_are_read_in_order_with_small_replacements() {
    let pdf = write(&arabic(AR, json!({"direction": "rtl"})));
    let found = read(&pdf);
    assert_eq!(found.unread, [""; 0]);
    let all: String = found.parts.iter().map(|p| p.1.as_str()).collect::<Vec<_>>().join(" ");
    let words = |s: &str| s.split_whitespace().map(str::to_owned).collect::<Vec<_>>();
    assert_eq!(words(&all), words(AR));
    assert!(!found.spans.is_empty());
    assert!(found.spans.iter().all(|s| (1..=3).contains(&s.chars().count())), "{:?}", found.spans);
    // The letters and their marks are characters of Unicode in the map.
    streams::visit(&pdf.bytes, |s| {
        let private = |v: &str| units(v).chars().any(|c| ('\u{e000}'..='\u{f8ff}').contains(&c) || c == '\u{fffd}');
        for line in s.lines().filter(|_| s.contains("beginbfchar")) {
            if let Some((_, value)) = line.strip_suffix('>').and_then(|l| l.split_once("> <")) {
                assert!(!private(value), "{line}");
            }
        }
    });
}

#[test]
fn runs_in_another_language_are_spans_that_name_it() {
    let pdf = write(&arabic("The words :rtl[كتاب جديد]{lang=ar} mean a new book.", json!({})));
    let found = read(&pdf);
    let parts: Vec<_> = found.parts.iter().map(|(k, s)| (k.as_str(), s.trim())).collect();
    assert_eq!(parts, [("P", "The words"), ("Span", "كتاب جديد"), ("P", "mean a new book.")]);
    assert_eq!((count(&pdf, "/S /Span"), count(&pdf, "/Lang (ar)")), (1, 1));

    // A passage names its language on the paragraph. Only the English words
    // in it differ.
    let pdf = write(&arabic(
        ":::paragraphs{dir=rtl lang=ar}\nكتاب جديد عن :ltr[Unicode 15]{lang=en} في المكتبة\n:::",
        json!({}),
    ));
    let found = read(&pdf);
    let parts: Vec<_> = found.parts.iter().map(|(k, s)| (k.as_str(), s.trim())).collect();
    assert_eq!(parts, [("P", "كتاب جديد عن"), ("Span", "Unicode 15"), ("P", "في المكتبة")]);
    assert_eq!((count(&pdf, "/S /Span"), count(&pdf, "/Lang (ar)")), (1, 1));
}

#[test]
fn a_link_with_words_in_two_languages_is_one_element() {
    let pdf = write(&arabic(
        "Read [mixed كتاب words](https://a.example/) and :rtl[كتاب [رابط](https://b.example/) جديد]{lang=ar}.",
        json!({}),
    ));
    let found = read(&pdf);
    let parts: Vec<_> = found.parts.iter().map(|(k, s)| (k.as_str(), s.trim())).collect();
    let mixed = [("P", "Read"), ("Link", "mixed"), ("Span", "كتاب"), ("Link", "words"), ("P", "and")];
    let inside = [("Span", "كتاب"), ("Span", "رابط"), ("Span", "جديد"), ("P", ".")];
    assert_eq!(parts, [&mixed[..], &inside[..]].concat());
    assert_eq!((count(&pdf, "/S /Link "), count(&pdf, "/Subtype /Link")), (2, 2));
}

#[test]
fn a_word_in_several_styles_is_one_word() {
    let pdf = write(&arabic("ك**ت**اب مـ**حـ**مد [م]**درسة**", json!({"direction": "rtl"})));
    let mut order = String::new();
    streams::visit(&pdf.bytes, |s| {
        for line in s.lines().filter(|l| l.contains(" Tm [<")) {
            let x: f64 = line.split(' ').nth(4).unwrap().parse().unwrap();
            order.push_str(&format!("{x} "));
        }
    });
    let x: Vec<f64> = order.split_whitespace().map(|x| x.parse().unwrap()).collect();
    // The three parts of each of the first two words go to the right, and
    // the space between them is on their left.
    assert!(x[0] < x[1] && x[1] < x[2] && x[3] < x[0] && x[4] < x[5] && x[5] < x[6] && x[6] < x[3], "{x:?}");
}

#[test]
fn a_joiner_with_the_glyph_of_the_space_leaves_the_spaces_readable() {
    let text = "می\u{200c}خواهم نامه\u{200c}ای به خانه\u{200c}های بزرگ";
    let found = read(&write(&arabic(text, json!({"direction": "rtl"}))));
    assert_eq!(found.parts[0].1.trim(), text);
    assert!(found.spans.iter().all(|s| s != " "), "{:?}", found.spans);
}

#[test]
fn brackets_beside_arabic_words_do_not_replace_the_latin_ones() {
    let text = "He said :rtl[(كتاب) «جديد»]{lang=ar} then (abc) and (def) «ghi».";
    let found = read(&write(&arabic(text, json!({}))));
    assert!(!found.spans.is_empty());
    assert!(found.spans.iter().all(|s| s.chars().count() == 1), "{:?}", found.spans);
}

#[test]
fn a_tag_that_is_no_language_is_not_written() {
    let text = "One :rtl[كتاب]{lang=zz-!!} two.\n\n:::paragraphs{lang=\"1 (\"}\nThree كتاب.\n:::";
    let pdf = write(&arabic(text, json!({})));
    let found = read(&pdf);
    assert_eq!(found.parts.iter().filter(|p| p.0 == "Span").count(), 2);
    // The language that the letters suggest takes its place.
    assert_eq!((count(&pdf, "/Lang (ar)"), count(&pdf, "/Lang (")), (2, 3));
}

#[test]
#[cfg(feature = "raster")]
fn a_picture_of_a_design_without_a_description_is_an_artifact() {
    let own = || {
        json!({"pdfGeneration": {"conformance": ["pdfua-1"]},
            "headings": {"fontFamily": "Open Sans", "fontWeight": 600, "levels": [{"level": 1, "advancedDesign": {"enabled": true,
                "slot": {"elements": [{"id": "photo", "kind": "image", "resourceId": "photo", "placement": {
                    "anchor": {"to": "container", "edge": "top-left"},
                    "size": {"width": pages::px(80.), "height": pages::px(40.)}}}]}}}]}})
    };
    let photo = |alt: &str| {
        [json!({"id": "photo", "typeId": "figure", "kind": "svg", "createdAt": 0, "updatedAt": 0, "altText": alt,
            "svg": {"fileId": "bee.svg", "width": 40, "height": 20}})]
    };
    let missing = |pdf: &Publication| pdf.diagnostics.iter().filter(|d| d.code == "pdfMissingAlt").count();
    let pdf = write(&pages::view("# Hive\n\nWords.", own(), &photo("")));
    assert_eq!((count(&pdf, "/S /Figure"), missing(&pdf)), (0, 1));
    let pdf = write(&pages::view("# Hive\n\nWords.", own(), &photo("A bee")));
    assert_eq!((count(&pdf, "/S /Figure"), missing(&pdf)), (1, 0));
    assert_eq!(count(&pdf, "/Alt <FEFF00410020006200650065>"), 1);
}

#[test]
#[cfg(feature = "raster")]
fn every_row_of_a_list_of_figures_refers_to_its_place() {
    let own = json!({"pdfGeneration": {"conformance": ["pdfua-2"]}});
    let more = [json!({"id":"hive","typeId":"figure","kind":"svg","createdAt":0,"updatedAt":0,"caption":"The hive",
        "svg":{"fileId":"bee.svg","width":40,"height":20}})];
    let text = "# Lists\n\n:::toc{of=\"figure\" keep=\"1\"}\n\n# Garden\n\nThe hive (:ref{id=\"hive\"}) is open.\n\n::resource{id=\"hive\"}\n";
    let pdf = write(&pages::view(text, own, &more));
    let rows = count(&pdf, "/S /TOCI");
    // The chapter stands over its figures.
    assert_eq!(rows, 2);
    assert_eq!(count(&pdf, "/Ref ["), rows);
}

/// The words between the start of a text object and the next one, with the
/// place of the first glyph.
fn starts(pdf: &Publication) -> Vec<(f64, f64)> {
    let mut out = vec![];
    streams::visit(&pdf.bytes, |s| {
        for line in s.lines().filter(|l| l.contains(" Tm [")) {
            let at = |k: usize| line.split(' ').nth(k).unwrap().parse().unwrap();
            out.push((at(4), at(5)));
        }
    });
    out
}

#[test]
fn a_link_inside_a_word_from_right_to_left_takes_the_whole_word() {
    for text in ["و[الكتاب](https://e.org) جديد", "[الكتاب](https://e.org)و جديد"] {
        let found = read(&write(&arabic(text, json!({"direction": "rtl"}))));
        let whole = text.replace(['[', ']'], "").replace("(https://e.org)", "");
        let word = whole.split(' ').next().unwrap();
        assert!(found.parts.iter().any(|p| p.1.trim() == word), "{:?}", found.parts);
    }
}

#[test]
fn a_soft_hyphen_does_not_divide_an_arabic_word() {
    let text = "استخ\u{ad}دامات ".repeat(40);
    let view = arabic(&text, json!({"direction": "rtl"}));
    let lines: Vec<_> = view.pages().flat_map(pages::lines).map(|l| l.2).collect();
    assert!(lines.len() > 3 && lines.iter().all(|l| !l.contains(['-', '\u{ad}'])), "{lines:?}");
    assert!(lines.iter().all(|l| l.split_whitespace().all(|w| w == "استخدامات")), "{lines:?}");
}

#[test]
fn a_vertical_line_reads_its_arabic_words_glyph_by_glyph() {
    let text = "العربية كلمة طويلة";
    let view = arabic(
        &format!("Latin {text} words"),
        json!({"layout": {"layoutType": "single", "writingMode": "vertical-rl"}}),
    );
    let pdf = write(&view);
    let found = read(&pdf);
    // No replacement holds a word, which a reader would turn round.
    assert!(found.spans.iter().all(|s| s.chars().count() == 1), "{:?}", found.spans);
    assert!(found.unread.is_empty());
    let words: String = found.parts.iter().map(|p| p.1.as_str()).collect::<Vec<_>>().join(" ");
    for word in text.split(' ') {
        assert!(words.contains(word), "no {word} in {words}");
    }
    // The words go down the line.
    let x = starts(&pdf)[0].0;
    assert!(starts(&pdf).iter().filter(|p| (p.0 - x).abs() < 1.).count() > 3);
}

#[test]
fn the_upright_and_turned_words_of_a_vertical_contents_title_read_together() {
    const JP: &[u8] =
        include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/cjk/noto-serif-jp-vertical.ttf");
    let mut engine = pages::engine();
    engine.register_font("JP", JP).unwrap();
    let title = "こころ Postext かな";
    for mode in ["vertical-rl", "vertical-lr", "horizontal-tb"] {
        let config = json!({
            "pdfGeneration":{"conformance":["pdfua-1"]},
            "page":{"width":pages::px(1300.),"height":pages::px(1300.)},
            "layout":{"layoutType":"single","writingMode":mode},
            "bodyText":{"fontFamily":"JP"},"headings":{"fontFamily":"JP"},
            "toc":{"levels":[{"level":1,"fontFamily":"JP"}],"pageNumber":{"fontFamily":"JP"},
                "leader":{"enabled":true,"char":"…"}}
        });
        let markdown = format!(":::toc\n\n# {title}\n\nかな。");
        let view = engine.compose(&pages::document(&markdown, config, &[])).unwrap();
        let pdf = write(&view);
        let mut spans = Vec::new();
        streams::visit(&pdf.bytes, |s| {
            if !s.contains(" Tf\n") || !spans.is_empty() {
                return;
            }
            let mut active = Vec::new();
            for line in s.lines() {
                if line.ends_with(" BDC") || line.ends_with(" BMC") {
                    let replacement = line.contains("/ActualText ");
                    assert!(!replacement || !active.contains(&true), "nested replacements in {mode}");
                    active.push(replacement);
                    if line.contains("/ActualText ()") {
                        spans.push(String::new());
                    }
                    if let Some((_, rest)) = line.split_once("/ActualText <FEFF") {
                        spans.push(units(&rest[..rest.find('>').unwrap()]));
                    }
                } else if line == "EMC" {
                    active.pop().unwrap();
                }
            }
            assert!(active.is_empty());
        });
        assert!(spans.iter().any(String::is_empty), "{mode}: {spans:?}");
        assert!(spans.iter().all(|s| !s.contains('…')), "{mode}: {spans:?}");
        assert_eq!(
            spans.iter().filter(|s| *s == title).count(),
            usize::from(mode != "horizontal-tb"),
            "{mode}: {spans:?}"
        );
    }
}
