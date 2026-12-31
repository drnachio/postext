use super::{ROMAN, err, json as ask};
use postext_session::Host;
use serde_json::json;

#[test]
fn a_host_draws_the_scores_it_is_asked_for() {
    let mut h = Host::default();
    assert_eq!(ask(&mut h, json!({"op":"capabilities"}), &[])["musicScores"], true);
    ask(&mut h, json!({"op":"font","family":"EB Garamond"}), ROMAN);
    let source = "A tune.\n\n```abc\nX:1\nK:C\nCDEF|\n```\n";
    ask(&mut h, json!({"op":"open"}), source.as_bytes());
    ask(&mut h, json!({"op":"compose"}), &[]);
    let wanted = ask(&mut h, json!({"op":"scores"}), &[]);
    assert_eq!(wanted.as_array().unwrap().len(), 1);
    let mut drawn = wanted[0].clone();
    err(super::call(&mut h, json!({"op":"engrave","scores":[drawn]}), &[]), "configuration");
    drawn["systems"] = json!([{"width":300,"height":80,"svg":"<svg xmlns=\"http://www.w3.org/2000/svg\"/>"}]);
    assert_eq!(ask(&mut h, json!({"op":"engrave","scores":[drawn]}), &[])["revision"], 1);
    // The pages that lacked the music are gone.
    err(super::call(&mut h, json!({"op":"page","page":0}), &[]), "layout");
    ask(&mut h, json!({"op":"compose"}), &[]);
    assert_eq!(ask(&mut h, json!({"op":"scores"}), &[]), json!([]));
}

#[test]
fn score_systems_use_session_fonts_without_a_canvas_or_an_exporter() {
    const FACE: &[u8] = include_bytes!("../../../../../packages/postext-cli/fonts/OpenSans-400.ttf");
    let mut h = Host::default();
    assert_eq!(ask(&mut h, json!({"op":"capabilities"}), &[])["scoreSystem"], true);
    let source = br##"<svg viewBox="0 0 100 30">
        <defs><path id="label-rule" d="M1 1L4 2"/></defs>
        <use href="#label-rule" x="1" y="2"/>
        <g class="mNum"><text font-size="8" x="0" y="10" text-anchor="middle">4</text></g>
    </svg>"##;
    let cmd = json!({"op":"scoreSystem", "width":200, "textFont":"Labels", "items":true});
    let plain = ask(&mut h, cmd.clone(), source);
    assert_eq!(plain["items"][1]["sizePx"], 16.);
    ask(&mut h, json!({"op":"font","family":"Labels"}), FACE);
    let result = ask(&mut h, cmd.clone(), source);
    assert_eq!(result["height"], 60.);
    assert_eq!(result["items"].as_array().unwrap().len(), 2);
    assert_eq!(result["items"][0]["d"], "M4 6L10 8");
    let label = &result["items"][1];
    // Times reserves half an em for the digit. Here the registered
    // regular face supplies the italic request at 1171 / 2048 em.
    assert!((label["sizePx"].as_f64().unwrap() - 16. * 1024. / 1171.).abs() < 1e-8);
    assert_eq!(label["italic"], true);
    assert_eq!(label["anchor"], "middle");
    assert!((result["left"].as_f64().unwrap() + 4.).abs() < 1e-8);
    assert!(result["svg"].as_str().unwrap().contains("font-size=\"13.99\""));
    ask(&mut h, json!({"op":"open"}), b"An open chapter.");
    let mut compact = cmd;
    compact["items"] = false.into();
    let drawn = ask(&mut h, compact.clone(), source);
    assert!(drawn.get("items").is_none());
    assert_eq!(drawn["svg"], result["svg"]);
    compact["numbered"] = false.into();
    let hidden = ask(&mut h, compact, source);
    assert_eq!(hidden["left"], 0.);
    assert!(!hidden["svg"].as_str().unwrap().contains("<text"));
}

#[test]
fn score_systems_fit_the_kerned_italic_bar_number_eleven() {
    const ITALIC: &[u8] = include_bytes!("../../../../../packages/postext-cli/fonts/EBGaramond-400i.ttf");
    let mut h = Host::default();
    ask(&mut h, json!({"op":"font","family":"EB Garamond","italic":true}), ITALIC);
    let source = br#"<svg viewBox="0 0 100 30">
        <g class="mNum"><text font-size="15.302961570102244" x="10" y="12">11</text></g>
    </svg>"#;
    let cmd = json!({"op":"scoreSystem", "width":100, "textFont":"EB Garamond", "items":true});
    let result = ask(&mut h, cmd, source);
    // HarfBuzz gives 872 + 1024 units in Times Italic, 480 + 480 in EB Garamond.
    // Counting two half-em digits loses the first pair adjustment.
    let fitted = 15.302961570102244 * (1896. / 2048.) / (960. / 1000.);
    assert!((result["items"][0]["sizePx"].as_f64().unwrap() - fitted).abs() < 1e-8);
    assert!(result["svg"].as_str().unwrap().contains("font-size=\"14.76\""));
}

#[test]
fn score_systems_select_the_file_that_contains_the_label() {
    const NUMBERS: &[u8] = include_bytes!("../../../../../packages/postext-cli/fonts/OpenSans-400.ttf");
    let mut h = Host::default();
    let command = json!({"op":"scoreSystem", "width":100, "textFont":"Labels","items":true});
    let source = br#"<svg viewBox="0 0 100 30"><text font-size="16" x="10" y="12">4</text></svg>"#;
    ask(&mut h, json!({"op":"font","family":"Labels","unicodeRange":"U+0030-0039"}), NUMBERS);
    let digits = ask(&mut h, command.clone(), source);
    assert!((digits["items"][0]["sizePx"].as_f64().unwrap() - 16. * 1024. / 1171.).abs() < 1e-8);
    // A later file in the same cut has a different .notdef advance.
    ask(&mut h, json!({"op":"font","family":"Labels","unicodeRange":"U+0041-005A"}), ROMAN);
    assert_eq!(ask(&mut h, command, source), digits);
}

#[test]
fn score_systems_require_finite_dimensions_and_bounded_local_references() {
    let mut h = Host::default();
    let command = json!({"op":"scoreSystem","width":130,"textFont":"Text"});
    for svg in [
        "<svg/>",
        "<svg viewBox='0 0 1 1e309'/>",
        "<svg viewBox='0 0 1 1'><defs><use id='k' href='#k'/></defs><use href='#k'/></svg>",
    ] {
        assert!(ask(&mut h, command.clone(), svg.as_bytes()).is_null());
    }
    let deep = format!("<svg viewBox='0 0 1 1'><text>{}{}</text></svg>", "<tspan>".repeat(90), "</tspan>".repeat(90));
    assert!(ask(&mut h, command, deep.as_bytes()).is_null());
}
