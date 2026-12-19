use postext_engine::Styles;
use serde_json::Value;

#[test]
fn whole_character_grid_matches_original_columns_and_vertical_margins() {
    let data: Value = serde_json::from_str(include_str!("../../../migration/baseline/grid.json")).unwrap();
    let mut failures = 0;
    for (i, c) in data["cases"].as_array().unwrap().iter().enumerate() {
        let cfg = &c["config"];
        let expected = &c["geometry"];
        let styles = Styles::resolve(cfg, cfg["locale"].as_str().unwrap_or("en")).unwrap();
        let p = &styles.page;
        let g = styles.grid.unwrap();
        let r = p.content_area(0);
        let m = p.margins;
        for (actual, refval) in [
            (g.em, &expected["em"]),
            (g.pitch, &expected["pitch"]),
            (g.chars_per_line as f64, &expected["charsPerLine"]),
            (g.lines_per_page as f64, &expected["linesPerPage"]),
            (g.gutter_em as f64, &expected["gutterEm"]),
            (p.columns as f64, &expected["columns"]),
            (g.side_chars as f64, &expected["sideChars"]),
            (g.writing.measure(r), &expected["inline"]),
            (g.writing.depth(r), &expected["block"]),
            (m.top, &expected["margins"]["top"]),
            (m.bottom, &expected["margins"]["bottom"]),
            (m.right, &expected["margins"]["right"]),
            (m.left, &expected["margins"]["left"]),
        ] {
            if (actual - refval.as_f64().unwrap()).abs() > 1e-6 {
                eprintln!("{i} got {actual} expected {refval}");
                failures += 1;
                break;
            }
        }
        assert_eq!(g.writing.vertical(), expected["vertical"].as_bool().unwrap());
        for frame in p.frames(0, false) {
            let chars = (g.writing.measure(frame) / g.em).round() as usize;
            assert!(chars == g.chars_per_line || chars == g.side_chars);
            assert!(g.cell(frame, g.lines_per_page - 1, chars - 1).is_some());
            assert!(g.cell(frame, g.lines_per_page, 0).is_none());
            assert!(g.cell(frame, 0, chars).is_none());
        }
    }
    assert_eq!(failures, 0)
}
