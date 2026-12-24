//! Font-file replay. Decode original utterances and settings only.
//! The program does not supply the recorded break list or advances.
use super::dialogue::{Timer, candidates, show};
use postext_engine::{FontDescriptor, Result, Typesetter, comics::lettering::*};
use serde_json::{Value, json};

#[derive(Default)]
pub(super) struct Replay {
    pub drawing: bool,
    pub typeset: bool,
    pub glyphs: bool,
    pub alternatives: bool,
    letterer: panel::Letterer,
    painter: LetterPainter,
    faces: Typesetter,
    buffer: LetterWorker,
    breaker: Breaker,
}

fn number(n: &Value) -> usize {
    n.as_u64().unwrap() as usize
}
fn string(s: &Value) -> &str {
    s.as_str().unwrap()
}

fn read(t: &Value) -> Result<LetterText> {
    let s = string(&t["text"]);
    let mut at = 0;
    let mut raw = LetterText::default();
    let mut buf = [0u8; 4];
    for c in s.chars() {
        let m = &t["style"][at];
        let marks = Marks {
            bold: m["bold"] == true,
            italic: m["italic"] == true,
            baseline: m["script"].as_str().map(|b| if b == "sup" { Baseline::Super } else { Baseline::Sub }),
            orientation: m["orient"].as_str().map(|o| match o {
                "tcy" => Orientation::Combined(number(&m["orientId"])),
                "upright" => Orientation::Upright,
                "sideways" => Orientation::Sideways,
                _ => panic!(),
            }),
            ruby: m.get("ruby").map(|r| Reading {
                id: number(&r["id"]),
                text: string(&r["text"]).into(),
                group: r["group"] == true,
            }),
        };
        let mut offsets = [0; 2];
        for offset in &mut offsets[..c.len_utf16()] {
            *offset = number(&t["source"][at]);
            at += 1;
        }
        raw.append(c.encode_utf8(&mut buf), &marks, &offsets[..c.len_utf16()])?;
    }
    assert_eq!(show(&raw, 0), *t);
    Ok(raw)
}

fn style(s: &Value, locale: &str) -> Result<Style> {
    let size = s["fontSizePx"].as_f64().unwrap();
    let mut style = Presets::new(size, locale).styles()?.into_iter().find(|f| f.id.as_ref() == s["id"]).unwrap();
    text_style(s, &mut style);
    Ok(style)
}

pub(super) fn text_style(s: &Value, style: &mut Style) {
    style.size = s["fontSizePx"].as_f64().unwrap();
    style.family = string(&s["fontFamily"]).into();
    style.color = string(&s["color"]).into();
    style.line_height = s["lineHeight"].as_f64().unwrap();
    style.weight = number(&s["fontWeight"]) as u16;
    style.italic = s["italic"].as_bool();
    style.max_column_chars = number(&s["maxColumnChars"]);
    style.letter_spacing = s["letterSpacing"].as_f64().unwrap_or_default();
    style.uppercase = s["textTransform"] == "uppercase";
    style.align_start = s["align"] == "start";
    style.preserve_emphasis = s["emphasis"] == "as-written";
    style.aspect = s["aspect"].as_f64();
}

