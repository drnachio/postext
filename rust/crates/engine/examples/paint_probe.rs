//! Compare visible text and rules independently of drawing command batching.
mod support;
use postext_engine::{
    Brush, Chapter, Color, Command, Document, Engine, Owner, Path, Snapshot,
    vdt::{LineRole, Role},
};
use serde_json::{Value, json};
use std::io::{self, BufRead};
use support::px;

struct Run {
    text: String,
    start: f64,
    width: f64,
    style: Value,
}
fn hex(c: Color) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
}

fn project(doc: &Snapshot) -> Value {
    let mut text = vec![];
    let mut rules = vec![];
    for page in doc.pages() {
        let mut furniture = false;
        for cmd in doc.display_list(page.index).unwrap().commands {
            match cmd {
                Command::Push(group) => match group.owner {
                    Owner::Decoration => furniture = true,
                    Owner::Fragment(..) => furniture = false,
                    Owner::Line(address, line) => {
                        let kind = if let Some(id) = address {
                            match (&doc.fragment(id.location).unwrap().role, line.role) {
                                (_, LineRole::Marker) => "marker",
                                (Role::Heading(_), _) => "heading",
                                (Role::ListItem(_), _) => "list",
                                (Role::Quote, _) => "quote",
                                _ => "body",
                            }
                        } else {
                            "furniture"
                        };
                        let mut runs: Vec<Run> = vec![];
                        for run in line.line.runs.iter() {
                            let r = doc.fonts().get(run.font).unwrap().descriptor();
                            let style = json!([&*r.family, r.weight, r.italic, px(run.size), hex(run.color)]);
                            let x = line.origin().x + run.start;
                            let s = line.line.run_text(run).unwrap();
                            if let Some(last) = runs.last_mut()
                                && last.style == style
                                && (last.start + last.width - x).abs() < 0.001
                            {
                                last.text.push_str(s);
                                last.width += run.advance;
                            } else {
                                runs.push(Run { text: s.to_string(), start: x, width: run.advance, style })
                            }
                        }
                        let spans: Vec<_> = runs
                            .into_iter()
                            .map(|r| {
                                let mut a = vec![json!(r.text), json!(px(r.start)), json!(px(r.width))];
                                a.extend_from_slice(r.style.as_array().unwrap());
                                a
                            })
                            .collect();
                        text.push(json!([page.index, kind, line.text(), px(line.baseline()), spans]));
                    }
                    _ => {}
                },
                Command::Path(Path::Rect(b), Brush::Fill(c, _)) if furniture => {
                    if b.width > b.height {
                        rules.push(json!([
                            page.index,
                            px(b.x),
                            px(b.center().y),
                            px(b.right()),
                            px(b.center().y),
                            px(b.height),
                            hex(c)
                        ]));
                    } else {
                        rules.push(json!([
                            page.index,
                            px(b.center().x),
                            px(b.y),
                            px(b.center().x),
                            px(b.bottom()),
                            px(b.width),
                            hex(c)
                        ]));
                    }
                }
                _ => {}
            }
        }
    }
    json!({"text":text,"rules":rules})
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let e = Engine::with_fonts(support::fonts()?);
    let (mut docs, mut lines, mut rules, mut diffs) = (0, 0, 0, 0);
    for line in io::stdin().lock().lines() {
        let v: Value = serde_json::from_str(&line?)?;
        let source = v["markdown"].as_str().unwrap();
        let book = Document::book(
            "Untitled",
            v["config"]["locale"].as_str().unwrap_or("en"),
            vec![Chapter::new("x.md", "", source)],
            v["config"].clone(),
        )?;
        let view = e.compose(&book)?;
        let result = project(&view);
        for key in ["text", "rules"] {
            let expected = v["reference"]["paint"][key].as_array().unwrap();
            let native = result[key].as_array().unwrap();
            for index in 0..expected.len().max(native.len()) {
                if expected.get(index) != native.get(index) {
                    diffs += 1;
                    println!(
                        "{}",
                        json!({"id":v["id"],"field":key,"index":index,"expected":expected.get(index),"native":native.get(index)})
                    );
                }
            }
        }
        docs += 1;
        lines += result["text"].as_array().unwrap().len();
        rules += result["rules"].as_array().unwrap().len();
    }
    eprintln!("{docs} documents, {lines} painted lines, {rules} rules, {diffs} differences");
    if docs == 0 || diffs > 0 {
        std::process::exit(1)
    }
    Ok(())
}
