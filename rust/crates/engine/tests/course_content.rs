//! A course package has the words, the players and the answers of its book.
#![cfg(feature = "course")]
use postext_compress::unzip;
use postext_engine::{
    CancellationToken, Chapter, Document, Engine, ExportOptions, Format, OpenOptions, publication::course::CourseLayout,
};
use serde_json::{Value, json};
use std::sync::Arc;

const ROMAN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
const PNG: &[u8] = include_bytes!("../../../../packages/postext-idml/corpus/pictures/lamp.png");
const MOVIE: &str = "https://example.org/reel.mp4";

/// Every document of the course, one after the other.
fn course(layout: CourseLayout, locale: &str, text: &str, config: Value) -> String {
    let poster = json!({"id":"reel","typeId":"figure","kind":"video","title":"Reel","altText":"A lamp",
        "video":{"source":"file","url":MOVIE,
            "poster":{"width":120,"height":80,"format":"png","fileId":"lamp.png"}}});
    let mut bare = poster.clone();
    bare["id"] = "bare".into();
    bare["video"].as_object_mut().unwrap().remove("poster");
    let manifest = json!({"name":"Atlas","version":1,"id":"atlas","configVersion":postext_engine::CONFIG_VERSION,
        "locale":locale,"markdown":"one.md","config":config,"resources":[poster, bare]});
    let files = [("lamp.png".into(), Arc::from(PNG))].into();
    let book = OpenOptions::default().from_parts(manifest, vec![Chapter::new("one.md", "", text)], files).unwrap();
    let mut engine = Engine::new();
    for name in ["EB Garamond", "Open Sans"] {
        engine.register_font(name, ROMAN).unwrap();
    }
    let mut options = ExportOptions { embed_fonts: false, ..Default::default() };
    options.course.layout = layout;
    let view = engine.compose(&book).unwrap();
    let made = view.export_with(Format::Scorm, &options, &CancellationToken::new(), |_| {}).unwrap();
    let files = unzip(&made.bytes, 8_000_000).unwrap();
    files.into_iter().filter(|f| f.name.ends_with(b"html")).map(|f| String::from_utf8(f.data).unwrap()).collect()
}
/// The text without its marks.
fn words(html: &str) -> String {
    html.split('<').filter_map(|part| part.split_once('>')).map(|(_, text)| text).collect()
}
const LAYOUTS: [CourseLayout; 2] = [CourseLayout::Fixed, CourseLayout::Reflowable];

#[test]
fn a_part_without_a_page_keeps_its_title() {
    let config = json!({"parts":{"page":false}});
    let html = course(
        CourseLayout::Reflowable,
        "en",
        ":::part{number=\"I\" title=\"The coast\"}\n:::\n\n# Tides\n\nWater.",
        config,
    );
    assert!(words(&html).contains("The coast"), "{html}");
}

#[test]
fn a_movie_plays_in_both_layouts() {
    for layout in LAYOUTS {
        let html = course(layout, "en", "Before.\n\n::resource{id=\"reel\"}\n\nAfter.", json!({}));
        let player = html.split_once("<video ").expect("player").1.split_once("</video>").unwrap().0;
        assert!(player.contains(MOVIE) && player.contains("A lamp"), "{player}");
        // The still of a fixed page is in the drawing below the player.
        assert_eq!(player.contains("poster="), layout == CourseLayout::Reflowable);
        assert_eq!(html.matches("<video ").count(), 1);
        let html = course(layout, "en", "::resource{id=\"bare\"}", json!({}));
        assert_eq!(html.matches("<video ").count(), 1, "a film without a still");
    }
}

#[test]
fn operations_side_by_side_are_read_one_after_the_other() {
    let text = ":::exercise{type=arithmetic}\nWork these out.\n\n- 45 + 28\n- 63 + 19\n:::";
    let html = words(&course(CourseLayout::Reflowable, "en", text, json!({})));
    let plain: String = html.chars().filter(|c| c.is_ascii_digit() || *c == '+').collect();
    assert!(plain.contains("45+2863+19"), "{plain}");
}

#[test]
fn the_key_of_an_exercise_opens_with_its_solution() {
    let text = ":::exercise\nPick one.\n\n- [x] Moss\n- [ ] Wolf\n\n:::solution\nMoss has no legs.\n:::\n:::";
    let html = course(CourseLayout::Reflowable, "en", text, json!({}));
    let key = html.split_once("<details class=\"pt-ex-static\"").expect("key").1.split_once("</details>").unwrap().0;
    assert!(key.contains("Moss has no legs."), "{key}");
}

#[test]
fn the_language_of_a_course_is_a_standard_tag() {
    let html = course(CourseLayout::Reflowable, "en-us", "# Tides\n\nWater.", json!({}));
    assert!(html.contains("lang=\"en-US\"") && !html.contains("lang=\"en-us\""), "{html}");
}

#[test]
fn the_words_to_sort_do_not_stand_in_their_group() {
    let text = ":::exercise{type=sort}\nSort them.\n\n- Hair: sheep, rabbit\n- Feathers: stork\n:::";
    let html = course(CourseLayout::Reflowable, "en", text, json!({}));
    for word in ["sheep", "rabbit", "stork"] {
        assert_eq!(html.matches(&format!(">{word}</span>")).count(), 1, "{html}");
    }
}

