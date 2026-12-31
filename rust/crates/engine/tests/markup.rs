use postext_engine::{BlockKind, Document, Inline, Offset, Parser, Source};
use serde_json::json;

#[test]
fn original_offsets_survive_bom_crlf_yaml_and_inline_replacements() {
    let md = "\u{feff}---\r\ntitle: 'A 🦊'\r\nconfig:\r\n  columns: 2\r\n---\r\n# Title {#start}\r\n\r\nA 🦊 **bold** and :ref{id=\"pic\"}.\r\n";
    let source = Source::new(md);
    let parsed = Parser::new().read(3, &source, &json!({})).unwrap();
    assert_eq!(parsed.front.metadata["title"], "A 🦊");
    assert_eq!(parsed.front.metadata["config"]["columns"], 2);
    let title = parsed.front.fields["title"];
    assert_eq!(&md[title.start.utf8..title.end.utf8], "A 🦊");
    assert_eq!(parsed.front.body.utf8, md.find("# Title").unwrap());
    assert_eq!(parsed.len(), 2);
    assert_eq!(parsed.block(0).unwrap().kind, BlockKind::Heading(1));
    let range = parsed.range(1).unwrap();
    let text = &parsed.block(1).unwrap().text;
    assert_eq!(range.chapter, 3);
    assert_eq!(&*text.value, "A 🦊 bold and \u{2063}.");
    assert_eq!(parsed.block_at(md.find("bold").unwrap()), Some(1));
    let authored = |r| {
        let span = text.original_range(r).unwrap();
        let byte = |i: usize| source.at_utf16(range.start.utf16 + i).unwrap().utf8;
        &md[byte(span.start)..byte(span.end)]
    };
    let bold = text.spans.iter().find(|s| s.marks.bold).unwrap();
    assert_eq!(authored(bold.range.clone()), "bold");
    let r = text.spans.iter().find(|s| matches!(s.role, Inline::Reference(_))).unwrap();
    assert_eq!(authored(r.range.clone()), ":ref{id=\"pic\"}");
}

#[test]
fn fenced_code_and_gfm_payloads_are_native_data() {
    let source = Source::new(
        "~~~rs\nlet s = \"**hello**\";\n~~~\n\n| Fruit | Price |\n| :-- | --: |\n| Apple | 1 |\n\n![Apple](apple.png \"Fruit\")\n\n[Go][a]\n\n[a]: https://example.org\n",
    );
    let p = Parser::new().read(0, &source, &json!({})).unwrap();
    assert_eq!(p.len(), 4);
    assert_eq!(p.block(0).unwrap().kind, BlockKind::Code("rs".into()));
    assert_eq!(&*p.block(0).unwrap().text.value, "let s = \"**hello**\";");
    let t = p.block(1).unwrap().model.as_ref().unwrap();
    assert_eq!(t["table"]["model"]["rows"][1][1]["align"], "right");
    assert_eq!(p.block(2).unwrap().model.as_ref().unwrap()["file"], "apple.png");
    assert_eq!(p.block(3).unwrap().text.spans[0].role, Inline::Link("https://example.org".into()));
    assert!(p.diagnostics.is_empty());
}

#[test]
fn conditions_variables_and_verbatim_code_keep_their_source() {
    let md = concat!(
        ":::when{not student and (pdf or locale=de)}\n",
        "Hi :var{who}! :when[Yes]{teacher}\n",
        ":::\n",
        ":::otherwise\n",
        "No\n",
        ":::\n\n",
        "# Hidden {when=\"audience=student\"}\n\nremoved\n\n",
        "# Public\n\n~~~\n:var{who}\n~~~\n",
    );
    let cfg = json!({"conditions":{"axes":{"audience":{"values":["student","teacher"]}},
        "variants":{"answers":{"audience":"teacher"}},"active":"answers"},
        "variables":{"who":{"$by":"audience","student":"reader","teacher":"professor"}}});
    let src = Source::new(md);
    let p = Parser::new().read(0, &src, &cfg).unwrap();
    assert_eq!(p.blocks().map(|b| &*b.text.value).collect::<Vec<_>>(), ["Hi professor! Yes", "Public", ":var{who}"]);
    let text = &p.block(0).unwrap().text;
    let base = p.range(0).unwrap().start.utf16;
    assert_eq!(base + text.original(4).unwrap(), md.find(":var").unwrap());
    assert_eq!(base + text.original(14).unwrap(), md.find("Yes").unwrap());
}

