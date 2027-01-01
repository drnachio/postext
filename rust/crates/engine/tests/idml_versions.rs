//! The versions of a book as the conditional text of an InDesign document,
//! and its variables as text variables.
#![cfg(feature = "publication")]
#[path = "common/pages.rs"]
mod pages;

use postext_engine::{
    CancellationToken, ExportOptions, Snapshot,
    publication::idml::{self, Layout, LineBreaks, TextMode, every_version},
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const TEXT: &str = "# Lantern

Call :when[900 123 456]{region=eu}:when[1-800-555-0100]{region=us} for help with :var{product}.

:::when{audience=teacher}
Start with the diagram before the definition.
:::
:::otherwise
Try the exercise before you read on.
:::

:::when{audience=teacher and region=us}
Grade the answers with the state rubric.
:::

- One for all
- One for teachers :when[only]{audience=teacher}

:::when{audience=teacher}
- A point of theirs
:::

## Notes for teachers {when=\"audience=teacher\"}

Keep the key with $x^2$ apart.

## End

Everyone reads this line.
";

fn config() -> Value {
    json!({
        "conditions":{
            "axes":{
                "audience":{"values":["student","teacher"],"label":"Audience",
                    "labels":{"student":"Student","teacher":"Teacher"},"color":"#c0392b"},
                "region":{"values":["eu","us"],"label":"Region"}},
            "variants":{"student-eu":{"audience":"student","region":"eu"},
                "teacher-us":{"audience":"teacher","region":"us"}},
            "active":"student-eu"},
        "variables":{"product":"Magic *Lantern*"}
    })
}

fn view(all: bool, more: Value) -> Snapshot {
    let mut config = config();
    if let Some(more) = more.as_object() {
        config.as_object_mut().unwrap().extend(more.clone());
    }
    assert!(!all || every_version(&mut config));
    pages::view(TEXT, config, &[])
}

fn export(view: &Snapshot, text: TextMode, line_breaks: LineBreaks) -> (Vec<u8>, Vec<String>) {
    let mut options = ExportOptions { embed_fonts: false, ..Default::default() };
    options.idml.text = text;
    options.idml.line_breaks = line_breaks;
    let made = Layout::from_snapshot(view).unwrap().export(&options, &CancellationToken::new(), |_| {}).unwrap();
    (made.bytes, made.diagnostics.iter().map(|d| d.code.to_string()).collect())
}

struct Files {
    map: String,
    stories: Vec<String>,
}

/// The parts of a package, each well formed and with its own identifiers.
fn files(bytes: &[u8]) -> Files {
    let package = idml::Package::open(bytes).unwrap();
    let mut ids = BTreeMap::new();
    let mut out = Files { map: String::new(), stories: vec![] };
    for path in package.names().filter(|n| n.ends_with(".xml")) {
        let part = package.text(path).unwrap().unwrap();
        for node in roxmltree::Document::parse(&part).unwrap().descendants() {
            if let Some(id) = node.attribute("Self") {
                *ids.entry(id.to_owned()).or_insert(0) += 1;
            }
        }
        if path == "designmap.xml" {
            out.map = part
        } else if path.starts_with("Stories/") {
            out.stories.push(part)
        }
    }
    assert!(ids.values().all(|n| *n == 1), "{:?}", ids.iter().filter(|e| *e.1 > 1).collect::<Vec<_>>());
    out
}

/// The words under each set of conditions, and whether they are hidden.
fn words(stories: &[String]) -> BTreeMap<(String, bool), String> {
    let mut out = BTreeMap::<_, String>::new();
    for story in stories {
        for range in roxmltree::Document::parse(story).unwrap().descendants() {
            if !range.has_tag_name("CharacterStyleRange") {
                continue;
            }
            let hidden = range.ancestors().any(|n| n.has_tag_name("HiddenText"));
            let text = out.entry((range.attribute("AppliedConditions").unwrap_or_default().to_owned(), hidden));
            let text = text.or_default();
            for part in range.children() {
                match part.tag_name().name() {
                    "Content" => text.push_str(&part.text().unwrap_or_default().replace(['\u{a0}', '\u{2028}'], " ")),
                    "TextVariableInstance" => text.push_str(part.attribute("ResultText").unwrap()),
                    "Br" => text.push('¶'),
                    "Properties" | "HiddenText" => (),
                    _ => text.push('◆'),
                }
            }
        }
    }
    out
}

#[test]
fn each_version_stands_under_its_conditions() {
    let view = view(true, json!({}));
    for text in [TextMode::Thread, TextMode::Frames] {
        for breaks in [LineBreaks::Keep, LineBreaks::Reflow] {
            let (bytes, codes) = export(&view, text, breaks);
            assert!(codes.is_empty(), "{codes:?}");
            let made = files(&bytes);
            let words = words(&made.stories);
            let under = |name: &str, hidden: bool| {
                assert!(!words.contains_key(&(name.into(), !hidden)), "{name}");
                words.get(&(name.into(), hidden)).cloned().unwrap_or_default()
            };
            assert_eq!(under("Condition/Region%253a%20eu", false), "900 123 456");
            assert_eq!(under("Condition/Region%253a%20us", true), "1-800-555-0100");
            let student = under("Condition/Audience%253a%20Student", false);
            assert!(student.contains("Try the exercise") && !student.contains("diagram"), "{student}");
            let both = under("Condition/audience=teacher%20and%20region=us", true);
            assert!(both.contains("Grade the answers"), "{both}");
            // The mark of an item, a heading and a formula go with their text.
            let teacher = under("Condition/Audience%253a%20Teacher", true);
            for part in ["diagram before", "only", "•", "A point of theirs", "Notes for teachers", "Keep the key", "◆"]
            {
                assert!(teacher.contains(part), "{part}: {teacher}");
            }
            assert_eq!(teacher.matches('•').count(), 1, "{teacher}");
            let every = under("", false);
            assert!(every.contains("Everyone reads") && every.contains("Magic Lantern"), "{every}");
            for part in ["diagram", "rubric", "exercise", "theirs", "◆"] {
                assert!(!every.contains(part), "{part}: {every}");
            }
            if text == TextMode::Thread {
                assert!(teacher.contains('¶'), "{teacher}");
            }
        }
    }
}

#[test]
fn the_design_map_tells_the_axes_and_the_versions() {
    let made = files(&export(&view(true, json!({})), TextMode::Thread, LineBreaks::Keep).0);
    let map = roxmltree::Document::parse(&made.map).unwrap();
    let all = |name: &str| map.descendants().filter(|n| n.has_tag_name(name)).collect::<Vec<_>>();
    let conditions: Vec<_> =
        all("Condition").iter().map(|c| (c.attribute("Name").unwrap(), c.attribute("Visible").unwrap())).collect();
    assert_eq!(
        conditions,
        [
            ("Audience: Student", "true"),
            ("Audience: Teacher", "false"),
            ("Region: eu", "true"),
            ("Region: us", "false"),
            ("audience=teacher and region=us", "false")
        ]
    );
    let color: Vec<_> = all("IndicatorColor")[1].children().filter_map(|n| n.text()).collect();
    assert_eq!(color, ["192", "57", "43"]);
    let sets: Vec<_> = all("ConditionSet")
        .iter()
        .map(|s| {
            let shown = s.descendants().filter(|n| n.attribute("type") == Some("boolean")).filter_map(|n| n.text());
            (s.attribute("Name").unwrap(), shown.collect::<Vec<_>>().join(" "))
        })
        .collect();
    assert_eq!(
        sets,
        [("student-eu", "true false true false false".into()), ("teacher-us", "false true false true true".into())]
    );
    assert_eq!(all("ConditionalTextPreference")[0].attribute("ActiveConditionSet"), Some("ConditionSet/student-eu"));
}

#[test]
fn a_variable_is_a_text_variable_unless_it_follows_an_axis() {
    let plain = json!({"variables":{"product":"Lantern"}});
    for all in [true, false] {
        let (bytes, codes) = export(&view(all, plain.clone()), TextMode::Thread, LineBreaks::Keep);
        assert!(codes.is_empty(), "{codes:?}");
        let made = files(&bytes);
        assert!(
            made.map.contains(r#"VariableType="CustomTextType"><CustomTextVariablePreference Contents="Lantern"/>"#)
        );
        let story = made.stories.concat();
        assert!(
            story.contains(r#"Name="product" ResultText="Lantern" AssociatedTextVariable="dTextVariablenproduct"/>"#)
        );
        assert_eq!(made.map.contains("<Condition "), all);
        assert_eq!(story.contains("diagram"), all);
        assert_eq!(story.contains("AppliedConditions"), all);
    }
    let follows = json!({"variables":{"product":{"$by":"region","eu":"Lantern EU","us":"Lantern US"}}});
    let (bytes, codes) = export(&view(true, follows), TextMode::Thread, LineBreaks::Keep);
    assert_eq!(codes, ["variable.byAxis"]);
    let story = files(&bytes).stories.concat();
    assert!(!story.contains("TextVariableInstance") && story.contains("EU"));
}

#[test]
fn an_import_gets_the_versions_back() {
    let options = idml::import::Options { layout: Some(idml::import::Layout::Flow), ..Default::default() };
    for text in [TextMode::Thread, TextMode::Frames] {
        let (bytes, _) = export(&view(true, json!({"variables":{"product":"Lantern"}})), text, LineBreaks::Keep);
        let book = idml::Document::read(&bytes).unwrap().import(&options).unwrap();
        let made = &book.config["conditions"];
        let mut axes = config()["conditions"]["axes"].clone();
        axes["audience"].as_object_mut().unwrap().shift_remove("color");
        assert_eq!(made["axes"], axes);
        assert_eq!(made["variants"], config()["conditions"]["variants"]);
        assert_eq!(made["active"], "student-eu");
        assert_eq!(book.config["variables"], json!({"product":"Lantern"}));
        let words = book.chapters.iter().map(|c| &*c.markdown).collect::<Vec<_>>().join("\n");
        for part in [
            ":when[900 123 456]{region=eu}",
            ":when[1-800-555-0100]{region=us}",
            ":::when{audience=teacher}\nStart with the diagram before the definition.\n:::",
            ":::when{audience=student}\nTry the exercise",
            ":::when{audience=teacher and region=us}\nGrade the answers",
            ":var{product}",
        ] {
            assert!(words.contains(part), "{part}\n{words}");
        }
        assert!(words.contains("\nEveryone reads this line."), "{words}");
    }
}

#[test]
fn the_background_disappears_only_if_the_whole_box_is_conditional() {
    let mut c = config();
    c["calloutStyles"] = json!([{"id":"note","backgroundEnabled":true,
        "background":{"hex":"#ffeecc","model":"hex"}}]);
    assert!(every_version(&mut c));
    let input = "Opening.\n\n::::when{audience=teacher}\n:::callout{type=note}\nPrivate note.\n:::\n::::\n\nMiddle.\n\n:::callout{type=note}\nRead :when[this]{audience=teacher} part.\n:::\n\nEnd.";
    let view = pages::view(input, c, &[]);
    for mode in [LineBreaks::Keep, LineBreaks::Reflow] {
        let f = files(&export(&view, TextMode::Thread, mode).0);
        let mut boxes = Vec::new();
        for story in &f.stories {
            let d = roxmltree::Document::parse(story).unwrap();
            for frame in d.descendants().filter(|n| n.has_tag_name("TextFrame")) {
                let range = frame.parent().unwrap();
                assert!(range.has_tag_name("CharacterStyleRange"));
                boxes.push((
                    range.attribute("AppliedConditions").unwrap_or_default().to_owned(),
                    range.ancestors().any(|n| n.has_tag_name("HiddenText")),
                ));
            }
        }
        assert_eq!(boxes, [("Condition/Audience%253a%20Teacher".into(), true), ("".into(), false)]);
    }
}

#[test]
fn indesign_can_reopen_labels_with_a_colon_a_percent_sign_and_a_space() {
    let mut c = config();
    c["conditions"]["axes"]["audience"]["labels"]["teacher"] = "Équipe: 50%".into();
    assert!(every_version(&mut c));
    let view = pages::view(TEXT, c, &[]);
    let (data, _) = export(&view, TextMode::Thread, LineBreaks::Keep);
    let made = files(&data);
    let id = "Condition/Audience%3a Équipe%3a 50%25";
    let map = roxmltree::Document::parse(&made.map).unwrap();
    let cond = map
        .descendants()
        .find(|n| n.has_tag_name("Condition") && n.attribute("Name") == Some("Audience: Équipe: 50%"))
        .unwrap();
    assert_eq!(cond.attribute("Self"), Some(id));
    assert!(map.descendants().any(|n| n.has_tag_name("ListItem") && n.text() == Some(id)));
    let token = "Condition/Audience%253a%20Équipe%253a%2050%2525";
    let mut count = 0;
    for s in &made.stories {
        let doc = roxmltree::Document::parse(s).unwrap();
        for r in doc.descendants().filter(|n| n.attribute("AppliedConditions") == Some(token)) {
            let paragraph = r.ancestors().find(|n| n.has_tag_name("ParagraphStyleRange")).unwrap();
            let hidden = paragraph.parent().unwrap();
            assert!(hidden.has_tag_name("HiddenText"), "{s}");
            let outer = hidden.ancestors().find(|n| n.has_tag_name("ParagraphStyleRange")).unwrap();
            for key in ["AppliedParagraphStyle", "SpaceBefore", "LeftIndent"] {
                assert_eq!(paragraph.attribute(key), outer.attribute(key));
            }
            count += 1;
        }
    }
    assert!(count > 3);
    let doc = idml::Document::read(&data).unwrap();
    let runs = doc.stories.values().flat_map(|story| &story.paragraphs).flat_map(|p| &p.runs);
    assert!(runs.into_iter().any(|r| r.conditions.iter().any(|c| c == id)));
}

#[test]
fn switching_conditions_does_not_grade_an_exercise_again() {
    let source =
        ":when[Teacher notes]{audience=teacher}\n\n:::exercise\nWhich one?\n\n- [x] Correct\n- [ ] Other\n:::\n";
    for active in ["teacher-us", "student-eu"] {
        let mut cfg = config();
        cfg["conditions"]["active"] = active.into();
        let single = pages::view(source, cfg.clone(), &[]);
        let code = "exercise.byAudience";
        let warnings = |view: &Snapshot| export(view, TextMode::Thread, LineBreaks::Keep).1;
        assert!(!warnings(&single).iter().any(|w| w == code));
        assert!(every_version(&mut cfg));
        let all = pages::view(source, cfg.clone(), &[]);
        assert!(!all.exercises().all().is_empty());
        assert_eq!(warnings(&all).iter().filter(|w| *w == code).count(), 1);
        let plain = pages::view(TEXT, cfg, &[]);
        assert!(!warnings(&plain).iter().any(|w| w == code));
    }
}

#[test]
fn list_markers_and_both_math_objects_stay_with_the_hidden_audience() {
    let source = "Shown.\n\n:::when{audience=teacher}\n- Hidden item with $x^2$ formula\n- Second hidden\n\n$$z=3$$\n:::\n\nAfter.\n";
    let mut config =
        json!({"conditions":{"axes":{"audience":{"values":["student","teacher"]}},"active":{"audience":"student"}}});
    assert!(every_version(&mut config));
    let book = pages::view(source, config, &[]);
    for mode in [TextMode::Thread, TextMode::Frames] {
        let (bytes, _) = export(&book, mode, LineBreaks::Keep);
        let runs = words(&files(&bytes).stories);
        let teacher = &runs[&("Condition/audience%253a%20teacher".into(), true)];
        let active = &runs[&(String::new(), false)];
        assert!(teacher.contains("Hidden item") && teacher.contains("Second hidden"), "{runs:?}");
        assert_eq!(teacher.matches('•').count(), 2, "{runs:?}");
        assert_eq!(teacher.matches('◆').count(), 2, "{runs:?}");
        assert!(active.contains("Shown.") && active.contains("After."), "{runs:?}");
        assert!(!active.contains(['•', '◆']) && !active.contains("hidden"), "{runs:?}");
    }
}

#[test]
fn a_continuation_pairs_the_first_verso_with_its_recto() {
    let start = json!({"pageIndexOffset":57,"pageNumbering":{"startAt":58}});
    let config =
        json!({"page":{"margins":{"mirror":true,"left":{"value":25,"unit":"mm"},"right":{"value":10,"unit":"mm"}}}});
    let doc = pages::document(&"Page text, one line.\n\n".repeat(146), config, &[])
        .with_start(postext_engine::BookStart::read(&start).as_ref());
    let book = pages::engine().compose(&doc).unwrap();
    let (bytes, _) = export(&book, TextMode::Thread, LineBreaks::Keep);
    let entries = postext_compress::unzip(&bytes, 16 << 20).unwrap();
    let mut found = false;
    for entry in entries.iter().filter(|e| e.name.starts_with(b"Spreads/")) {
        let s = std::str::from_utf8(&entry.data).unwrap();
        let xml = roxmltree::Document::parse(s).unwrap();
        let pages: Vec<_> = xml.descendants().filter(|n| n.has_tag_name("Page")).collect();
        if pages.first().and_then(|n| n.attribute("Name")) != Some("58") {
            continue;
        }
        let left = |i: usize| {
            pages[i].attribute("ItemTransform").unwrap().split_whitespace().nth(4).unwrap().parse::<f64>().unwrap()
        };
        assert_eq!(pages.len(), 2, "{s}");
        assert_eq!(pages[1].attribute("Name"), Some("59"));
        assert!(left(0) < 0. && left(1) == 0.);
        found = true;
    }
    assert!(found, "missing the first spread");
}

fn classroom(active: &str) -> Value {
    json!({
        "conditions":{
            "axes":{"audience":{"values":["student","teacher"],
                "labels":{"student":"Learners","teacher":"Teachers"}}},
            "variants":{"book":{"audience":"student"},"key":{"audience":"teacher"}},
            "active":active},
        "variables":{"edition":{"$by":"audience","student":"Learners","teacher":"Teachers"}}
    })
}

const LESSON: &str = "The :var{edition} edition.\n\n\
:::exercise\nWhich one floats?\n\n- [ ] A stone\n- [x] A cork\n:::\n\n\
:::exercise\nFill the gap.\n\nA stone is [[denser]] than water.\n:::\n\n\
:::exercise{type=\"truefalse\"}\nTrue or false?\n\n- [x] Ice floats.\n- [ ] An anvil floats.\n:::\n";

#[test]
fn a_shared_heading_between_teacher_passages_stays_visible_to_both_audiences() {
    let mut cfg = classroom("key");
    let source = format!(
        "Before.\n\n:::when{{audience=teacher}}\nStaff only.\n:::\n\n## Check your work\n\n\
         Read the question. :when[Compare the answers.]{{audience=teacher}}\n\n{LESSON}"
    );
    assert!(every_version(&mut cfg));
    let book = pages::view(&source, cfg, &[]);
    let (data, codes) = export(&book, TextMode::Thread, LineBreaks::Keep);
    assert!(codes.iter().any(|c| c == "exercise.hiddenAnswers"), "{codes:?}");
    let doc = idml::Document::read(&data).unwrap();
    let runs = doc.stories.values().flat_map(|story| &story.paragraphs).flat_map(|p| &p.runs);
    let heading = runs
        .filter(|r| {
            r.content.iter().any(|part| matches!(part, idml::story::Inline::Text { text } if text.contains("Check")))
        })
        .collect::<Vec<_>>();
    assert_eq!(heading.len(), 1);
    let ids = &heading[0].conditions;
    assert_eq!(ids.len(), 2);
    assert_ne!(ids[0], ids[1]);
    assert!(ids.iter().all(|id| doc.design.conditions.contains_key(id)));
    let opt = idml::import::Options {
        layout: Some(idml::import::Layout::Flow),
        conditions: idml::import::Conditions::Visible,
        ..Default::default()
    };
    let result = doc.import(&opt).unwrap();
    let body = result.chapters.into_iter().map(|chapter| chapter.markdown).collect::<String>();
    assert!(body.contains("Check your work") && body.contains("Read the question."), "{body}");
}

#[test]
fn an_audience_switch_replaces_the_key_and_its_paint_without_copying_the_prompt() {
    for active in ["book", "key"] {
        let mut cfg = classroom(active);
        let teacher = active == "key";
        let single = pages::view(LESSON, cfg.clone(), &[]);
        let make = |v: &Snapshot| export(v, TextMode::Thread, LineBreaks::Keep);
        let (one, codes) = make(&single);
        assert!(!codes.iter().any(|c| c == "exercise.byAudience"));
        let one = files(&one);
        assert!(!one.map.contains("Condition/audience"));
        assert_eq!(one.stories.join("").contains("denser"), teacher);

        assert!(every_version(&mut cfg));
        let all = pages::view(LESSON, cfg, &[]);
        assert_eq!(all.exercises().all().len(), 3);
        let (bytes, codes) = make(&all);
        assert!(!codes.iter().any(|c| c == "exercise.byAudience" || c == "variable.byAxis"), "{codes:?}");
        let xml = files(&bytes);
        let words = words(&xml.stories);
        let key = "Condition/audience%253a%20Teachers";
        let pupil = "Condition/audience%253a%20Learners";
        let marked = |who: &str, hidden| words.get(&(who.to_owned(), hidden)).map(String::as_str).unwrap_or_default();
        let correct = marked(key, !teacher);
        let blank = marked(pupil, teacher);
        assert!(correct.contains("denser") && correct.contains("Teachers"), "{words:?}");
        assert!(!blank.contains("denser") && blank.contains("Learners"), "{words:?}");
        assert!(!marked("", false).contains("denser"));
        assert!(marked(key, teacher).is_empty() && marked(pupil, !teacher).is_empty());
        assert_eq!(xml.stories.join("").matches(">cork<").count(), 1);
        let mut objects = [0, 0];
        for s in &xml.stories {
            let doc = roxmltree::Document::parse(s).unwrap();
            for node in doc.descendants().filter(|n| n.has_tag_name("Rectangle")) {
                let Some(mark) = node.parent().unwrap().attribute("AppliedConditions") else { continue };
                let index = if mark == key {
                    0
                } else {
                    assert_eq!(mark, pupil);
                    1
                };
                objects[index] += 1;
                assert_eq!(
                    node.ancestors().any(|p| p.has_tag_name("HiddenText")),
                    if index == 0 { !teacher } else { teacher }
                );
                assert!(node.children().any(|n| n.has_tag_name("AnchoredObjectSetting")));
            }
        }
        assert_eq!(objects, [3, 2], "{words:?}");
        assert_eq!(make(&all).0, bytes);
    }
}

#[test]
fn the_answer_brings_its_own_condition_even_without_a_when_directive() {
    let source = ":::exercise\nWhich one floats?\n\n- [x] A cork\n- [ ] A stone\n:::\n";
    for active in ["book", "key"] {
        let mut cfg = classroom(active);
        cfg.as_object_mut().unwrap().remove("variables");
        assert!(every_version(&mut cfg));
        let v = pages::view(source, cfg, &[]);
        let exported = |text, lines| {
            let (bytes, codes) = export(&v, text, lines);
            let xml = files(&bytes);
            assert!(xml.map.contains("Condition/audience"));
            (xml.stories.join(""), codes)
        };
        let (joined, codes) = exported(TextMode::Thread, LineBreaks::Keep);
        assert!(codes.iter().any(|c| c == "exercise.hiddenAnswers"), "{codes:?}");
        assert!(joined.contains("Condition/audience%253a%20Teachers"));
        for (text, breaks) in [(TextMode::Frames, LineBreaks::Keep), (TextMode::Thread, LineBreaks::Reflow)] {
            let (joined, codes) = exported(text, breaks);
            assert!(codes.iter().any(|c| c == "exercise.byAudience"), "{codes:?}");
            assert!(!codes.iter().any(|c| c == "exercise.hiddenAnswers"));
            assert!(!joined.contains("AppliedConditions="));
        }
    }
}

#[test]
fn an_unpaired_table_or_a_longer_edition_warns_instead_of_switching_only_some_answers() {
    let table = ":::exercise\nFill the column.\n\n| Country | Capital |\n| --- | --- |\n| France | [[Paris]] |\n| Italy | [[Rome]] |\n\nSpain has [[Madrid]].\n:::\n";
    for active in ["book", "key"] {
        for extra in [table, ""] {
            let mut cfg = classroom(active);
            if extra.is_empty() {
                cfg["variables"]["edition"]["teacher"] = "The longer edition for the teaching staff ".repeat(20).into();
            }
            assert!(every_version(&mut cfg));
            let v = pages::view(&format!("{LESSON}\n{extra}"), cfg, &[]);
            let (bytes, codes) = export(&v, TextMode::Thread, LineBreaks::Keep);
            assert!(codes.iter().any(|c| c == "exercise.byAudience"), "{extra} {codes:?}");
            assert!(codes.iter().any(|c| c == "variable.byAxis"));
            assert!(!codes.iter().any(|c| c == "exercise.hiddenAnswers"));
            let joined = files(&bytes).stories.join("");
            assert!(!joined.contains("AppliedConditions="));
            assert_eq!(joined.contains("denser"), active == "key");
        }
    }
}
