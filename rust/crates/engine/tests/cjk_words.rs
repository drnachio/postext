use postext_engine::{Offset, language::CjkWords};

#[test]
fn lexical_costs_beat_greedy_matches_and_unknowns_advance() {
    let mut scratch = CjkWords::default();
    for expected in [
        "東京/へ/帰る",
        "台北市/中心",
        "𠀀/𠀁/漢字/𠮷/野家",
        "这/是/一本/中文/书/。",
        "スマート/フォン/。",
        "日本語/を/話/し/ます/か",
        "タヌキ/・/ネコ",
        "ﾎﾟｽﾃｯｸｽ/の/試験",
        "カ\u{3099}ラス/の/フ\u{309a}リン",
        "東京\u{e0100}/都",
        "オリンヒ\u{309a}ッ/ク",
        "木\u{301}/下",
    ] {
        let text = expected.replace('/', "");
        let mut offset = Offset::ZERO;
        let boundaries = scratch.segment(&text);
        assert_eq!(boundaries.len(), expected.split('/').count(), "{expected}");
        for (word, rec) in expected.split('/').zip(boundaries) {
            offset = offset + Offset::len_of(word);
            assert_eq!(rec.end, offset, "{expected}");
            assert_eq!(rec.word, !matches!(word, "。" | "・"), "{word}");
        }
    }
    assert!(scratch.segment("").is_empty());
}

#[test]
fn a_reused_workspace_preserves_utf8_and_utf16_boundaries() {
    let mut scratch = CjkWords::default();
    let mut state = 1337_u32;
    let items = [
        "空",
        "東京",
        "カ",
        "ﾊﾞ",
        "鳥",
        "ガ",
        "ー",
        "月",
        "鬱",
        "\\",
        "𠮷",
        "？",
        "雲",
        " ",
        "𠀀",
        "島",
        "👩‍🔬",
        "🌛",
        "12",
        "hello",
        "e\u{301}",
        "コーヒー",
        "学校",
        "🌑",
        "を",
        "銀河",
        "𠀀\u{e0100}",
        "フ\u{309a}",
    ];
    for n in 0..192 {
        let mut text = String::new();
        for _ in 0..n {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            text.push_str(items[state as usize % items.len()]);
        }
        let got = scratch.segment(&text);
        assert_eq!(got, CjkWords::default().segment(&text));
        let mut start = Offset::ZERO;
        for v in got {
            let fragment = &text[start.utf8..v.end.utf8];
            assert!(!fragment.is_empty());
            assert_eq!(start + Offset::len_of(fragment), v.end);
            start = v.end;
        }
        assert_eq!(start, Offset::len_of(&text));
    }
}

#[test]
fn long_katakana_and_han_are_iterative() {
    let mut words = CjkWords::default();
    let repeated = "カタカナ東京".repeat(8192);
    let ends = words.segment(&repeated);
    assert_eq!(ends.last().unwrap().end, Offset::len_of(&repeated));
    assert!(ends.iter().all(|e| e.word));
}
