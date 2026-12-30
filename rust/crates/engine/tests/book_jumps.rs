//! A chapter host transfers plain source and cursors to another session.
//! The two sessions share neither fonts nor handles.
#[path = "common/pages.rs"]
mod pages;
use postext_engine::{BookContext, CONFIG_VERSION, Chapter, Error, OpenOptions, Session};
use serde_json::{Value, json};

const TARGET: &str = "::::page{template=last id=late}\n::::\n";

fn open(text: &str, context: Value, donor: Option<&str>) -> Session {
    let px = |n| json!({"unit":"px","value":n});
    let place = json!({"anchor":{"to":"trim","edge":"top-left"},"offset":{"x":px(50),"y":px(50)}});
    let first = json!({"name":"article","placement":place,"width":px(600),"height":px(120),"flow":true,
        "overflow":{"continueIn":"page:late#ending"}});
    let last = json!({"name":"ending","placement":place,"width":px(600),"height":px(1300)});
    let config = json!({
        "page":{"sizePreset":"custom","width":px(1200),"height":px(1700),"dpi":96},
        "pageTemplates":[{"id":"first","frames":[first]},{"id":"last","frames":[last]}],
        "layout":{"layoutType":"single"},
        "bodyText":{"fontFamily":"EB Garamond","fontSize":px(32),"lineHeight":px(40),
            "hyphenation":{"enabled":false},"firstLineIndent":px(0),"textAlign":"left"}
    });
    let mut chapters = vec![Chapter::new("chapter.md", "", text)];
    if let Some(source) = donor {
        chapters.push(Chapter::new("jump.md", "", source));
    }
    let names = if donor.is_some() { vec!["chapter.md", "jump.md"] } else { vec!["chapter.md"] };
    let project = json!({"version":2,"name":"X","id":"x","locale":"en","configVersion":CONFIG_VERSION,
         "chapters":names.into_iter().map(|name| json!({"file":name,"title":""})).collect::<Vec<_>>(),"config":config});
    let doc = OpenOptions::default().from_parts(project, chapters, Default::default()).unwrap();
    let doc = doc.with_context(Some(BookContext::from_value(context).unwrap()));
    pages::engine().session(doc).unwrap()
}

fn layout(h: &mut Session) -> Value {
    h.compose().unwrap().document_tree()
}

fn words(tree: &Value) -> Vec<&str> {
    tree["pages"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|p| p["floats"].as_array().into_iter().flatten())
        .filter(|b| b["type"] == "paragraph")
        .flat_map(|b| b["lines"].as_array().into_iter().flatten())
        .flat_map(|l| l["text"].as_str().unwrap().split_whitespace())
        .filter(|s| s.starts_with('w'))
        .collect()
}

fn send() -> (String, Value, Value, String) {
    let story = (0..180).map(|i| format!("w{i}")).collect::<Vec<_>>().join(" ");
    let text = format!(
        "---\ntitle: Test\n---\n\nBefore 🌍.\n\n::::page{{template=first}}\n{story} :anchor{{#end}} after[^b]\n::::\n\nText outside the story.\n\n[^b]: The note.\n"
    );
    let sender = layout(&mut open(&text, json!({"laterPageIds":{"late":5}}), None));
    let mut jump = sender["pendingJumps"][0].clone();
    assert!(jump.is_object(), "no transfer, {:?}", sender["contentWarnings"]);
    jump["chapter"] = 2.into();
    jump["fromChapter"] = 2.into();
    let source = jump["native"]["source"].take().as_str().unwrap().to_owned();
    (text, sender, jump, source)
}

#[test]
fn the_remaining_words_have_the_source_and_notes_of_the_sender() {
    let (text, sender, jump, source) = send();
    assert!(source.starts_with("::::page"));
    assert!(!source.contains("Text outside"));
    assert!(source.contains("[^b]: The note."));
    let receiver = layout(&mut open(TARGET, json!({"storyJumps":[jump]}), Some(&source)));
    let first = words(&sender);
    let next = words(&receiver);
    assert!(!first.is_empty() && !next.is_empty());
    let combined = first.into_iter().chain(next).collect::<Vec<_>>();
    assert_eq!(combined, (0..180).map(|i| format!("w{i}")).collect::<Vec<_>>());
    let offset = |pattern: &str| text[..text.find(pattern).unwrap()].encode_utf16().count();
    let block = receiver["pages"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|p| p["floats"].as_array().into_iter().flatten())
        .find(|b| b["type"] == "paragraph")
        .unwrap();
    assert_eq!(block["sourceChapter"], 2);
    let line = &block["lines"][0];
    assert_eq!(line["sourceStart"], offset(line["text"].as_str().unwrap().trim()));
    let anchor = receiver["anchors"].as_array().unwrap().iter().find(|a| a["id"] == "end").unwrap();
    assert_eq!(anchor["chapter"], 2);
    assert!(!sender["anchors"].as_array().into_iter().flatten().any(|a| a["id"] == "end"));
    let note = receiver["pages"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|p| p["floats"].as_array().into_iter().flatten())
        .find(|b| b["footnoteNote"] == "b")
        .unwrap();
    assert_eq!(note["sourceChapter"], 2);
    assert_eq!(note["sourceStart"], offset("The note."));
    assert!(note["lines"][0]["text"].as_str().unwrap().contains("The note."));
}

#[test]
fn a_mismatched_host_envelope_cannot_silently_discard_a_chapter() {
    let (_, _, mut jump, source) = send();
    for file in [None, Some("A regular chapter."), Some(format!("{source}\n\nNew section.").as_str())] {
        let mut h = open(TARGET, json!({"storyJumps":[jump]}), file);
        assert!(matches!(h.compose(), Err(Error::Manifest(_))));
    }
    jump["cut"]["child"] = 9999.into();
    let mut h = open(TARGET, json!({"storyJumps":[jump]}), Some(&source));
    assert!(matches!(h.compose(), Err(Error::Manifest(_))));
}