#[test]
fn verse_ruby_language_and_footnotes_retain_semantics() {
    let p =
        Document::markdown(":::verse\nفجر || سلام\nنور || فلك\n:::\n\n{花|はな} [^n]\n\n[^n]: הערה\n").parse(0).unwrap();
    assert!(p.block(0).unwrap().verse);
    assert_eq!(&*p.block(0).unwrap().text.value, "فجر\tسلام\nنور\tفلك");
    let s = &p.block(1).unwrap().text.spans;
    assert!(matches!(&s[0].role,Inline::Ruby(text,_) if &**text=="はな"));
    assert!(matches!(&s.last().unwrap().role,Inline::Footnote(id) if &**id=="n"));
    assert_eq!(p.block(2).unwrap().footnote.as_deref(), Some("n"));
}

#[test]
fn resets_scanner_after_a_broken_fence_and_rejects_executable_metadata() {
    let mut parser = Parser::new();
    let bad = Source::new("---js\nreturn process.exit(1)\n---\n~~~plain\nbody");
    let p = parser.read(0, &bad, &json!({})).unwrap();
    assert_eq!(p.diagnostics.iter().map(|d| d.code).collect::<Vec<_>>(), ["invalidFrontmatter", "unclosedCodeBlock"]);
    let p = parser.read(1, &Source::new("Hello"), &json!({})).unwrap();
    assert!(p.diagnostics.is_empty());
    assert_eq!(p.range(0).unwrap().start, Offset::ZERO);
}

#[test]
fn generated_markup_always_returns_scalar_aligned_block_bounds() {
    let tokens = [
        "\n",
        "\n\n",
        "\r\n",
        "👩‍🔬",
        "بَ",
        "あ",
        "{",
        ":",
        " ",
        "*",
        "## ",
        "~",
        "[",
        "]",
        "|",
        "!",
        "\\",
        "}",
        ":::",
        "::resource",
        "$",
        "..",
        "^",
        "\t",
        ":var{x}",
        ":when[",
        "'",
        "\x60",
        "---",
        "_",
        "中",
        "a",
        "- ",
        "123.",
        "0",
        "😇",
    ];
    let mut state = 0xfeb2190du32;
    let mut parser = Parser::new();
    let config = json!({"variables":{"x":"👋"}});
    for round in 0..2500 {
        let mut s = String::new();
        for _ in 0..3 + round % 64 {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            s.push_str(tokens[(state as usize >> 8) % tokens.len()]);
        }
        let src = Source::new(s.as_str());
        let Ok(ch) = parser.read(0, &src, &config) else {
            continue;
        };
        let mut last = 0;
        for (i, b) in ch.blocks().enumerate() {
            let r = ch.range(i).unwrap();
            assert!(last <= r.start.utf8 && r.start.utf8 <= r.end.utf8, "{s:?}");
            assert_eq!(src.at_utf16(r.start.utf16).unwrap(), r.start, "{s:?}");
            assert_eq!(src.at_utf16(r.end.utf16).unwrap(), r.end, "{s:?}");
            assert_eq!(b.text.units(), b.text.value.encode_utf16().count());
            last = r.start.utf8;
        }
    }
}

#[test]
fn consecutive_backslashes_depend_on_their_text_context() {
    let source = Source::new("# North\\\\Sea\n\nNorth\\\\Sea\n\nNorth\\\\ Sea");
    let parsed = Parser::new().read(0, &source, &json!({})).unwrap();
    assert_eq!(&*parsed.block(0).unwrap().text.value, "North\u{2028}Sea");
    assert_eq!(&*parsed.block(1).unwrap().text.value, r"North\\Sea");
    assert_eq!(&*parsed.block(2).unwrap().text.value, "North\u{2028}Sea");
    assert_eq!(&*Parser::snippet(r"North\\Sea", &json!({})).value, "North\u{2028}Sea");
    assert_eq!(&*Parser::cell(r"North\\Sea", &json!({})).value, "North\u{2028}Sea");
}

