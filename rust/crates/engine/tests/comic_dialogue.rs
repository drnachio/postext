use postext_engine::{
    Error,
    comics::{
        Script,
        lettering::{
            BreakPoint, BreakPolicy, Breaker, CjkLineBreakLevel, LetterText, Marks, Orientation, Preparer, TextPolicy,
        },
    },
};

fn read(line: &str) -> LetterText {
    let raw = format!(":::page\n::panel\nAda: {line}\n:::");
    let script = Script::parse(&raw).unwrap().unwrap();
    LetterText::read(&script.panels[0].items[0]).unwrap()
}

fn ja() -> TextPolicy<'static> {
    TextPolicy { locale: "ja-JP", vertical: true, ..Default::default() }
}

fn japanese() -> BreakPolicy {
    BreakPolicy { level: CjkLineBreakLevel::JaStrict, japanese: true, ..Default::default() }
}

#[test]
fn nested_direction_isolates_anchor_controls_to_neighbouring_text() {
    let t = read(":rtl[مرحبا :ltr[World].]  هنا.");
    assert_eq!(t.text(), "\u{2067}مرحبا \u{2066}World\u{2069}.\u{2069} هنا.");
    let offsets = t.sources();
    for (a, b) in [(0, 1), (7, 8), (12, 13), (14, 15)] {
        assert_eq!(offsets[a], offsets[b]);
    }
    assert_eq!(read(":rtl[א :rtl[ב]]").text(), "\u{2067}א \u{2067}ב\u{2069}\u{2069}");
}

#[test]
fn chips_preserve_marks_and_math_points_back_to_the_start() {
    let t = read("a :chip[**hot**] cup :swatch{color=#fff} over $x+y$");
    assert_eq!(&t.sources()[2..5], &[t.sources()[2]; 3]);
    assert!(t.marks(2).unwrap().bold);
    let at = t.sources().len() - 3;
    assert_eq!(&t.sources()[at..], &[t.sources()[at]; 3]);
    let p = t.prepare(Default::default());
    assert_eq!(p.markup(0..p.sources().len()).unwrap(), "a ***hot*** cup over x+y");
    assert!(!p.has_marks(0..2));
    assert!(p.has_marks(1..3));
}

#[test]
fn separate_cells_grouped_readings_and_raw_mentions() {
    let t = read("本の :tcy[24]:tcy[25] と {夜|よる}。").prepare(ja());
    assert_eq!(t.marks(3).unwrap().orientation, Some(Orientation::Combined(1)));
    assert_eq!(t.marks(5).unwrap().orientation, Some(Orientation::Combined(2)));
    assert_eq!(t.markup(0..t.sources().len()).unwrap(), "本の :tcy[24]:tcy[25] と夜");
    let r = read(":ruby[銀河]{rt=ぎんが group}の{船|ふね}が着く。").prepare(ja());
    let ruby = r.marks(0).unwrap().ruby.as_ref().unwrap();
    assert!(ruby.group);
    assert_eq!(&*ruby.text, "ぎんが");
    assert_eq!(r.break_points(japanese())[0].end, 2);
    assert_eq!(read("@sun [@key] [^1]").text(), "@sun [@key] [^1]");
}

#[test]
fn explicit_runs_are_atomic_and_validate_utf16_boundaries() {
    let mut t = LetterText::plain("Hi ");
    let m = Marks { bold: true, ..Default::default() };
    assert!(matches!(t.append("🌍", &m, &[6]), Err(Error::InvalidPosition)));
    assert_eq!(t, LetterText::plain("Hi "));
    t.append("🌍*", &m, &[6, 7, 9]).unwrap();
    assert_eq!(t.markup(3..6).unwrap(), "**🌍\\***");
    for r in [4..4, 0..4, 4..5, 2..7, 7..7] {
        assert!(matches!(t.markup(r), Err(Error::InvalidPosition)));
    }
    assert_eq!(t.markup(3..3).unwrap(), "");
    assert_eq!(t.markup(0..3).unwrap(), "Hi ");
    assert_eq!(t.markup(3..5).unwrap(), "**🌍**");
    assert!(t.marks(6).is_none());
}

