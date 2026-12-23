use postext_engine::{
    BlockId, BlockKind, Chapter, Document, Edit, Engine, Page, Snapshot,
    math::numbering::{self, Kind, Numbering},
};
use serde_json::json;

fn engine() -> Engine {
    let mut engine = Engine::new();
    engine
        .register_font(
            "EB Garamond",
            include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf").as_slice(),
        )
        .unwrap();
    engine
}
fn visible(view: &Snapshot) -> String {
    view.pages().flat_map(Page::lines).map(|(_, l)| l.text()).collect::<Vec<_>>().join("\n")
}
fn book(a: &str, b: &str) -> Document {
    Document::book(
        "Numbers",
        "en",
        vec![Chapter::new("one.md", "", a), Chapter::new("two.md", "", b)],
        json!({"header":{"elements":[]},"footer":{"elements":[]},
            "headings":{"levels":[{"level":1,"numberingTemplate":"{1}."}]},
            "headingStyles":[{"id":"front","numbered":false}],
            "math":{"equationNumbering":{"numberingTemplate":"{h1}.{n}","resetOn":"h1"}},
            "calloutStyles":[
                {"id":"theorem","numbering":{"label":"Theorem"}},
                {"id":"lemma","numbering":{"label":"Lemma","counter":"theorem"}},
                {"id":"proof","numbering":{"counter":false,"label":"Proof","italic":true},"endMark":"□"}
            ]
        }),
    )
    .unwrap()
}
#[test]
fn across_chapters_forward_references_and_non_numbered_headings() {
    let doc = book(
        r#"# Preface {style="front"}

See \eqref{eq:later} and \ref{eq:here}.

# One {startAt=٣}

$$x \label{eq:here}$$

:::callout{type="theorem" id="a" title="Main"}
Alpha.
:::
"#,
        r#"$$ y \label{eq:next} $$

# Next

$$z \label{eq:later}$$

:::callout{type="lemma" id="b"}
Beta.
:::

See :ref{id=a} and \ref{b}.
"#,
    );
    let mut numbering = Numbering::default();
    let settings = doc.resolved_styles().unwrap();
    for i in 0..2 {
        numbering.advance(i, &doc.parse(i).unwrap(), &settings);
    }
    assert_eq!(numbering.get("eq:next").unwrap().label, "(3.2)");
    assert_eq!(numbering.get("eq:later").unwrap().label, "(4.1)");
    assert_eq!(numbering.get("b").unwrap().kind, Kind::Statement);
    assert_eq!(numbering.get("b").unwrap().number, "2");
    let view = engine().compose(&doc).unwrap();
    let actual = visible(&view);
    assert!(actual.contains("See (4.1) and 3.1."), "{actual}");
    assert!(actual.contains("Theorem\u{a0}1 (Main). Alpha."), "{actual}");
    assert!(actual.contains("Lemma\u{a0}2. Beta."), "{actual}");
    assert!(actual.contains("See Theorem\u{a0}1 and 2."), "{actual}");
    let target = view.reference_target("eq:here").unwrap();
    assert_eq!(target.label.as_ref(), "(3.1)");
    assert_eq!(view.anchor("eq:here"), Some(target.block));
    assert!(!view.locations(target.block).is_empty());
    assert!(!view.diagnostics().iter().any(|d| d.code == "unresolved-reference"));
}
#[test]
fn nested_rows_and_author_tags_are_kept() {
    let raw = r"\begin{align*}x &= \begin{aligned} a \\ b \end{aligned} \label{a} \label{b} \\
       y &= 2\notag\label{hidden} \\ z &= 3 \tag*{K}\label{named}\\ t &= 4 \label{last}\end{align*}";
    let doc = Document::markdown(format!("$$\n{raw}\n$$"));
    let c = doc.parse(0).unwrap();
    let state = Numbering::from_chapters([&c], &doc.resolved_styles().unwrap());
    assert_eq!(state.get("a"), state.get("b"));
    assert!(state.get("hidden").is_none());
    assert_eq!(state.get("named").unwrap().label, "K");
    assert_eq!(state.get("last").unwrap().label, "(2)");
    let tagged = state.tagged(BlockId::default()).unwrap();
    assert!(!tagged.contains("\\label") && !tagged.contains("\\notag"));
    assert!(tagged.contains("\\tag*{(2)}"));
    assert_eq!(state.resolve(r"\ref{a} - \eqref { missing } + \eqref{last}"), r"\text{1} - \text{(?)} + \text{(2)}");
    assert_eq!(state.unlabelled(r"  \eqref{b}\label{c} "), r"\text{(1)}");
    let original = c.block(0).unwrap();
    assert!(matches!(&original.kind,BlockKind::Math(t) if t.contains("\\label{a}")));
}
#[test]
fn label_ranges_are_utf8_and_bad_groups_cannot_swallow_the_next_reference() {
    let t = r"αβ \label{ bad \label{ OK } }";
    let (range, id) = numbering::labels(t).next().unwrap();
    assert_eq!(&t[range], r"\label{ OK }");
    assert_eq!(id, "OK");
    for i in [1, 2, 16, 128, 10000] {
        let text = format!("\\ref{{{{{}", " ".repeat(i));
        assert_eq!(Numbering::default().resolve(&text), text);
        assert!(numbering::labels(&format!("\\label{{{}", "{".repeat(i))).next().is_none());
    }
}
#[test]
fn edits_keep_statement_labels_and_freshen_forward_destinations() {
    let source = "See \\eqref{b}.\n\n$$x\\label{b}$$\n\n:::callout{type=\"proof\"}\nA proof.\n:::";
    let doc = book(source, "");
    let engine = engine();
    let mut session = engine.session(doc).unwrap();
    let before = session.compose().unwrap();
    let at = source.find("A proof").unwrap();
    let after = session.edit(Edit::new(&before, 0, at..at + 1, "One")).unwrap().snapshot;
    let actual = visible(&after);
    assert!(actual.contains("Proof. One proof. \u{fffc}"), "{actual}");
    let (_, last) = after.pages().flat_map(Page::lines).find(|(_, l)| l.text().starts_with("Proof.")).unwrap();
    let sign = last.line.runs.last().unwrap();
    assert_eq!(sign.equation.as_ref().unwrap().formula.tex(), r"\square");
    assert_eq!(sign.start + sign.advance, last.line.measure);
    assert!(last.line.glyphs.last().unwrap().source().is_empty());
    let at = source.find("$$x").unwrap();
    let next = session.edit(Edit::new(&after, 0, at..at, "$$y\\label{y}$$\n\n")).unwrap().snapshot;
    assert!(visible(&next).contains("See (2)."), "{}", visible(&next));
    assert!(visible(&before).contains("See (1)."));
    assert_eq!(visible(&next), visible(&engine.compose(next.document()).unwrap()));
}