#[test]
fn pipe_weights_ignore_destinations_but_preserve_the_labels_and_links() {
    let source =
        Source::new("| Time | Place |\n| :--- | ---: |\n| 8 | Home |\n| 10 | [Work](https://example.org/hours) |");
    let p = Parser::new().read(0, &source, &json!({})).unwrap();
    let m = &p.block(0).unwrap().model.as_ref().unwrap()["table"]["model"];
    assert_eq!(m["columnWidths"], json!([9., 10.]));
    assert_eq!(m["rows"][2][1]["content"], "[Work](https://example.org/hours)");
}

#[test]
fn paired_readings_follow_base_graphemes_and_preserve_sources() {
    for raw in [
        "{先生|せん|せい}",
        "{先生|せん せい}",
        ":ruby[先生]{rt=\"せん せい\" mode=jukugo}",
        ":ruby[先生]{rt=\"せん|せい\" mode=mono}",
        ":ruby[**先**生]{rt=\"せん せい\"}",
        ":ruby[A\u{301}𠀀]{rt=\"せん|せい\"}",
    ] {
        let p = Document::markdown(raw.to_owned()).parse(0).unwrap();
        let text = &p.block(0).unwrap().text;
        let mut spans = text.runs();
        for (i, (rt, base)) in ["せん", "せい"]
            .into_iter()
            .zip(if raw.contains('𠀀') { ["A\u{301}", "𠀀"] } else { ["先", "生"] })
            .enumerate()
        {
            let (s, actual) = spans.next().unwrap();
            assert_eq!(actual, base, "{raw}");
            assert_eq!(s.role, Inline::Ruby(rt.into(), false), "{raw}");
            assert_eq!(raw.contains("**") && i == 0, s.marks.bold);
            let at = raw[..raw.find(base).unwrap()].encode_utf16().count();
            assert_eq!(text.original_range(s.range.clone()).unwrap(), at..at + base.encode_utf16().count(), "{raw}");
        }
        assert!(spans.next().is_none());
    }
}

#[test]
fn group_readings_collapse_separators_once_and_keep_explicit_properties() {
    for raw in
        [":ruby[先生]{rt=\"せん|せい\" group pos=under}", ":ruby[**先**生]{rt=\"せん   せい\" mode=group pos=under}"]
    {
        let p = Document::markdown(raw.to_owned()).parse(0).unwrap();
        let text = &p.block(0).unwrap().text;
        let mut spans = text.runs();
        let (s, b) = spans.next().unwrap();
        assert_eq!(b, "先生");
        assert_eq!(s.role, Inline::Ruby("せん せい".into(), true));
        assert_eq!(s.attrs["pos"], "under");
        assert!(spans.next().is_none());
        for (i, ch) in b.chars().enumerate() {
            assert_eq!(text.original(i), Some(raw[..raw.find(ch).unwrap()].encode_utf16().count()));
        }
    }
}

#[test]
fn annotated_links_keep_the_same_destination_across_cells() {
    for raw in [
        "[{先生|せん|せい}](https://example.org/1)",
        "[:ruby[先生]{rt=\"せん せい\"}](https://example.org/1)",
        ":ruby[[先生](https://example.org/1)]{rt=\"せん せい\"}",
    ] {
        let p = Document::markdown(raw.to_owned()).parse(0).unwrap();
        let text = &p.block(0).unwrap().text;
        assert_eq!(&*text.value, "先生", "{raw}");
        assert_eq!(text.spans.len(), 2, "{raw}");
        for s in &*text.spans {
            assert!(matches!(s.role, Inline::Ruby(_, false)), "{raw}");
            assert_eq!(s.hyperlink(), Some("https://example.org/1"), "{raw}");
        }
    }
}

#[test]
fn empty_brackets_are_literal_but_a_space_is_a_field() {
    for space in [" ", "\t ", "\u{a0}\u{a0}"] {
        let start = "📚 :chip[]{style=field field=q} ";
        let token = format!(":chip[{space}]{{field=answer}}");
        let p = Document::markdown(format!("{start}{token} end")).parse(0).unwrap();
        let text = &p.block(0).unwrap().text;
        assert_eq!(&*text.value, format!("{start}\u{e1a0} end"));
        let field = text.spans.iter().find(|s| matches!(s.role, Inline::Object(..))).unwrap();
        assert_eq!(field.attrs["field"], "answer");
        assert_eq!(field.range.len(), 1);
        let at = start.encode_utf16().count();
        assert_eq!(field.replacement, Some(at..at + token.encode_utf16().count()));
    }
}

