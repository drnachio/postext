use super::{Host, ROMAN, call, err, json};
use serde_json::Value;

#[test]
fn predicted_cells_keep_sources_and_a_distinct_baseline() {
    let jp =
        include_bytes!("../../../../../packages/postext-pdf/src/__tests__/fixtures/cjk/noto-serif-jp-vertical.ttf");
    let book: Value = serde_json::from_str(include_str!("../../../../migration/reading-book.json")).unwrap();
    let raw = "本の！？本12本".as_bytes();
    for mode in ["vertical-rl", "vertical-lr"] {
        let mut h = Host::default();
        assert_eq!(json(&mut h, json!({"op":"capabilities"}), b"")["previewGlyphs"], true);
        json(&mut h, json!({"op":"font","family":"Noto Serif JP"}), jp);
        let mut config = book["config"].clone();
        config["layout"]["writingMode"] = mode.into();
        json(&mut h, json!({"op":"open","config":config,"locale":"ja"}), raw);
        json(&mut h, json!({"op":"compose"}), b"");
        let line = json!({"op":"line","page":0,"fragment":0,"line":0,"glyphs":true});
        let before = json(&mut h, line.clone(), b"");
        let edit = "？！".as_bytes();
        let mut cmd = json!({"op":"preview","chapter":0,"start":6,"end":12,"unit":"utf8","revision":0});
        let plain = json(&mut h, cmd.clone(), edit);
        assert!(plain["lines"][0].get("glyphs").is_none());
        cmd["glyphs"] = false.into();
        assert_eq!(json(&mut h, cmd.clone(), edit), plain);
        cmd["glyphs"] = 1.into();
        err(call(&mut h, cmd.clone(), edit), "configuration");
        cmd["glyphs"] = true.into();
        cmd["start"] = 7.into();
        err(call(&mut h, cmd.clone(), edit), "invalid-position");
        cmd["start"] = 6.into();
        let p = json(&mut h, cmd.clone(), edit);
        let proposed = &p["lines"][0];
        assert_eq!(proposed["text"], "本の？！本12本");
        assert_eq!(proposed["writing"], mode);
        assert_eq!(proposed["alphabeticBaseline"], 47.68);
        assert_eq!(proposed["baseline"], 34.0);
        let owners: Vec<_> = proposed["runs"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["combined"] == true)
            .map(|r| (&r["glyphs"], &r["bytes"]))
            .collect();
        assert_eq!(json!(owners), json!([[[2, 4], [6, 12]], [[5, 7], [15, 17]]]));
        assert_eq!(json(&mut h, line.clone(), b""), before);
        assert_eq!(call(&mut h, json!({"op":"source","chapter":0}), b"").bytes, raw);
        let mut commit = cmd.clone();
        commit["op"] = "edit".into();
        commit.as_object_mut().unwrap().remove("glyphs");
        assert_eq!(json(&mut h, commit, edit)["reflow"], "paragraph");
        err(call(&mut h, cmd, edit), "stale-revision");
        let after = json(&mut h, line, b"");
        assert_eq!(after["glyphs"], proposed["glyphs"]);
        assert_eq!(after["runs"], proposed["runs"]);
        let relative = after["alphabeticBaseline"].as_f64().unwrap() - after["origin"][0].as_f64().unwrap();
        assert!((relative - 47.68).abs() < 1e-8);
    }
}

#[test]
fn code_frames_reference_the_projected_text_and_runs() {
    let mut h = Host::default();
    json(&mut h, json!({"op":"font","family":"EB Garamond"}), ROMAN);
    let config = json!({"bodyText":{"fontFamily":"EB Garamond"},"codeStyle":{"fontFamily":"EB Garamond",
        "inline":{"paddingX":{"value":4,"unit":"px"},"borderWidth":{"value":0.5,"unit":"px"}}}});
    let raw = "Try `echo Café` now.";
    json(&mut h, json!({"op":"open","config":config}), raw.as_bytes());
    json(&mut h, json!({"op":"compose"}), b"");
    let cmd = json!({"op":"preview","glyphs":true,"chapter":0,"start":0,"end":3,"unit":"utf8","revision":0});
    let p = json(&mut h, cmd, b"Use");
    let row = &p["lines"][0];
    let border = &row["codeBoxes"][0];
    assert_eq!(border["bytes"], json!([4, 14]));
    assert_eq!(border["frame"]["paddingX"], 4.);
    assert!(border["frame"]["label"].is_null());
    let index = |i: usize| border["runs"][i].as_u64().unwrap() as usize;
    let runs = &row["runs"].as_array().unwrap()[index(0)..index(1)];
    assert_eq!(runs.first().unwrap()["bytes"][0], 4);
    assert_eq!(runs.last().unwrap()["bytes"][1], 14);
    assert!(row.get("alphabeticBaseline").is_none());
}