impl Replay {
    pub fn register(&mut self, info: &Value, data: &[u8]) -> Result<()> {
        let mut d = FontDescriptor::new(string(&info["family"]));
        d.weight = number(&info["weight"]) as u16;
        d.italic = info["italic"] == true || info["style"] == "italic";
        self.faces.register_font(d, data)?;
        Ok(())
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn load(
        root: &std::path::Path,
        panels: bool,
        books: bool,
        named: bool,
    ) -> std::result::Result<Self, Box<dyn std::error::Error>> {
        let mut replay = Self::default();
        let mut faces: Vec<Value> = if named {
            let mut profile: Value =
                serde_json::from_str(include_str!("../../../../migration/composed/named-faces.json"))?;
            serde_json::from_value(profile["faces"].take())?
        } else if books {
            serde_json::from_str(include_str!("../../../../migration/comics/sheet-faces.json"))?
        } else {
            serde_json::from_slice(&std::fs::read(root.join("rust/migration/comics/rank-faces.json"))?)?
        };
        if panels {
            let extra = std::fs::read(root.join("rust/migration/comics/panel-faces.json"))?;
            faces.extend(serde_json::from_slice::<Vec<Value>>(&extra)?);
        }
        for face in faces {
            let path = std::path::Path::new(string(&face[if named { "file" } else { "path" }]));
            let root = if named && face["origin"] == "cli" {
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../packages/postext-cli/fonts")
            } else {
                root.to_owned()
            };
            assert!(path.components().all(|c| matches!(c, std::path::Component::Normal(_))));
            replay.register(&face, &std::fs::read(root.join(path))?)?;
        }
        if named {
            // Families of the published recipes, fetched beside the others.
            let published = include_str!("../../../../migration/openers/public-faces.json");
            for face in serde_json::from_str::<Vec<Value>>(published)? {
                replay.register(&face, &std::fs::read(root.join(string(&face["file"])))?)?;
            }
            // The rest of them, for the replay of every public chapter.
            if std::env::var_os("POSTEXT_RECIPE_FACES").is_some() {
                let recipes = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
                let recipes = std::fs::read(recipes.join("../../migration/openers/recipe-faces.json"))?;
                for face in serde_json::from_slice::<Vec<Value>>(&recipes)? {
                    replay.register(&face, &std::fs::read(root.join(string(&face["file"])))?)?;
                }
            }
            // Lettering of the comics, from the files of the repository.
            let repository = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
            let comics = include_str!("../../../../migration/openers/comic-faces.json");
            for face in serde_json::from_str::<Vec<Value>>(comics)? {
                replay.register(&face, &std::fs::read(repository.join(string(&face["file"])))?)?;
            }
        }
        Ok(replay)
    }

    pub fn project(&mut self, row: &Value, rec: &mut impl Timer) -> Result<Value> {
        if row["markdown"].is_string() && row.get("ordinal").is_none() {
            return super::illustrated::book(row, &self.faces, rec, self.drawing);
        }
        if row.get("ordinal").is_some() {
            return super::illustrated::project(row, &mut self.letterer, &mut self.faces, rec);
        }
        if row.get("items").is_some() {
            return super::panels::project(
                row,
                &mut self.letterer,
                &mut self.faces,
                rec,
                self.alternatives,
                self.glyphs.then_some(&mut self.painter),
            );
        }
        let locale = string(&row["locale"]);
        let style = style(&row["style"], locale)?;
        let mut options = LetterOptions::new(&style, locale, row["opts"]["vertical"] == true);
        options.mirrored = row["opts"]["mirrored"] == true;
        let raw = read(&row["raw"])?;
        let prepared = self.buffer.prepare(&mut self.faces, &raw, options)?;
        if self.glyphs {
            let aspect = row["opts"]["aspect"].as_f64().unwrap();
            let pts = self.breaker.breaks(&prepared, options.breaks);
            let measure = self.buffer.measure(&mut self.faces, &prepared, options)?;
            let set = measure.search(&pts)?.typeset(aspect, None, 3)?;
            let direct = rec.sample("shaped", || {
                set.iter().map(|s| self.painter.paint(&mut self.faces, &prepared, s)).collect::<Result<Vec<_>>>()
            })?;
            return set
                .iter()
                .zip(&direct)
                .map(|(s, d)| super::display::drawing(&mut self.painter, &mut self.faces, &prepared, s, d))
                .collect();
        }
        if self.typeset {
            let aspect = row["opts"]["aspect"].as_f64().unwrap();
            let set = rec.sample("full", || {
                let pts = self.breaker.breaks(&prepared, options.breaks);
                let m = self.buffer.measure(&mut self.faces, &prepared, options)?;
                m.search(&pts)?.typeset(aspect, None, 3)
            })?;
            let pts = self.breaker.breaks(&prepared, options.breaks);
            let mut search = self.buffer.measure(&mut self.faces, &prepared, options)?.search(&pts)?;
            assert_eq!(search.typeset(aspect, None, 3)?, set);
            let reused = rec.sample("reuse", || search.typeset(aspect, None, 3))?;
            assert_eq!(set, reused);
            return Ok(set.iter().map(super::display::project).collect());
        }
        let pts = self.breaker.breaks(&prepared, options.breaks);
        let mut measure = self.buffer.measure(&mut self.faces, &prepared, options)?;
        let mut q = Vec::new();
        let end = prepared.sources().len();
        q.push(0..end);
        for j in 0..pts.len() {
            let start = if j == 0 { 0 } else { pts[j - 1].next };
            for pt in &pts[j..] {
                if start != 0 || pt.end != end {
                    q.push(start..pt.end)
                }
                if pt.forced {
                    break;
                }
            }
        }
        let advances =
            rec.sample("widths", || q.iter().map(|r| measure.width(r.clone())).collect::<Result<Vec<_>>>())?;
        let widths: Value = q.iter().zip(advances).map(|(r, w)| json!([r.start, r.end, w])).collect();
        let mut result = json!({"prepared":show(&prepared,0),"pts":candidates(&pts),"widths":widths,"rich":measure.rich(),
            "japanese":options.breaks.japanese});
        if !options.vertical {
            result["base"] = if measure.right_to_left() { "rtl" } else { "ltr" }.into()
        }
        Ok(result)
    }
}
