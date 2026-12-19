//! Match the shipped profiles in all four intents. The measurements use
//! unrounded values, independent of the textual representation of floats.
use postext_engine::Result;
use postext_engine::color::*;
use serde_json::{Value, json};
use std::io::{self, BufRead};
use std::{hint::black_box, time::Instant};

fn lab(l: Lab) -> [f64; 3] {
    [l.l, l.a, l.b]
}
fn check(got: &Value, expected: &Value, peak: &mut f64) -> bool {
    match (got, expected) {
        (Value::Array(a), Value::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(x, y)| check(x, y, peak)),
        (Value::Number(a), Value::Number(b)) => {
            let error = (a.as_f64().unwrap() - b.as_f64().unwrap()).abs();
            *peak = peak.max(error);
            error <= 1e-8
        }
        _ => got == expected,
    }
}
fn load(id: &str) -> Result<IccProfile> {
    if id == "srgb" {
        IccProfile::parse(srgb_profile_bytes())
    } else {
        PressProfile::find(id).expect("unknown profile in projection").load()
    }
}
fn run(profile: &IccProfile, intent: Intent, transform: Option<&OutputTransform>, rgb: Rgb) -> Result<Value> {
    if let Some(t) = transform {
        let c = t.from_rgb(rgb);
        let relative = t.to_lab(c, false);
        let paper = t.to_lab(c, true);
        let dst = profile.device_to_xyz(&[rgb[0], rgb[1], rgb[2], 0.13], intent)?;
        Ok(json!([
            rgb,
            c,
            lab(relative),
            lab(paper),
            t.proof(c, false),
            t.proof(c, true),
            dst,
            t.from_xyz(dst),
            lab(profile.cmyk_to_lab(c, intent)?),
            profile.lab_to_cmyk(relative, intent)?,
            coverage(c)
        ]))
    } else {
        let l = Lab::from_rgb(rgb);
        Ok(json!([rgb, profile.device_to_xyz(&rgb, intent)?, lab(l), l.to_rgb()]))
    }
}
fn bench<T>(mut f: impl FnMut() -> T) -> Value {
    for _ in 0..5 {
        black_box(f());
    }
    let mut t = [0.; 101];
    for v in &mut t {
        let start = Instant::now();
        let value = f();
        *v = start.elapsed().as_secs_f64() * 1000.;
        black_box(value);
    }
    t.sort_by(f64::total_cmp);
    json!({"p50":t[50],"p95":t[95],"p99":t[99]})
}
fn measure(id: &str, profile: &IccProfile, values: &[Rgb]) -> Result<Value> {
    let parse = bench(|| IccProfile::parse(black_box(profile.bytes().clone())).unwrap());
    let channels = profile.info().color_space.channels();
    let input = bench(|| {
        values
            .iter()
            .map(|[r, g, b]| {
                profile.device_to_xyz(black_box(&[*r, *g, *b, 0.13][..channels]), Intent::Relative).unwrap()[1]
            })
            .sum::<f64>()
    });
    let mut v = json!({"id":id,"parse":parse,"input":input});
    if channels == 4 {
        let out = OutputTransform::new(profile.clone(), TransformOptions::default())?;
        v["process"] = bench(|| {
            values
                .iter()
                .map(|rgb| {
                    let c = out.from_rgb(black_box(*rgb));
                    out.proof(c, true)[0] + c[3]
                })
                .sum::<f64>()
        });
    }
    Ok(v)
}
fn pixels(id: &str) -> Result<Value> {
    use postext_engine::CancellationToken;
    let token = CancellationToken::new();
    let t = OutputTransform::new(load(id)?, TransformOptions::default())?;
    let sep = SeparationLut::new(&t, 17, &token)?;
    let soft = ProofLut::new(&t, 17, true, &token)?;
    let rgba: Vec<_> = (0..1024).map(|i| ((i * 31 + i / 4 * 47) % 256) as u8).collect();
    let (mut inks, mut alpha, mut flat, mut proof) = (vec![0; 1024], vec![0; 256], vec![0; 1024], vec![0; 1024]);
    assert!(sep.apply(&rgba, &mut inks, Some(&mut alpha))?);
    assert!(!sep.apply(&rgba, &mut flat, None)?);
    soft.apply(&rgba, &mut proof)?;
    Ok(json!({"id":id,"inks":inks,"alpha":alpha,"flat":flat,"proof":proof}))
}
fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let timed = std::env::args().any(|a| a == "--bench");
    let (mut n, mut peak, mut failures, mut stats) = (0, 0., 0, vec![]);
    let mut profiles = 0;
    for row in io::stdin().lock().lines() {
        let value: Value = serde_json::from_str(&row?)?;
        if let Some(id) = value["id"].as_str() {
            let got = pixels(id)?;
            for k in ["alpha", "inks", "flat", "proof"] {
                let a = got[k].as_array().unwrap();
                let b = value[k].as_array().unwrap();
                for i in 0..a.len().max(b.len()) {
                    n += 1;
                    if a.get(i) != b.get(i) {
                        failures += 1;
                        println!("{}", json!({"id":id,"field":k,"index":i,"actual":a.get(i),"expected":b.get(i)}));
                    }
                }
            }
            profiles += 1;
            continue;
        }
        let expected = &value["meta"];
        let id = expected["id"].as_str().ok_or("missing id")?;
        let profile = load(id)?;
        profiles += 1;
        let info = profile.info();
        let name = std::str::from_utf8(&info.device_class)?;
        let actual = json!({"id":id,"version":f64::from(info.version.0)+f64::from(info.version.1)/10.,
            "hash":format!("{:08x}",info.fingerprint),"description":info.description,"copyright":info.copyright,
            "deviceClass":name,"colorSpace":info.color_space.name(),"pcs":match info.pcs{Pcs::Xyz=>"XYZ",Pcs::Lab=>"Lab"},
            "white":info.white,"black":info.black});
        // JSON has one number type. A header can spell a unit white
        // channel as either 1 or 1.0. All header values must match exactly.
        let mut metadata_delta = 0.;
        let same = actual.as_object().unwrap().len() == expected.as_object().unwrap().len()
            && actual
                .as_object()
                .unwrap()
                .iter()
                .all(|(key, value)| expected.get(key).is_some_and(|e| check(value, e, &mut metadata_delta)));
        if !same || metadata_delta != 0. {
            failures += 1;
            println!("{}", json!({"id":id,"actual":actual,"expected":expected}))
        }
        for (index, set) in value["sets"].as_array().unwrap().iter().enumerate() {
            let intent = match set["intent"].as_str().unwrap() {
                "perceptual" => Intent::Perceptual,
                "relative" => Intent::Relative,
                "saturation" => Intent::Saturation,
                "absolute" => Intent::Absolute,
                _ => return Err("unknown intent".into()),
            };
            let t = if id == "srgb" {
                None
            } else {
                let t = OutputTransform::new(
                    profile.clone(),
                    TransformOptions {
                        intent,
                        black_point_compensation: set["blackPointCompensation"].as_bool().unwrap(),
                        preserve_neutrals: set["preserveNeutrals"].as_bool().unwrap(),
                    },
                )?;
                if !check(&json!(lab(t.black_point())), &set["blackPoint"], &mut peak) {
                    failures += 1;
                    println!("{}", json!({"id":id,"blackPoint":lab(t.black_point()),"expected":set["blackPoint"]}))
                }
                Some(t)
            };
            let mut colors = vec![];
            for row in set["values"].as_array().unwrap() {
                let rgb: Rgb = serde_json::from_value(row[0].clone())?;
                colors.push(rgb);
                let actual = run(&profile, intent, t.as_ref(), rgb)?;
                n += 1;
                if !check(&actual, row, &mut peak) {
                    failures += 1;
                    println!("{}", json!({"id":id,"intent":set["intent"],"actual":actual,"expected":row}))
                }
            }
            if index == 0 && timed {
                stats.push(measure(id, &profile, &colors)?)
            }
        }
    }
    eprintln!("{profiles} profiles, {n} samples, {failures} differences, maximum absolute error {peak:e}");
    if failures > 0 || profiles == 0 {
        std::process::exit(1)
    }
    if timed {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({"unit":"ms","n":101,"warmup":5,"colors":106,"stats":stats}))?
        )
    }
    Ok(())
}