#[test]
fn forced_breaks_restart_emphasis_even_when_both_are_marked() {
    let mut t = LetterText::default();
    t.append("Wind\u{2028}", &Marks { bold: true, ..Default::default() }, &[4, 5, 6, 7, 9]).unwrap();
    t.append("\n雨", &Marks { italic: true, ..Default::default() }, &[10, 11]).unwrap();
    let p = t.prepare(ja());
    assert_eq!(p.text(), "Wind\n\n雨");
    assert_eq!(p.sources(), t.sources());
    for (n, b, i) in [(0, true, true), (4, true, false), (5, false, true), (6, true, false)] {
        let m = p.marks(n).unwrap();
        assert_eq!((m.bold, m.italic), (b, i));
    }
    let stops: Vec<_> = p.break_points(japanese()).iter().filter(|b| b.forced).map(|b| (b.end, b.next)).collect();
    assert_eq!(stops, [(4, 5), (5, 6), (7, 7)]);
    assert_eq!(t.prepare(TextPolicy { preserve_emphasis: true, ..ja() }), t);
}

#[test]
fn locale_sensitive_expansion_keeps_the_first_offset_of_each_scalar() {
    let t = LetterText::plain("i—ß ﬃ ἥ 𐐨");
    let policy = TextPolicy { locale: "tr-TR", uppercase: true, double_dash: true, ..Default::default() };
    let p = t.prepare(policy);
    assert_eq!(p.text(), "İ--SS FFI Η 𐐀");
    assert_eq!(p.sources(), [0, 1, 1, 2, 2, 3, 4, 4, 4, 5, 6, 7, 8, 8]);
    assert_eq!(t.prepare(TextPolicy { locale: "de", ..policy }).text(), "I--SS FFI Η 𐐀");
    assert_eq!(t.sources().last(), Some(&9));
}

#[test]
fn punctuation_replacements_and_advance_threshold() {
    let t = LetterText::plain(" A . . . .    B ");
    let policy = TextPolicy::default();
    assert_eq!(t.prepare(policy.with_advances(4.0, 6.0)).text(), "A … B");
    let p = t.prepare(policy.with_advances(4.0, 5.99));
    assert_eq!(p.text(), "A ... B");
    assert_eq!(p.sources(), [1, 2, 3, 4, 5, 10, 14]);
    assert_eq!(LetterText::plain("月 !? 星 ! 。").prepare(ja()).text(), "月!? 星！ ");
    let policy = TextPolicy { locale: "zh_Hant", ..ja() };
    let zh = LetterText::plain("月 … 星 !? … 走。").prepare(policy);
    assert_eq!(zh.text(), "月……星！？……走");
    assert_eq!(zh.sources(), [0, 2, 2, 4, 6, 7, 9, 9, 11]);
    assert_eq!(LetterText::plain("A  \n   B").prepare(policy).sources(), [0, 1, 7]);
}

#[test]
fn word_hints_adjust_costs_without_hiding_candidates() {
    let ext = LetterText::plain("𠮷水").break_points(Default::default());
    assert_eq!((ext[0].end, ext[0].penalty), (2, 1.0));
    let t = LetterText::plain("鬱朦朧魑魅魍魎龘靐齉龍一二三");
    let mut b = Breaker::default();
    let points = b.breaks(&t, Default::default());
    let plain = b.breaks(&t, BreakPolicy { word_hints: false, ..Default::default() });
    assert_eq!(points.len(), plain.len());
    for (at, cost) in [(2, 7.0), (8, 5.0)] {
        assert_eq!(points[at - 1], BreakPoint { end: at, next: at, forced: false, in_word: true, penalty: cost });
        assert_eq!(plain[at - 1].penalty, 1.0);
        assert!(!plain[at - 1].in_word);
    }
    assert!(b.breaks(&t, japanese()).iter().all(|p| !p.in_word));
    assert_eq!(b.breaks(&t, Default::default()), points);
}

