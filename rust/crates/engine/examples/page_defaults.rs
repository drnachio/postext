//! Differential check for resolved binding, direction and regional rules.
use postext_engine::Styles;
use serde_json::{Value, json};
use std::io::{self, BufRead};
use std::time::Instant;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut inputs = Vec::<Value>::new();
    for line in io::stdin().lock().lines() {
        inputs.push(serde_json::from_str(&line?)?);
    }
    assert!(!inputs.is_empty());
    let mut different = 0;
    for v in &inputs {
        if let Some(rtl) = v["rtl"].as_bool() {
            if postext_engine::language::right_to_left(v["id"].as_str().unwrap()) != rtl {
                different += 1;
                println!("{v}");
            }
            continue;
        }
        let s = Styles::resolve(&v["config"], "en")?;
        let mut cjk = s.settings["cjk"].clone();
        cjk.as_object_mut().unwrap().remove("grid");
        let actual = json!({"binding":if s.page.right_binding{"right"}else{"left"},
            "rtl":s.body.rtl,"balance":s.page.balance,
            "widows":s.body.widows>1,"orphans":s.body.orphans>1,"cjk":cjk});
        if actual != v["settings"] {
            different += 1;
            println!("{}", json!({"id":v["id"],"expected":v["settings"],"native":actual}));
        }
    }
    let mut timings = Vec::new();
    if std::env::args().any(|a| a == "--bench") {
        for run in 0..106 {
            let at = Instant::now();
            for v in &inputs {
                std::hint::black_box(Styles::resolve(&v["config"], "en")?);
            }
            if run >= 5 {
                timings.push(at.elapsed().as_secs_f64() * 1000.);
            }
        }
    }
    eprintln!("{}", json!({"cases":inputs.len(),"different":different,"batchMs":timings}));
    if different > 0 {
        std::process::exit(1)
    }
    Ok(())
}
