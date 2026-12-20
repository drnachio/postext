//! Differential check for resolved binding, direction and regional rules.
use postext_engine::Styles;
use serde_json::{Value, json};
use std::io::{self, BufRead};
use std::time::Instant;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let inputs = io::stdin()
        .lock()
        .lines()
        .map(|line| -> Result<Value, Box<dyn std::error::Error>> { Ok(serde_json::from_str(&line?)?) })
        .collect::<Result<Vec<_>, _>>()?;
    assert!(!inputs.is_empty());
    let mut different = 0;
    for v in &inputs {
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
