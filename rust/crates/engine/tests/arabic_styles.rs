//! Arabic words with a change of style, a mark or framed code beside them,
//! on the page, in the document tree and in the files.
#![cfg(feature = "pdf")]
#[path = "common/pages.rs"]
mod pages;

use postext_compress::unzip;
use postext_engine::{FontDescriptor, Format, GlyphRun, Line, Snapshot};
use serde_json::{Value, json};

macro_rules! amiri {
    ($name:literal) => {
        include_bytes!(concat!("../../../../apps/web/public/presets/alf-layla/fonts/Amiri-", $name, ".ttf"))
    };
}

/// An Arabic text of 20 px. No sheet of the family is slanted in the
/// repository, so the other weight stands for the slanted faces. Both have
/// the same Arabic widths: the bold words are in another family.
fn book(markdown: &str, own: Value) -> Snapshot {
    let mut engine = pages::engine();
    let (plain, bold) = (&amiri!("Regular")[..], &amiri!("Bold")[..]);
    let wide = &include_bytes!("../../../../apps/web/public/presets/alf-layla/fonts/ArefRuqaa-Bold.ttf")[..];
    for (weight, italic, face) in [(400, false, plain), (700, false, wide), (400, true, bold), (700, true, plain)] {
        engine.register_font(FontDescriptor::new("Amiri").style(weight, italic), face).unwrap();
    }
    let mut config = json!({"locale":"ar","bodyText":{"fontFamily":"Amiri","fontSize":pages::px(20.),
        "lineHeight":pages::px(32.),"textAlign":"left","firstLineIndent":pages::px(0.)}});
    for (key, value) in own.as_object().unwrap() {
        if key == "bodyText" {
            value.as_object().unwrap().iter().for_each(|(k, v)| config[key][k] = v.clone());
        } else {
            config[key] = value.clone();
        }
    }
    engine.compose(&pages::document(markdown, config, &[])).unwrap()
}
fn lines(view: &Snapshot) -> Vec<&Line> {
    view.pages().flat_map(|p| p.lines()).map(|(_, l)| &*l.line).filter(|l| !l.text.is_empty()).collect()
}
fn run<'a>(lines: &[&'a Line], word: &str) -> &'a GlyphRun {
    let all = lines.iter().flat_map(|l| l.runs.iter().map(|r| (&l.text[r.text.clone()], r)));
    all.clone().find(|(text, _)| *text == word).unwrap_or_else(|| panic!("no {word}: {:?}", all.collect::<Vec<_>>())).1
}
fn advance(view: &Snapshot) -> f64 {
    lines(view)[0].advance
}
fn segments(view: &Snapshot, line: usize) -> Vec<Value> {
    let tree = view.document_tree();
    tree["pages"][0]["columns"][0]["blocks"][0]["lines"][line]["segments"].as_array().unwrap().clone()
}
fn entries(bytes: &[u8]) -> String {
    let parts = unzip(bytes, 0).unwrap();
    let pages = parts.into_iter().filter(|e| e.name.ends_with(b"html"));
    pages.map(|e| String::from_utf8(e.data).unwrap()).collect()
}

#[test]
fn only_the_letters_of_other_scripts_are_slanted() {
    let text = "قال *الكتاب* ثم *margins* هنا ***الأول*** و***page***.";
    let slanted = |view: &Snapshot, word: &str| run(&lines(view), word).italic;
    let view = book(text, json!({}));
    let italic = book(text, json!({"bodyText":{"emphasis":"italic"}}));
    // Its emphasis is the bold face unless the author asks for the slant.
    assert!(!slanted(&view, "الكتاب") && run(&lines(&view), "الكتاب").weight == 700);
    for (word, leans) in [("الكتاب", false), ("margins", true), ("الأول", false), ("page", true)] {
        assert_eq!(slanted(&italic, word), leans, "{word}");
    }
    // The same in an English text, and in a quotation that is all slanted.
    let quoted = json!({"locale":"en","blockquote":{"italic":true}});
    let view = book("A *word* and *الكتاب* here.\n\n> The كلمة of *page* and *الأول*.", quoted);
    for (word, leans) in [("word", true), ("الكتاب", false), ("The", true), ("كلمة", false), ("الأول", false)]
    {
        assert_eq!(slanted(&view, word), leans, "{word}");
    }
}

