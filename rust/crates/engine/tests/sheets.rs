use postext_engine::{Brush, Chapter, Command, Document, Engine, Owner, Path, Point, Rect, Snapshot, Styles};
use serde_json::{Value, json};

fn sheet(cut: Value) -> Snapshot {
    let mut e = Engine::new();
    let font: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
    e.register_font("EB Garamond", font).unwrap();
    let conf = json!({"page":{"dpi":72,"width":300,"height":400,"margins":{"top":24,"bottom":24,"left":24,"right":24},"cutLines":cut},"layout":{"layoutType":"single"}});
    let content = "Word after word and another. A second sentence.\n\n:::pagebreak\n\nA final page.";
    let d = Document::book("Sheet", "en", vec![Chapter::new("one.md", "", content)], conf).unwrap();
    e.compose(&d).unwrap()
}

#[test]
fn the_same_body_is_translated_with_its_source_hits_and_master() {
    let plain = sheet(json!(false));
    let cut = sheet(json!({"enabled":true,"bleed":9,"markOffset":6,"markLength":12,"foldMarks":[100,200]}));
    assert_eq!(plain.page_count(), 2);
    assert_eq!(cut.page_count(), plain.page_count());
    for (p, q) in plain.pages().zip(cut.pages()) {
        assert_eq!(p.bounds, p.trim);
        assert_eq!(p.bounds, p.bleed);
        assert_eq!(p.crop_marks().count(), 0);
        assert_eq!(q.bounds, Rect::new(0., 0., 354., 454.));
        assert_eq!(q.trim, Rect::new(27., 27., 300., 400.));
        assert_eq!(q.bleed, Rect::new(18., 18., 318., 418.));
        assert_eq!(q.content, Rect::new(51., 51., 252., 352.));
        assert_eq!(q.crop_marks().count(), 12);
        let p_line = p.lines().next().unwrap().1;
        let q_line = q.lines().next().unwrap().1;
        let a = p_line.bounds.center();
        let b = q_line.bounds.center();
        assert_eq!(p_line.text(), q_line.text());
        assert!((b.x - a.x - 27.).abs() < 1e-8 && (b.y - a.y - 27.).abs() < 1e-8);
        assert_eq!(plain.hit_test(p.index, a).unwrap().source, cut.hit_test(q.index, b).unwrap().source);
        assert!(cut.hit_test(q.index, Point::new(6., 27.)).is_none());
        let marks = q.crop_marks().collect::<Vec<_>>();
        assert_eq!(marks[0].from, Point::new(18., 27.));
        assert_eq!(marks[0].to, Point::new(6., 27.));
        assert_eq!(marks[8].from, Point::new(127., 18.));
        assert_eq!(marks[11].to, Point::new(227., 448.));
        let mut registered = false;
        let mut strokes = vec![];
        cut.paint(q.index, None, |cmd| {
            match cmd {
                Command::Push(g) if matches!(g.owner, Owner::Bleed) => assert_eq!(g.clip, Some(q.bleed)),
                Command::Push(g) if matches!(g.owner, Owner::Registration) => registered = true,
                Command::Path(Path::Rule(a, b), Brush::Stroke(_, w)) if registered => {
                    assert_eq!(w, 0.25);
                    strokes.push((a, b));
                }
                _ => (),
            }
            Ok(())
        })
        .unwrap();
        assert_eq!(strokes, marks.iter().map(|m| (m.from, m.to)).collect::<Vec<_>>());
    }
}

#[test]
fn legacy_switch_defaults_and_invalid_dimensions() {
    let v = sheet(json!(true));
    let inset = v.page(0).unwrap().trim.x;
    assert!((inset - 11. * 72. / 25.4).abs() < 1e-8);
    let s = sheet(json!({"enabled":true,"bleed":3,"markOffset":9,"markLength":10}));
    let m = s.page(0).unwrap().crop_marks().next().unwrap();
    assert_eq!(m.from.x, 13.);
    assert_eq!(m.to.x, 3.);
    let invalid = json!({"page":{"cutLines":{"enabled":true,"bleed":-3}}});
    assert!(Styles::resolve(&invalid, "en").is_err());
}

#[test]
fn a_fold_reports_only_the_nearest_line_on_each_trimmed_sheet() {
    use postext_engine::{CancellationToken, PreflightOptions, preflight::Check};
    let marks = json!({"enabled":true,"bleed":9,"markOffset":6,"markLength":12,"foldMarks":[45]});
    let view = sheet(marks);
    let cancel = CancellationToken::new();
    let options = PreflightOptions { page_offset: 9, ..Default::default() };
    let report = view.preflight_with(&options, &cancel, |_| {}).unwrap();
    let folds: Vec<_> = report.issues.iter().filter(|i| matches!(i.check, Check::FoldText { .. })).collect();
    let findings = view.tree_preflight(&options, false, &cancel).unwrap();
    let printed: Vec<_> = findings.iter().filter(|v| v["kind"] == "foldText").collect();
    assert_eq!(printed.len(), 2);
    assert_eq!(folds.len(), printed.len());
    for (page, (issue, wire)) in view.pages().zip(folds.into_iter().zip(printed)) {
        let line = page.lines().next().unwrap().1;
        assert_eq!(issue.page, 9 + page.index);
        assert!(issue.source.is_some());
        assert_eq!(issue.rect, Some(line.bounds));
        let excerpt: String = line.text().chars().take(40).collect();
        assert_eq!(issue.check, Check::FoldText { text: excerpt.clone(), distance: 0. });
        assert_eq!(wire["pageIndex"], issue.page);
        assert_eq!(wire["distanceMm"], 0.);
        assert_eq!(wire["text"], excerpt);
        assert!(wire["sourceStart"].is_number());
    }
    assert!(view.tree_preflight(&options, true, &cancel).unwrap().iter().all(|i| i["kind"] != "foldText"));
    assert!(sheet(json!(true)).preflight().unwrap().issues.iter().all(|i| i.kind() != "foldText"));
}
