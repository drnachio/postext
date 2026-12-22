use postext_engine::{
    Chapter, Document, Edit, Engine, Inline, Offset, Parser, Point, Source,
    comics::{Kind, Placement, Role, Script, Writing, balloon_text, parse_point},
};
use serde_json::json;

fn script(s: &str) -> Script {
    Script::parse(s).unwrap().unwrap()
}

fn visible(raw: &str, positions: impl Iterator<Item = usize>) -> String {
    let source = raw.encode_utf16().collect::<Vec<_>>();
    String::from_utf16(&positions.map(|i| source[i]).collect::<Vec<_>>()).unwrap()
}

#[test]
fn labels_continuations_comments_and_ranges_in_both_source_units() {
    let raw = "   ::: page  {split=\"30 | 80\" spread}\r\n<!-- 🌘\n::panel -->\n  ::panel{art=port}\r\n  アキ{aside #k join break=no style=say at=top-start to=\"2% 5%\" tail=left vertical}：　**Hi** <!--🛶-->💭\r\n  Go.\\\r\n\tHere!\r\nben: Fine.\r\n::panel{text}\n  # Closing\n\n  Plain.   \n:::\r\nnext";
    let c = script(raw);
    assert_eq!(c.kind, Kind::Page);
    assert_eq!(c.length, Offset::len_of(raw.strip_suffix("\nnext").unwrap()));
    assert_eq!(c.panels.len(), 2);
    assert_eq!(c.split.issues.len(), 1);
    assert_eq!(visible(raw, c.split_units(&c.split.tree.items[1].token)), "80");
    let p = &c.panels[0];
    assert_eq!(visible(raw, p.header.clone()), "::panel{art=port}");
    assert_eq!(p.items.len(), 2);
    let i = &p.items[0];
    assert_eq!(i.role, Role::Speech);
    assert_eq!(i.speaker(), Some("アキ"));
    assert_eq!(i.styles, ["aside"]);
    assert_eq!(i.style(), Some("say"));
    assert_eq!(i.properties.get("id"), Some("k"));
    assert!(i.properties.sources["aside"].is_empty());
    assert_eq!(i.properties.flag("join"), Some(true));
    assert_eq!(i.properties.flag("break"), Some(false));
    assert_eq!(i.placement(), Some(Placement::Keyword("top-start")));
    assert_eq!(i.target(), Some(Point::new(0.02, 0.05)));
    assert_eq!(i.tail(), Some("left"));
    assert_eq!(i.writing(), Some(Writing::Vertical));
    assert_eq!(i.text.value.as_ref(), "Hi 💭 Go.\u{2028}Here!");
    assert_eq!(visible(raw, (0..i.text.units()).map(|n| i.original(n).unwrap())), "Hi 💭\rGo.\\Here!");
    assert!(i.text.spans[0].marks.bold);
    assert!(c.panels[1].items.is_empty());
    assert_eq!(visible(raw, c.panels[1].text.clone().unwrap()), "  # Closing\n\n  Plain.");
}

#[test]
fn no_panel_inference_for_comments_code_or_prose() {
    for raw in [":::pages", ":::panel", "::: page after", ":::strip {a} }", "::panel", ":::\n:::page"] {
        assert!(Script::parse(raw).unwrap().is_none());
    }
    let raw = "~~~text\n:::page\n::panel\na: Example.\n:::\n~~~\n\n:::paragraphs\nA paragraph.\n:::\n";
    assert!(Document::markdown(raw).parse(0).unwrap().comics().next().is_none());
    assert!(script(":::strip\n<!-- ::panel\nA: X -->\n:::").panels.is_empty());
}

#[test]
fn recovery_keeps_stray_lines_and_inferred_split_insertions() {
    let s = ":::strip\n  Loose line\nnote: Outside\n::panel{text=no}\nsfx: Boom\n::panel\nX:  ";
    let c = script(s);
    assert!(!c.closed);
    assert_eq!(c.stray.len(), 2);
    assert_eq!(c.split.tree.to_string(), "* | *");
    assert_eq!(c.split_units(&c.split.tree.items[1].token), 8..8);
    let a = &c.panels[0].items;
    assert_eq!(a.len(), 3);
    assert_eq!(a[0].role, Role::Caption);
    assert!(a[0].label.is_empty());
    assert_eq!(a[1].role, Role::Note);
    assert!(a[0].stray && a[1].stray && !a[2].stray);
    assert_eq!(a[2].role, Role::Sound);
    let b = &c.panels[1].items[0];
    assert!(b.content.is_empty());
    assert_eq!(visible(s, b.source()), "X");
    let inferred = script(":::page\nα： hello\n:::");
    let p = &inferred.panels[0];
    assert!(p.header.is_empty() && p.items[0].stray);
}

#[test]
fn positioning_uses_a_single_coordinate_scale_and_preserves_flags() {
    for v in [".8 .2", "80,20", "80%, 20", "  80 %  20 %  "] {
        assert_eq!(parse_point(v), Some(Point::new(0.8, 0.2)));
    }
    assert_eq!(parse_point("1,1"), Some(Point::new(1., 1.)));
    assert_eq!(parse_point("-1.5, 1"), Some(Point::new(-0.015, 0.01)));
    for v in ["nan, 2", "2\t3", "1e-1,2", "..,3", "2, 1% x", "2,,3", "+3 4", "- 2,3"] {
        assert!(parse_point(v).is_none(), "{v}");
    }
    let c = script(
        ":::strip\n::panel\nA{a b rotate=-3° skew=7deg size=1.2× vertical mode=HORIZONTAL at=\"-25,110\"}: A.\nB{size=0 join=NO tail=up at=auto}: B.\n:::",
    );
    let a = &c.panels[0].items[0];
    assert_eq!(a.styles, ["a", "b"]);
    assert_eq!(a.style(), Some("a"));
    assert_eq!(a.rotation(), Some(-3.));
    assert_eq!(a.skew(), Some(7.));
    assert_eq!(a.size(), Some(1.2));
    assert_eq!(a.writing(), Some(Writing::Horizontal));
    assert_eq!(a.placement(), Some(Placement::At(Point::new(-0.25, 1.10))));
    let b = &c.panels[0].items[1];
    assert_eq!(b.properties.flag("join"), Some(false));
    assert!(b.size().is_none() && b.tail().is_none() && b.placement().is_none());
}