#[test]
fn links_around_atomic_labels_are_explicit_and_never_come_from_arbitrary_attributes() {
    for token in [":chip[A]{href=wrong}", ":swatch{color=sea href=wrong}"] {
        let p = Document::markdown(format!("A [{token}](https://example.org?q=1&x=3) {token}")).parse(0).unwrap();
        let text = &p.block(0).unwrap().text;
        let links = text
            .spans
            .iter()
            .filter(|s| matches!(s.role, Inline::Object(..)))
            .map(|s| s.hyperlink())
            .collect::<Vec<_>>();
        assert_eq!(links, [Some("https://example.org?q=1&x=3"), None]);
        // A mark between the link and the label changes nothing.
        let p = Document::markdown(format!("[:mark[{token} **b** `c`]](https://a.org) :mark[{token}]{{href=wrong}}"));
        let p = p.parse(0).unwrap();
        let links: Vec<_> = p.block(0).unwrap().text.spans.iter().map(|s| s.hyperlink()).collect();
        assert_eq!(links, [&[Some("https://a.org"); 5][..], &[None; 2]].concat());
    }
}

#[test]
fn a_block_after_a_line_of_the_review_keeps_its_own_start() {
    let md =
        "Before.\n\n:::when{audience=teacher}\nAnswer: a mill.\n\nMore.\n:::\n\nAfter :when[all]{audience=teacher}.\n";
    let settings = json!({"conditions": {"review": true, "active": {"audience": "student"},
        "axes": {"audience": {"values": ["student", "teacher"]}}}});
    let source = Source::new(md);
    let parsed = Parser::new().read(0, &source, &settings).unwrap();
    let mut texts = 0;
    for i in 0..parsed.len() {
        let block = parsed.block(i).unwrap();
        for word in ["Before", "Answer", "More", "After"] {
            if block.kind == BlockKind::Paragraph && block.text.value.starts_with(word) {
                let range = parsed.range(i).unwrap();
                assert!(md[range.start.utf8..range.end.utf8].starts_with(word), "{word} {range:?}");
                texts += 1;
            }
        }
    }
    assert_eq!(texts, 4);
}

/// The words of the first block, and what its marked spans say.
fn first(md: &str) -> (String, Vec<String>) {
    let parsed = Document::markdown(md).parse(0).unwrap();
    let text = &parsed.block(0).unwrap().text;
    let said = |s: &postext_engine::markup::Span| {
        let words = text.value.encode_utf16().skip(s.range.start).take(s.range.len()).collect::<Vec<_>>();
        let words = String::from_utf16(&words).unwrap();
        match (s.hyperlink(), s.marks.bold, &s.role) {
            (Some(url), ..) => Some(format!("{words}>{url}")),
            (_, true, _) => Some(format!("{words}!")),
            (_, _, Inline::Code) => Some(format!("{words}#")),
            _ => None,
        }
    };
    (text.value.to_string(), text.spans.iter().filter_map(said).collect())
}

#[test]
fn a_mark_may_open_on_one_line_and_close_on_another() {
    for (md, text, said) in [
        ("One **two\nthree** four.", "One two three four.", "two three!"),
        ("One [two\nthree](u) four.", "One two three four.", "two three>u"),
        ("One `two\nthree` four.", "One two three four.", "two three#"),
        ("One **two\r\nthree** four.", "One two three four.", "two three!"),
        ("他说**“你\n好！”**\n“再见”", "他说“你好！”“再见”", "“你好！”!"),
    ] {
        assert_eq!(first(md), (text.into(), vec![said.to_owned()]), "{md}");
    }
    // Positions still lead to the source.
    let md = "One **two\nthree** four.";
    let parsed = Document::markdown(md).parse(0).unwrap();
    let text = &parsed.block(0).unwrap().text;
    let shown = text.value.find("three").unwrap();
    assert_eq!(text.original(shown), md.find("three"));
    // An item and a heading are one line, and a hard break stays.
    assert_eq!(first("One\\\n**two\nthree**").0, "One\u{2028}two three");
}

