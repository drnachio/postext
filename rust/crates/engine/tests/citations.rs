use postext_engine::{
    Document, Error,
    citations::{References, keys, latex_to_text, normalize, parse_bibtex},
};
use serde_json::json;

#[test]
fn tex_names_macro_fields_and_preserved_identifiers() {
    let src = r#"@comment{Ignore @book{inner, title={Inside}}}
    @string{proceedings = "Proceedings of "}
    @inproceedings(main,
      author={Lopez, Jr, Jens and {Research and Innovation} and 夏目 漱石 and Ada van der Berg and others},
      booktitle = proceedings # "{SIG}",
      title = {Ein \v c, R\'{e}alit\'e \& \textit{Theory}---\LaTeX{}},
      date = {2025-03-12}, urldate = {2026-07-04},
      doi = {https://doi.org/10.0000/foo--bar}, pages = {3 -- 12}
    )"#;
    let data = parse_bibtex(src).unwrap();
    assert!(data.issues.is_empty());
    assert_eq!(data.items.len(), 1);
    let v = &data.items[0];
    assert_eq!(v["type"], "paper-conference");
    assert_eq!(v["container-title"], "Proceedings of SIG");
    assert_eq!(v["title"], "Ein č, Réalité & Theory—LaTeX");
    assert_eq!(
        v["author"],
        json!([
            {"family":"Lopez","given":"Jens","suffix":"Jr"},{"literal":"Research and Innovation"},
            {"family":"夏目","given":"漱石"},{"given":"Ada","family":"Berg","non-dropping-particle":"van der"},{"literal":"others"}
        ])
    );
    assert_eq!(v["issued"]["date-parts"][0], json!([2025, 3, 12]));
    assert_eq!(v["accessed"]["date-parts"][0], json!([2026, 7, 4]));
    assert_eq!(v["DOI"], "10.0000/foo--bar");
    assert_eq!(v["page"], "3–12");
    assert_eq!(latex_to_text(r"  \Unknown{T} \# \ss{} -- Müller~et al.  "), r"\UnknownT # ß– Müller et al.");
}

#[test]
fn abnormal_input_has_bounded_expansion_and_utf16_locations() {
    let v = parse_bibtex("🌗 @article{,author={A}}\n@book{a, year=2020").unwrap();
    assert_eq!(v.issues[0].at, 3);
    assert_eq!(v.issues.len(), 2);
    assert_eq!(v.items[0]["id"], "a");
    let bomb = format!("@string{{x=\"Hello\"}}{}", "@string{x=x#x}".repeat(50));
    assert!(matches!(parse_bibtex(&bomb), Err(Error::Limit(_))));
    assert!(matches!(parse_bibtex(&format!("@book{{k,{}", "!".repeat(9000))), Err(Error::Limit(_))));
    for n in 0..=512 {
        let text = format!("@article{{test,title={0}abc{1}", "{".repeat(n), "}".repeat(n / 2));
        assert_eq!(parse_bibtex(&text).unwrap().items.len(), 1);
    }
}
#[test]
fn csl_ranges_language_and_extension_fields_survive() {
    let c = normalize(&json!({"citation-key":123,"volume":40,"author":["鄭 成功","Ana Gil","others"],
        "issued":["-12-01",{"year":"2020","month":9}],"custom":{"work":5}}))
    .unwrap();
    assert_eq!(c["issued"], json!({"date-parts":[[-12,1],[2020,9]]}));
    assert_eq!(c["volume"], "40");
    assert_eq!(c["id"], "123");
    assert_eq!(c["type"], "book");
    assert_eq!(c["author"][0], json!({"family":"鄭","given":"成功"}));
    assert_eq!(c["author"][2], json!({"literal":"others"}));
    assert_eq!(c["custom"]["work"], 5);
    for s in ["1-", "2020-12-", "1.2", "n.d."] {
        assert_eq!(normalize(&json!({"id":"x","issued":s})).unwrap()["issued"]["literal"], s);
    }
}
#[test]
fn merge_csl_and_bibtex_keep_first_occurrence_and_anchored_diagnostics() {
    let src = r#"---
nocite: ["@a, @b", "@*"]
references: [{id: a, title: First}]
---

See [see @b, 4; -@東, p. 5].

:::references{format=bib}
@article{a, title={Second}}
@book{b, title={Book}, year=1990, month=oct}
:::

:::references{format=csl-json}
[{"id":"東","author":"夏目 漱石"}]
:::

:::references
- id: 5
  title: Five
:::

:::references{format=bibtex}
@book{missing, title={No end}
:::
"#;
    let doc = Document::markdown(src);
    let chapter = doc.parse(0).unwrap();
    let data = References::from_chapters([&chapter]).unwrap();
    assert_eq!(data.items().len(), 5);
    assert_eq!(data.nocite(), ["a", "b", "*"]);
    assert_eq!(data.get("a").unwrap()["title"], "First");
    assert_eq!(data.get("b").unwrap()["issued"]["date-parts"][0], json!([1990, 10]));
    assert_eq!(data.get("東").unwrap()["author"][0]["family"], "夏目");
    assert!(data.get("5").is_some());
    assert_eq!(data.diagnostics().len(), 1);
    assert!(data.diagnostics()[0].source.is_some());
    assert_eq!(keys("[see @b, 4; -@東, p. 5]").collect::<Vec<_>>(), ["b", "東"]);
    assert_eq!(keys("m@example.org @a.7-b:4, -@book").collect::<Vec<_>>(), ["a.7-b:4", "book"]);
}
