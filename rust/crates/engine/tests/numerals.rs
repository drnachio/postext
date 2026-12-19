use postext_engine::format_numeral;
#[test]
fn original_series() {
    let v: serde_json::Value = serde_json::from_str(include_str!("../../../migration/baseline/numerals.json")).unwrap();
    let mut tested = 0;
    for (i, key) in v["formats"].as_array().unwrap().iter().enumerate() {
        for (j, n) in v["inputs"].as_array().unwrap().iter().enumerate() {
            if let Some(expected) = v["values"][i][j].as_str() {
                let actual = format_numeral(n.as_i64().unwrap(), key.as_str().unwrap());
                assert_eq!(actual, expected, "{key} {n}");
                tested += 1
            }
        }
        assert!(format_numeral(i64::MAX, key.as_str().unwrap()).len() < 256)
    }
    assert_eq!(tested, 2566);
}