#[test]
fn a_dollar_that_never_closes_is_reported_where_it_stands() {
    let md = "Good.\n\nCosts\nof $x + 1 and more.";
    let source = Source::new(md);
    let parsed = Parser::new().read(0, &source, &json!({})).unwrap();
    let found: Vec<_> = parsed.diagnostics.iter().map(|d| d.code).collect();
    assert_eq!(found, ["unclosedMath"]);
    assert!(Document::markdown("Costs $5 and $6.").parse(0).unwrap().diagnostics.is_empty());
}

#[test]
fn a_link_definition_is_alone_on_its_line() {
    // Several words after the colon are text and never vanish.
    assert_eq!(first("[Note]: several words of text").0, "[Note]: several words of text");
    let with = |s: &str| first(&format!("{s}\n\n[id]: http://u 'Title'\n\n[Foo Bar]: <http://v>"));
    for (md, text, said) in [
        ("a [id] b", "a id b", "id>http://u"),
        ("a [id][] b", "a id b", "id>http://u"),
        ("a [foo  bar] b", "a foo bar b", "foo bar>http://v"),
        ("a [w][id] b", "a w b", "w>http://u"),
        ("wow![id] b <ab:c>", "wow![id] b ab:c", "ab:c>ab:c"),
    ] {
        assert_eq!(with(md), (text.into(), vec![said.to_owned()]), "{md}");
    }
}

#[test]
fn addresses_that_are_not_well_formed_leave_the_words() {
    for (md, text, said) in [
        ("a [b](File:A_(b).jpg) c", "a b c", Some("b>File:A_(b).jpg")),
        ("a [b](u \"t (x\") c", "a b c", Some("b>u")),
        ("a [b](u v) c", "a b c", None),
        ("a [b]() c", "a [b]() c", None),
        ("a [](u) c", "a [](u) c", None),
        // A picture inside a sentence is not set, and a note after a cry is.
        ("a ![b](u) c", "a c", None),
        ("Death![^n]\n\n[^n]: x", "Death!\u{e1a6}", None),
        // A brace that never closes is text after the words.
        (":chip[A]{style", "\u{e1a0}{style", None),
    ] {
        assert_eq!(first(md), (text.into(), said.map(str::to_owned).into_iter().collect()), "{md}");
    }
}

/// A soft break in the spelling of a mark belongs to its source range.
/// The index entry or the destination must survive joining the paragraph.
#[test]
fn wrapped_index_entries_and_anchors_keep_their_wording_and_source() {
    for (form, kind) in
        [(":index[two words]", "index"), (":index{term=\"two words\"}", "index"), ("[two words]{#id}", "anchor")]
    {
        let single = Document::markdown(format!("One {form} four.")).parse(0).unwrap();
        let plain = single.block(0).unwrap();
        let [expected] = &*plain.annotations else { panic!("{form}") };
        assert_eq!(&*expected.name, kind);
        for end in ["\n", "\r\n"] {
            let mark = form.replace("two words", &format!("two{end}words"));
            let md = format!("One {mark} four.");
            let parsed = Document::markdown(md.as_str()).parse(0).unwrap();
            let block = parsed.block(0).unwrap();
            assert_eq!(block.text.value, plain.text.value, "{md:?}");
            let [got] = &*block.annotations else { panic!("{md:?}") };
            assert_eq!(got.name, expected.name);
            assert_eq!(got.label, expected.label);
            assert_eq!(got.attrs, expected.attrs);
            assert_eq!(got.range, 4..4 + mark.encode_utf16().count() as i64);
            let at = block.text.value.find("four").unwrap();
            assert_eq!(block.text.original(at), md.find("four"), "{md:?}");
        }
    }
}

/// A projected one-line entry and one resolved inside the paragraph
/// still follow their source order. The first symbol takes two UTF-16 units.
#[test]
fn one_line_and_wrapped_marks_keep_source_order() {
    let source = "🪴 :index[First] and [second\nwords]{#second}, :index{term=\"third\nentry\"} then :index[Last].";
    let p = Document::markdown(source).parse(0).unwrap();
    let b = p.block(0).unwrap();
    let values: Vec<_> = b.annotations.iter().map(|m| (m.name.as_ref(), m.label.as_ref())).collect();
    assert_eq!(values, [("index", "First"), ("anchor", "second words"), ("index", ""), ("index", "Last")]);
    let units: Vec<_> = source.encode_utf16().collect();
    for (m, raw) in b.annotations.iter().zip([
        ":index[First]",
        "[second\nwords]{#second}",
        ":index{term=\"third\nentry\"}",
        ":index[Last]",
    ]) {
        assert_eq!(String::from_utf16(&units[m.range.start as usize..m.range.end as usize]).unwrap(), raw);
    }
    assert_eq!(b.annotations[1].attrs["id"], "second");
    assert_eq!(b.annotations[2].attrs["term"], "third entry");
    assert_eq!(units[b.annotations[2].anchor as usize], u16::from(b','));
}