/// A numeral or a mark has no letter of another script: it goes with the
/// words beside it.
#[test]
fn a_numeral_among_arabic_words_stands_upright() {
    let italic = json!({"bodyText":{"emphasis":"italic"}});
    for text in ["*كلمة \u{2163}* هنا", "*\u{2163} كلمة* هنا"] {
        let view = book(text, italic.clone());
        assert!(!run(&lines(&view), "\u{2163}").italic, "{text}");
    }
    let view = book("*page \u{2163}* هنا", italic);
    assert!(run(&lines(&view), "page").italic);
}

/// Small capitals are measured apart from the rest of their word, as in 1.x.
#[test]
fn small_capitals_part_the_segments_of_a_word() {
    let view = book("**ور**:smallcaps[د]**ة** نص", json!({}));
    let texts: Vec<_> = segments(&view, 0).iter().map(|s| s["text"].as_str().unwrap().to_owned()).collect();
    assert_eq!(texts, ["ور", "د", "ة", " ", "نص"]);
}

#[test]
fn the_files_have_upright_arabic_letters() {
    let italic = json!({"bodyText":{"emphasis":"italic"}});
    let upright = book("قال *الكتاب* ثم.", italic.clone());
    let mixed = book("قال *الكتاب* ثم *margins*.", italic);
    // A PDF has the faces that its words use.
    let faces = |view: &Snapshot| {
        let pdf = view.export(Format::Pdf).unwrap().bytes;
        let name = b"/FontDescriptor";
        pdf.windows(name.len()).filter(|w| w == name).count()
    };
    assert!(faces(&mixed) > faces(&upright), "{} {}", faces(&mixed), faces(&upright));
    // The page paints the outlines that the text without emphasis has.
    let outlines = |text: &str| {
        let page = book(text, json!({"bodyText":{"emphasis":"italic"}})).export(Format::Html).unwrap().bytes;
        let page = String::from_utf8(page).unwrap();
        page.split("<path ").skip(1).map(|p| p[..p.find('>').unwrap()].to_owned()).collect::<Vec<_>>()
    };
    assert_eq!(outlines("قال *الكتاب* ثم."), outlines("قال الكتاب ثم."));
    assert_ne!(outlines("قال *margins* ثم."), outlines("قال margins ثم."));
    // A reader sets the text of the other files itself. 1.x lets it slant
    // the words.
    let words = "قال <em><span style=\"font-style:normal\">الكتاب</span></em> ثم <em>margins</em>.";
    let html = String::from_utf8(mixed.export(Format::HtmlReflowable).unwrap().bytes).unwrap();
    assert!(html.contains(words), "{html}");
    let epub = entries(&mixed.export(Format::Epub).unwrap().bytes);
    assert!(epub.contains(words), "{epub}");
    // Also in a quotation whose words are all slanted.
    let quoted = book("> The كلمة of *page*.", json!({"locale":"en","blockquote":{"italic":true}}));
    let epub = entries(&quoted.export(Format::Epub).unwrap().bytes);
    assert!(epub.contains("The <span style=\"font-style:normal\">كلمة </span>of <em>page</em>."), "{epub}");
    // Emphasis that is no slant needs nothing.
    let plain = entries(&book("قال *الكتاب* ثم.", json!({})).export(Format::Epub).unwrap().bytes);
    assert!(plain.contains("<em>الكتاب</em>"));
}

