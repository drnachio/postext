use super::*;

fn sorted<'a>(tag: &str, han: Option<Han>, words: &[&'a str]) -> Vec<&'a str> {
    let order = Collator::new(tag, han);
    let mut out = words.to_vec();
    out.sort_by_cached_key(|w| order.key(w));
    out
}

#[test]
fn each_language_has_its_own_letters() {
    assert_eq!(sorted("es", None, &["ñu", "oca", "nz", "Na"]), ["Na", "nz", "ñu", "oca"]);
    assert_eq!(sorted("en", None, &["ñu", "nz", "nt"]), ["nt", "ñu", "nz"]);
    assert_eq!(sorted("sv", None, &["öl", "zon", "ål", "äl"]), ["zon", "ål", "äl", "öl"]);
    assert_eq!(sorted("de", None, &["öl", "zon", "offen", "omen"]), ["offen", "öl", "omen", "zon"]);
    assert_eq!(sorted("cs", None, &["chata", "cizí", "hrad", "ikona"]), ["cizí", "hrad", "chata", "ikona"]);
    assert_eq!(sorted("ru", None, &["яма", "ель", "zebra", "ёж"]), ["ёж", "ель", "яма", "zebra"]);
}

#[test]
fn accents_and_case_only_part_equal_letters() {
    let order = Collator::new("en", None);
    assert!(order.same("Resume", "résumé") && !order.same("resume", "resumes"));
    assert_eq!(sorted("en", None, &["Côte", "cote", "coté", "Cote"]), ["cote", "Cote", "coté", "Côte"]);
}

#[test]
fn runs_of_digits_count_as_numbers() {
    assert_eq!(sorted("en", None, &["v10", "v9", "a", "2", "v009a"]), ["2", "a", "v9", "v009a", "v10"]);
}

#[test]
fn ideographs_go_by_reading_or_strokes() {
    assert_eq!(sorted("zh", Some(Han::Pinyin), &["中", "北", "大"]), ["北", "大", "中"]);
    assert_eq!(sorted("zh-Hant", Some(Han::Strokes), &["寶", "中", "大"]), ["大", "中", "寶"]);
    // Japanese has its own order, and then that of the code points.
    assert_eq!(sorted("ja", None, &["氷", "专", "水", "雲", "雨", "ア"]), ["ア", "雨", "雲", "水", "氷", "专"]);
    assert_eq!(ideograph_group(Han::Pinyin, '北'), Some("B"));
    assert_eq!(ideograph_group(Han::Strokes, '大'), Some("3"));
}

#[test]
fn signs_and_marks_weigh_as_in_cldr() {
    assert_eq!(sorted("ar", None, &["احمد", "بيت", "آدم", "البيت"]), ["آدم", "احمد", "البيت", "بيت"]);
    assert!(Collator::new("ar", None).same("ـمد", "مد"));
    // A long mark is the vowel before it.
    assert_eq!(sorted("ja", None, &["ビール", "カイ", "ピアノ", "カーア"]), ["カーア", "カイ", "ピアノ", "ビール"]);
    assert!(Collator::new("ja", None).same("カー", "かあ"));
    // Only the punctuation is skipped, not a sign.
    assert_eq!(sorted("th", None, &["C++", "C", "C#", "D"]), ["C", "C#", "C++", "D"]);
    let cities = sorted("zh", Some(Han::Pinyin), &["中", "沈阳", "重庆", "崇", "重", "虫", "神"]);
    assert_eq!(cities, ["虫", "重庆", "崇", "神", "沈阳", "中", "重"]);
}