#[test]
fn a_box_for_the_sign_of_a_statement_takes_an_answer() {
    let config = json!({"exerciseStyles":[{"id":"signs","trueFalse":{"look":"bracket"}}]});
    let text =
        ":::exercise{type=true-false style=signs}\nRight or wrong?\n\n- [x] Moss is a plant.\n- [ ] A wolf flies.\n:::";
    for layout in LAYOUTS {
        let html = course(layout, "en", text, config.clone());
        assert_eq!(html.matches("data-pt-slot=\"tf1\"").count(), 1, "{html}");
        assert!(!html.contains("data-pt-slot=\"tf1t\""));
    }
}

#[test]
fn a_blank_keeps_the_reading_over_it() {
    let text = ":::exercise{type=gaps}\nWrite the word.\n\n1. It is [[{木|mu}]].\n:::";
    let html = course(CourseLayout::Reflowable, "en", text, json!({}));
    let over = html.split_once("<ruby><span class=\"pt-ex-slot\"").expect("ruby").1;
    assert!(over.split_once("</ruby>").unwrap().0.contains("<rt>mu</rt>"), "{over}");
}

#[test]
fn a_frame_of_a_page_is_read_with_its_title() {
    let mm = |value: u32| json!({"value":value,"unit":"mm"});
    let frame = json!({"name":"box","width":mm(60),"height":mm(40),"style":"note",
        "placement":{"anchor":{"to":"container","edge":"top-left"},"offset":{"x":mm(5),"y":mm(5)}}});
    let config = json!({"pageTemplates":[{"id":"p","area":"trim","frames":[frame]}],"calloutStyles":[{"id":"note"}]});
    let text = "::::page{template=p}\n:::frame{slot=box title=\"Read and answer\"}\nWhere is the tap?\n:::\n::::";
    for layout in LAYOUTS {
        let html = words(&course(layout, "en", text, config.clone()));
        let html = html.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(html.contains("Read and answer Where is the tap?"), "{html}");
    }
}

#[test]
fn a_box_whose_design_sets_its_words_keeps_its_drawing() {
    let element = json!({"id":"t","kind":"text","content":"{boxText}"});
    let design = json!({"enabled":true,"setsContent":true,"slot":{"elements":[element]}});
    let config = json!({"calloutStyles":[{"id":"trace","design":design}]});
    let html = course(CourseLayout::Reflowable, "en", ":::callout{style=trace}\nmoon\n:::", config);
    let picture = html.split_once("<img class=\"pt-callout-drawing\"").expect("drawing").1.split_once('>').unwrap().0;
    assert!(picture.contains("alt=\"moon\"") && picture.contains(".svg"), "{picture}");
    assert!(!words(&html).contains("moon"), "{html}");
}

#[test]
fn the_clues_of_a_crossword_stand_under_their_direction() {
    let text = ":::exercise{type=crossword}\nFill in the grid.\n\n- OCTOPUS: Eight arms\n- SHARK: Many teeth\n\
        - CRAB: Goes sideways\n- WHALE: The largest\n- CORAL: Builds a reef\n- SEAL: Barks\n:::";
    let html = course(CourseLayout::Reflowable, "en", text, json!({}));
    let read = words(&html);
    let (across, down) = read.split_once("Across").expect("across").1.split_once("Down").expect("down");
    let clues = ["Eight arms", "Many teeth", "Goes sideways", "The largest", "Builds a reef", "Barks"];
    for clue in clues {
        assert!(across.contains(clue) || down.contains(clue), "{clue}: {read}");
    }
    assert!(across.contains("Eight arms") && down.contains("Many teeth"), "{read}");
}

#[test]
fn a_hidden_title_is_read_with_its_number() {
    let config = json!({"headings":{"levels":[{"level":1,"hidden":true,"numberingTemplate":"{1}."}]}});
    let html = course(CourseLayout::Reflowable, "en", "# Tides\n\nWater.", config);
    let title = html.split_once("<h1").expect("title").1.split_once("</h1>").unwrap().0;
    assert!(title.contains("pt-hidden") && title.contains("1. Tides"), "{title}");
}

#[test]
fn a_fixed_course_has_every_page_of_its_book() {
    let mut engine = Engine::new();
    for name in ["EB Garamond", "Open Sans"] {
        engine.register_font(name, ROMAN).unwrap();
    }
    let mut options = ExportOptions { embed_fonts: false, ..Default::default() };
    options.course.layout = CourseLayout::Fixed;
    // The second chapter starts on an odd page, after a blank one. The third
    // book has no text at all.
    for (texts, count) in
        [(vec!["# One\n\nText.", "# Two\n\nText."], 3), (vec!["# One", "# Two", ""], 4), (vec![""], 1)]
    {
        let own = texts.iter().enumerate().map(|(n, text)| Chapter::new(format!("{n}.md"), "", *text)).collect();
        let view = engine.compose(&Document::book("Atlas", "en", own, json!({})).unwrap()).unwrap();
        assert_eq!(view.page_count(), count);
        let made = view.export_with(Format::Scorm, &options, &CancellationToken::new(), |_| {}).unwrap();
        let files = unzip(&made.bytes, 8_000_000).unwrap();
        assert_eq!(files.iter().filter(|f| f.name.starts_with(b"content/pages/")).count(), count, "{texts:?}");
    }
}

#[test]
fn an_empty_sentence_to_order_has_no_score() {
    let text = ":::exercise{type=scramble}\nPut the words in order.\n\n- /\n:::";
    let html = course(CourseLayout::Reflowable, "en", text, json!({}));
    assert!(html.contains("\"kind\":\"scramble\"") && !html.contains("\"points\""), "{html}");
}