#[test]
fn a_word_with_two_faces_has_the_width_of_its_letters() {
    // Each letter keeps the form it has in the middle of the word, and the
    // width of the face that prints it. 1.x gives the whole word that of
    // one face and narrows or widens the others.
    let of = |text: &str| advance(&book(text, json!({})));
    let (plain, bold, both) = (of("الكتاب"), of("**الكتاب**"), of("ال**كتاب**"));
    let parts = of("ال\u{200d}") + of("**\u{200d}كتاب**");
    // The lam of Amiri has a shape of its own before a kaf.
    assert!((both - parts).abs() < 0.1 && (both - plain).abs() > 1. && (both - bold).abs() > 1., "{parts} {both}");
    let view = book("ال**كتاب** هنا", json!({}));
    let word = &segments(&view, 0)[0];
    assert_eq!(word["text"], "الكتاب");
    let runs: Vec<_> = word["runs"].as_array().unwrap().iter().map(|r| r["text"].as_str().unwrap()).collect();
    assert_eq!(runs, ["ال", "كتاب"]);
    assert!((word["width"].as_f64().unwrap() - both).abs() < 0.01);
    // A change of colour changes no letter, nor the space between two.
    let colour = json!({"bodyText":{"emphasis":"color"}});
    for word in ["وكلمة", "الكتاب", "ورقة"] {
        for (at, _) in word.char_indices().skip(1) {
            let text = format!("{}*{}*", &word[..at], &word[at..]);
            let (one, two) = (of(word), advance(&book(&text, colour.clone())));
            assert!((one - two).abs() < 0.01, "{text}: {one} {two}");
        }
    }
}

/// The breaker forgot its place in a paragraph once a line ended inside
/// framed code, and set the rest from left to right.
#[test]
fn the_words_after_divided_code_keep_their_order() {
    let code = json!({"bodyText":{"fontSize":pages::px(20.)},
        "codeStyle":{"fontFamily":"Open Sans","inline":{"background":{"hex":"#eceae4","model":"hex"}}}});
    let words = "الكتاب الأول في الصفحة مع كلمة ثم سطر نص ".repeat(2);
    for skipped in 0..9 {
        let start: Vec<_> = words.split(' ').skip(skipped).collect();
        let view = book(&format!("{}`one two three four five six` page كلمة جميل", start.join(" ")), code.clone());
        for line in lines(&view) {
            let arabic = |r: &&GlyphRun| line.text[r.text.clone()].contains(|c| ('\u{621}'..='\u{64a}').contains(&c));
            let mut words: Vec<_> = line.runs.iter().filter(arabic).collect();
            words.sort_by_key(|r| r.text.start);
            assert!(words.windows(2).all(|w| w[0].start > w[1].start), "{}", line.text);
        }
    }
}

#[test]
fn a_label_is_read_by_its_first_letter() {
    // The words of a label that begins with a Latin letter run to the right
    // also among words that run to the left.
    let view = book("كلمة :chip[one: كلمة two] هنا :chip[كلمة: one two] نص", json!({}));
    let labels: Vec<_> = lines(&view)[0].runs.iter().filter_map(|r| r.chip.as_ref()?.label.clone()).collect();
    let starts = |label: usize, words: [&str; 3]| {
        let line = &labels[label].line;
        words.map(|w| line.runs.iter().find(|r| &line.text[r.text.clone()] == w).unwrap().start)
    };
    let first = labels.iter().position(|l| l.text().starts_with("one")).unwrap();
    let [one, word, two] = starts(first, ["one:", "كلمة", "two"]);
    assert!(one < word && word < two);
    let [word, one, two] = starts(1 - first, ["كلمة:", "one", "two"]);
    assert!(word > two && two > one);
}

#[test]
fn a_mark_ends_at_its_letters() {
    let view = book("نص :mark[كلمة]: هنا", json!({}));
    let tree = view.document_tree();
    let line = &tree["pages"][0]["columns"][0]["blocks"][0]["lines"][0];
    let word = line["segments"].as_array().unwrap().iter().find(|s| s["text"] == "كلمة:").unwrap();
    assert_eq!((&word["mark"]["from"], &word["mark"]["to"]), (&json!(0), &json!(4)), "{word}");
}

