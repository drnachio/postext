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