#[test]
fn code_and_break_rules_are_local_to_lettering() {
    let raw = "One `**x**`  \t\t z   \n  plus\\\r\n  \n  end";
    let t = balloon_text(raw);
    assert_eq!(t.value.as_ref(), "One **x** z plus\u{2028}end");
    assert_eq!(t.spans.len(), 1);
    assert_eq!(t.original(9), Some(11));
    assert!(Parser::snippet(raw, &json!({})).spans.iter().any(|s| s.role == Inline::Code));
    assert_eq!(balloon_text("X \\   \n  Z").value.as_ref(), "X \\ Z");
    let t = balloon_text("x  [go  home](url) $1+1$");
    assert!(t.spans.iter().any(|s| s.hyperlink() == Some("url")));
    assert!(t.spans.iter().any(|s| matches!(&s.role,Inline::Math(tex) if &**tex=="1+1")));
}

#[test]
fn projected_indices_restore_the_opening_word_and_following_panels() {
    let raw = "---\ntitle: Intro\n---\n\nAn :index[entry].\n\n:::page{split=\"15 | *\"}\n::panel\nx: :index[word] Hi!\n::panel{art=abc}\n星： **🌘**\n:::\n";
    let d = Document::markdown(raw);
    let parsed = d.parse(0).unwrap();
    let (index, script) = parsed.comics().next().unwrap();
    assert!(std::ptr::eq(script, parsed.comic(index).unwrap()));
    assert!(parsed.comic(0).is_none());
    let base = parsed.range(index).unwrap().start;
    assert_eq!(base.utf8, raw.find(":::page").unwrap());
    assert_eq!(visible(raw, script.split_units(&script.split.tree.items[0].token).map(|x| x + base.utf16)), "15");
    let word = &script.panels[0].items[0];
    assert_eq!(word.text.value.as_ref(), "word Hi!");
    assert_eq!(base.utf16 + word.content.start, Offset::len_of(raw.split("word").next().unwrap()).utf16);
    let moon = &script.panels[1].items[0];
    let u = base.utf16 + moon.original(0).unwrap();
    assert_eq!(d.chapter(0).unwrap().source.at_utf16(u).unwrap().utf8, raw.find("🌘").unwrap());
    assert_eq!(visible(raw, u..u + 2), "🌘");
}

#[test]
fn paragraph_edits_relocate_script_without_copying_its_text() {
    let mut e = Engine::new();
    e.register_font(
        "EB Garamond",
        include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf").as_slice(),
    )
    .unwrap();
    let s = "One sentence.\n\nTwo sentences.\n\n:::strip\n::panel\na: Hi!\n:::\n\nTail.";
    let doc = Document::book(
        "Test",
        "en",
        vec![Chapter::new("one.md", "One", s)],
        json!({"layout":{"layoutType":"single"},"bodyText":{"hyphenation":{"enabled":false}}}),
    )
    .unwrap();
    let mut session = e.session(doc).unwrap();
    let before = session.compose().unwrap();
    let edit = Edit::new(&before, 0, 0..3, "Été.");
    let after = session.edit(edit).unwrap().snapshot;
    let a = before.chapter(0).unwrap();
    let b = after.chapter(0).unwrap();
    let (index, script) = a.comics().next().unwrap();
    assert!(std::ptr::eq(script, b.comic(index).unwrap()));
    let (l, r) = (a.range(index).unwrap().start, b.range(index).unwrap().start);
    assert_eq!(r, l + Offset { utf8: 3, utf16: 1 });
    let source = after.document().chapter(0).unwrap().source.text();
    let start = source.find("Hi!").unwrap();
    let edited = session.edit(Edit::new(&after, 0, start..start + 2, "Hello")).unwrap().snapshot;
    let updated = edited.chapter(0).unwrap().comic(index).unwrap();
    assert_eq!(updated.panels[0].items[0].text.value.as_ref(), "Hello!");
    assert_eq!(script.panels[0].items[0].text.value.as_ref(), "Hi!");
    assert_eq!(updated, edited.document().parse(0).unwrap().comic(index).unwrap());
}

#[test]
fn arbitrary_unicode_offsets_remain_inside_their_fence() {
    for word in ["x", "hello", "⽉", "字", "عربي", "🌘", "é", "e\u{301}", "𠮷"] {
        for separator in [" ", "  ", "\t", "<!-- 🗿 -->", "\r\n   ", "\\\n  "] {
            let raw = format!(":::page\n::panel\nx: {word}{separator}**{word}**\n:::");
            let script = script(&raw);
            let item = &script.panels[0].items[0];
            let src = Source::new(raw);
            let mut last = 0;
            for (unit, c) in item.text.value.encode_utf16().enumerate() {
                let at = item.original(unit).unwrap();
                assert!(at >= last && item.content.contains(&at));
                if !(0xdc00..=0xdfff).contains(&c) {
                    assert!(src.at_utf16(at).is_ok());
                }
                last = at;
            }
        }
    }
}