#[test]
fn the_three_marks_stop_at_the_selected_glyph_run_on_either_page_side() {
    for direction in ["rtl", "ltr"] {
        let own = json!({"direction":direction});
        for (prefix, target, suffix) in [("وال", "كتاب", "ات"), ("«", "كتاب", "»،"), ("con", "junto", "s")]
        {
            let plain = book(&format!("{prefix}{target}{suffix}"), own.clone());
            for (head, end, extra) in [(":mark[", "]", 3.), (":underline[", "]", 0.), ("~~", "~~", 0.)] {
                let source = format!("{prefix}{head}{target}{end}{suffix}");
                let styled = book(&source, own.clone());
                let set = lines(&styled);
                let one = set[0];
                assert_eq!(one.text, lines(&plain)[0].text);
                assert!((one.advance - advance(&plain)).abs() < 1e-6, "{source}");
                let word = run(&set, target);
                let marks = if extra > 0. { one.highlights() } else { one.marks() };
                assert_eq!(marks.len(), 1, "{source} {direction}");
                let b = marks[0].bounds;
                assert!(
                    (b.x - word.start + extra).abs() < 1e-6 && (b.width - word.advance - extra * 2.).abs() < 1e-6,
                    "{source} {direction}: {b:?} vs {}+{}",
                    word.start,
                    word.advance
                );
            }
        }
    }
}

#[test]
fn the_address_at_the_end_of_the_nights_credit_has_one_latin_run() {
    let url = "hindawi.org/books/61961973";
    // The recipe sets its English colophon with an explicit ltr paragraph
    // inside an rtl publication. Plain Arabic body text can still wrap at a slash.
    let config = json!({"direction":"rtl","bodyText":{"fontSize":pages::px(10.)}});
    let view = book(&format!(":::paragraphs{{dir=ltr}}\nHindawi 2022, {url}\n:::"), config.clone());
    let tree = view.document_tree();
    let line = tree["pages"][0]["columns"][0]["blocks"][0]["lines"].as_array().unwrap();
    let found: Vec<_> =
        line.iter().flat_map(|l| l["segments"].as_array().unwrap()).filter(|s| s["text"] == url).collect();
    assert_eq!(found.len(), 1, "{line:?}");
    assert_ne!(found[0]["rtl"], true);

    // Check positions on paper, independently of the mirrored paint order.
    let mixed = book(&format!("صفحة {url} نهاية"), config);
    let list = lines(&mixed);
    let line = list[0];
    let start = line.text.find(url).unwrap();
    let mut address =
        line.runs.iter().filter(|r| (start..start + url.len()).contains(&r.text.start)).collect::<Vec<_>>();
    address.sort_by(|x, y| x.start.total_cmp(&y.start));
    assert_eq!(address.iter().map(|r| &line.text[r.text.clone()]).collect::<String>(), url);
}

#[test]
fn the_caps_of_a_one_word_band_follow_its_logical_ends() {
    use postext_engine::PathElement;
    for (direction, word) in [("rtl", "الكتاب"), ("ltr", "window")] {
        let own = json!({"direction":direction});
        let width = advance(&book(word, own));
        for decoration in ["slice", "clone"] {
            let config = json!({"direction":direction,
                "page":{"width":pages::px(width+130.),"height":pages::px(360.),
                    "margins":{"top":pages::px(60.),"bottom":pages::px(60.),"left":pages::px(60.),"right":pages::px(60.)}},
                "bodyText":{"hyphenation":{"enabled":false}},
                "markStyles":[{"id":"default","paddingX":pages::px(4.),"borderRadius":pages::px(3.),"decorationBreak":decoration}]});
            let v = book(&format!(":mark[{word} {word} {word}]"), config);
            let set = lines(&v);
            assert_eq!(set.len(), 3);
            for (i, line) in set.iter().enumerate() {
                let band = &line.highlights()[0];
                let lead = decoration == "clone" || i == 0;
                let end = decoration == "clone" || i == 2;
                let [left, right] = if direction == "rtl" { [end, lead] } else { [lead, end] };
                let r = run(&[line], word);
                let a = r.start - if left { 4. } else { 0. };
                let b = r.start + r.advance + if right { 4. } else { 0. };
                assert!(
                    (band.bounds.x - a).abs() < 1e-6 && (band.bounds.right() - b).abs() < 1e-6,
                    "{word} {decoration} {i}: {:?} vs {a}..{b}",
                    band.bounds
                );
                let curves = |x: f64| {
                    band.path.iter().filter(|p| matches!(p,PathElement::Quad(c,_) if (c.x-x).abs()<1e-6)).count()
                };
                assert_eq!([curves(a), curves(b)], [2 * usize::from(left), 2 * usize::from(right)]);
            }
        }
    }
}