#[test]
fn quotes_glue_short_words_and_hyphens() {
    let p = LetterText::plain("¿LA luna? ¡ Más !").break_points(Default::default());
    assert_eq!(
        p.iter().map(|b| (b.end, b.next, b.penalty)).collect::<Vec<_>>(),
        [(3, 4, 1.2), (9, 10, -1.0), (17, 17, 0.0)]
    );
    let t = LetterText::plain("hoch-rot--nein/ja—Tag…nun");
    assert_eq!(
        t.break_points(Default::default()).iter().map(|b| b.penalty).collect::<Vec<_>>(),
        [3.0, 1.0, 3.0, 1.0, 1.5, 0.0]
    );
}

#[test]
fn reused_buffers_preserve_all_scalar_boundaries() {
    let mut prep = Preparer::default();
    let mut breaker = Breaker::default();
    let mut p = LetterText::default();
    let mut out = vec![];
    for a in ["", "🌑", "月", "  a \n", "ا", "中", "…", "—", "Я", "𠮷𠮷", "あ\u{3099}", "ß", "\u{2067}س\u{2069}"]
    {
        for b in ["", "a", "日", "目", "¡ ", ". . . ", "\u{2028}", "🌕", "😀!!!", "-x", "𐐨"] {
            let t = LetterText::plain(&format!("{a}{b}"));
            let policy = TextPolicy { uppercase: true, double_dash: true, ..ja() };
            prep.prepare_into(&t, policy, &mut p);
            assert_eq!(p, t.prepare(policy));
            assert_eq!(p.sources().len(), p.text().encode_utf16().count());
            assert!(p.sources().iter().all(|&s| s < t.sources().len()));
            breaker.breaks_into(&p, japanese(), &mut out);
            assert_eq!(out, p.break_points(japanese()));
            let mut last = 0;
            for point in &out {
                assert!(last <= point.end && point.end <= point.next);
                p.markup(last..point.end).unwrap();
                last = point.next;
            }
            assert_eq!(last, p.sources().len());
            assert!(out.last().unwrap().forced);
        }
    }
}

#[test]
fn adjacent_markup_uses_visible_source_offsets() {
    let adjacent = read("@fig:egg:chip[*sun*] at :rtl[x]{犬|いぬ}");
    assert_eq!(adjacent.text(), "sun at \u{2067}x\u{2069}犬");
    assert_eq!(&adjacent.sources()[..3], &[29; 3]);
    assert_eq!(adjacent.marks(10).unwrap().ruby.as_ref().unwrap().id, 2);
    assert_eq!(read("@fig:egg:rtl[x]").text(), "[x]");
    assert_eq!(read("笑@fig:egg").text(), "笑@fig:egg");
    assert_eq!(read("A **b**\\* Z").sources(), [21, 22, 25, 29, 30, 31]);
    assert_eq!(read("A ^\\^ Z").text(), "A ^^ Z");
}

#[test]
fn repeated_markers_keep_the_same_visible_literals_as_the_mapper() {
    let p = read("A ^^^^^^^^^^^ Z");
    assert_eq!(p.text(), "A ^^^^^ Z");
    assert_eq!(p.sources(), [21, 22, 23, 24, 25, 26, 27, 34, 35]);
    assert_eq!(read("A *i***b** Z").text(), "A *i*b Z");
    assert_eq!(read("A **b****b** Z").text(), "A b**b** Z");
    assert_eq!(read("A \\***b** Z").text(), "A *b Z");
    assert_eq!(read("A *:chip[*sun*] Z").text(), "A *sun Z");
    assert_eq!(read("A \u{2028} Z").sources(), [21, 23, 25]);
    for c in ["^", "~", "*", "_"] {
        let text = c.repeat(16_384);
        let t = read(&text);
        assert!(t.sources().windows(2).all(|s| s[1] >= s[0]));
        assert!(t.sources().iter().all(|&s| s < 21 + text.len()));
    }
}