#[test]
fn a_wrapped_mark_cannot_cross_a_paragraph_or_escape_literal_code() {
    for source in [
        "One :index[two\n\nwords] four.",
        "One `:index[two\nwords]` four.",
        "One \\:index[two\nwords] four.",
        "One `[two\nwords]{#id}` four.",
        "One :index[two\\\nwords] four.",
        "One :index[two\nwords four.",
    ] {
        let p = Document::markdown(source).parse(0).unwrap();
        assert!(p.block(0).unwrap().annotations.is_empty(), "{source:?}");
    }
}

/// A shared edge needs one physical marker per level of emphasis.
/// Check individual authored runs as well as the visible sentence.
#[test]
fn shared_asterisks_open_and_close_two_independent_levels() {
    for (input, plain, strong) in [
        ("***Homo** sapiens*", "Homo sapiens", "Homo"),
        ("*Homo **sapiens***", "Homo sapiens", "sapiens"),
        ("***x** y*", "x y", "x"),
        ("*a **b** c*", "a b c", "b"),
        ("*🦊 **café***", "🦊 café", "café"),
    ] {
        let chapter = Parser::new().read(0, &Source::new(input), &json!({})).unwrap();
        for text in [&chapter.block(0).unwrap().text, &Parser::snippet(input, &json!({}))] {
            assert_eq!(text.value.as_ref(), plain, "{input}");
            let start = plain[..plain.find(strong).unwrap()].encode_utf16().count();
            let bold = start..start + strong.encode_utf16().count();
            for s in text.spans.iter() {
                assert!(s.marks.italic, "{input} {s:?}");
                assert_eq!(s.marks.bold, s.range == bold, "{input} {s:?}");
            }
            let original = input[..input.find(strong).unwrap()].encode_utf16().count();
            assert_eq!(text.original_range(bold), Some(original..original + strong.encode_utf16().count()));
        }
    }
    for input in ["***Homo** sapiens* and *Homo **sapiens***.", "***Homo* sapiens** and **Homo *sapiens***."] {
        let text = Parser::snippet(input, &json!({}));
        assert_eq!(text.value.as_ref(), "Homo sapiens and Homo sapiens.", "{input}");
        assert!(text.spans.iter().any(|s| s.range.contains(&13) && !s.marks.bold && !s.marks.italic));
    }
}

#[test]
fn a_code_span_closes_only_on_a_complete_run_of_the_same_length() {
    for (raw, inner) in [
        ("`` a`b ``", "a`b"),
        ("`` ```abc ``", "```abc"),
        ("` ```abc `", "```abc"),
        ("``` a``b ```", "a``b"),
        ("````café`🦉````", "café`🦉"),
        ("`` *a`b* :index[abc] [word]{#id} ``", "*a`b* :index[abc] [word]{#id}"),
    ] {
        let input = format!("🦉 {raw} done.");
        let chapter = Parser::new().read(0, &Source::new(input.as_str()), &json!({})).unwrap();
        for text in [&chapter.block(0).unwrap().text, &Parser::snippet(&input, &json!({}))] {
            assert_eq!(&*text.value, format!("🦉 {inner} done."), "{input}");
            let span = text.spans.iter().find(|s| s.role == Inline::Code).unwrap();
            let start = input[..input.find(inner).unwrap()].encode_utf16().count();
            let n = inner.encode_utf16().count();
            assert_eq!(span.range, 3..3 + n);
            assert_eq!(text.original_range(span.range.clone()), Some(start..start + n));
        }
    }
    let literal = Parser::snippet("Two `` a`b`.", &json!({}));
    assert_eq!(&*literal.value, "Two `` ab.");
}
