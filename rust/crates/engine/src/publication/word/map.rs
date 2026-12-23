//! Bookmarks and compressed source maps use chapter-local UTF-16 units.
//! Consecutive source units and generated characters each form a run.
use super::{Error, Result, Writer, Xml};
use crate::{CONFIG_VERSION, Chapter, runtime::Job};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{fmt::Write, ops::Range};

pub(super) const NAMESPACE: &str = "https://postext.dev/ns/docx-map/1";
// Version 1 uses FNV-1a over UTF-8. Stream across chapters to avoid
// concatenating the book twice to derive the review ID and digest.
const OFFSET: u64 = 0xcbf29ce484222325;
fn fold(h: u64, s: &str) -> u64 {
    fold_bytes(h, s.as_bytes())
}
fn fold_bytes(h: u64, bytes: &[u8]) -> u64 {
    bytes.iter().fold(h, |h, &b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}
pub(super) fn hash_bytes(bytes: &[u8]) -> String {
    format!("{:016x}", fold_bytes(OFFSET, bytes))
}
pub(super) fn hash(s: &str) -> String {
    format!("{:016x}", fold(OFFSET, s))
}
pub(super) fn guid(s: &str) -> String {
    let raw = format!("{}{}", hash(s), hash(&format!("{s}\0guid"))).to_ascii_uppercase();
    format!("{{{}-{}-{}-{}-{}}}", &raw[..8], &raw[8..12], &raw[12..16], &raw[16..20], &raw[20..])
}
pub(super) fn base36(mut n: usize) -> String {
    let mut buf = Vec::new();
    loop {
        buf.push(char::from_digit((n % 36) as u32, 36).unwrap());
        n /= 36;
        if n == 0 {
            break;
        }
    }
    buf.into_iter().rev().collect()
}

/// Only a verbatim slice of the exported chapter can own editable
/// words. A transformed value may still be printed and protected.
pub(super) fn figure_range(
    doc: &crate::Document,
    block: Option<crate::SourceRange>,
    word: &crate::markup::FigureWord,
) -> Option<crate::SourceRange> {
    if !word.verbatim {
        return None;
    }
    let at = block?.units(doc, word.source.clone())?;
    let text = doc.chapter(at.chapter)?.source.slice(at.bytes()).ok()?;
    (text.as_ref() == word.text.as_ref()).then_some(at)
}

#[derive(Default)]
pub(super) struct Fragment {
    pub text: String,
    pub units: usize,
    runs: Vec<i64>,
    formats: Vec<Value>,
    atoms: Vec<Value>,
}
impl Fragment {
    pub fn unit(&mut self, source: Option<usize>) {
        let s = source.map_or(-1, |v| v as i64);
        let n = self.runs.len();
        if n >= 2
            && (if s < 0 {
                self.runs[n - 2] < 0
            } else {
                self.runs[n - 2] >= 0 && s == self.runs[n - 2] + self.runs[n - 1]
            })
        {
            self.runs[n - 1] += 1;
        } else {
            self.runs.extend([s, 1]);
        }
        self.units += 1;
    }
    pub fn atom(&mut self, kind: &str, text: &str, source: Range<usize>, fingerprint: Option<String>) {
        let mut a = json!({"at":self.units,"start":source.start,"end":source.end,"kind":kind});
        if let Some(h) = fingerprint {
            a["hash"] = Value::String(h);
        }
        self.atoms.push(a);
        self.text.push_str(text);
        for _ in text.encode_utf16() {
            self.unit(None)
        }
    }
    pub fn position(&mut self, at: usize, kind: &str, source: Range<usize>) {
        self.atoms.push(json!({"at":at,"start":source.start,"end":source.end,"kind":kind}));
    }
    pub fn extent(&self) -> Option<Range<usize>> {
        let mut start = usize::MAX;
        let mut end = 0;
        for r in self.runs.as_chunks::<2>().0.iter().filter(|r| r[0] >= 0) {
            start = start.min(r[0] as usize);
            end = end.max((r[0] + r[1]) as usize);
        }
        // A terminal placeholder may occupy only one display unit but
        // represents the complete note call, equation or reference.
        for atom in &self.atoms {
            if let (Some(a), Some(b)) = (atom["start"].as_u64(), atom["end"].as_u64()) {
                start = start.min(a as usize);
                end = end.max(b as usize);
            }
        }
        (start < end).then_some(start..end)
    }
    /// Replace the placeholder units of a positioned design label. Inline
    /// formatting still uses the original visible offsets.
    pub fn project(&mut self, positions: Vec<Option<usize>>) {
        debug_assert_eq!(positions.len(), self.units);
        self.units = 0;
        self.runs.clear();
        for pos in positions {
            self.unit(pos);
        }
    }
    pub fn format(&mut self, start: usize, flags: &str, href: Option<&str>) {
        self.run_format(start, flags, href, None)
    }
    pub fn run_format(&mut self, start: usize, flags: &str, href: Option<&str>, source_italic: Option<bool>) {
        if start == self.units || (flags.is_empty() && href.is_none() && source_italic.is_none()) {
            return;
        }
        if let Some(last) = self.formats.last_mut()
            && last["end"] == start
            && last["flags"] == flags
            && last["href"].as_str() == href
            && last["sourceItalic"].as_bool() == source_italic
        {
            last["end"] = json!(self.units);
            return;
        }
        let mut f = json!({"start":start,"end":self.units,"flags":flags});
        if let Some(h) = href {
            f["href"] = json!(h);
        }
        if let Some(italic) = source_italic {
            f["sourceItalic"] = Value::Bool(italic);
        }
        self.formats.push(f);
    }
}

pub(super) struct Origin<'a> {
    pub chapter: usize,
    pub block: String,
    pub part: usize,
    pub range: Range<usize>,
    pub role: &'a str,
    pub note: bool,
}
#[derive(Default)]
pub(super) struct Log {
    enabled: bool,
    pub qualify_figures: bool,
    bookmark: usize,
    main: Vec<Value>,
    notes: Vec<Value>,
    first: Vec<usize>,
    resources: serde_json::Map<String, Value>,
}
impl Log {
    pub fn new(enabled: bool) -> Self {
        Self { enabled, ..Self::default() }
    }
    pub fn resource(&mut self, doc: &crate::Document, resource: &crate::Resource) -> Result<()> {
        if self.enabled {
            let value = resource.editorial(doc);
            if let Some(item) = self.resources.get(resource.id()) {
                if item == value.as_ref() {
                    return Ok(());
                }

                return Err(Error::Configuration(format!("conflicting Word review resource {}", resource.id())));
            }
            self.resources.insert(resource.id().into(), value.into_owned());
        }
        Ok(())
    }
    pub fn math_hash(&self, xml: &str) -> Result<Option<String>> {
        self.enabled.then(|| super::math::proof(xml)).transpose()
    }
    pub fn chapter(&mut self) {
        self.first.push(self.main.len() + self.notes.len());
    }
    pub fn anchor(&mut self, name: &str, xml: &mut String) -> Result<()> {
        self.bookmark += 1;
        let i = self.bookmark;
        write!(xml, r#"<w:bookmarkStart w:id="{i}" w:name="{}"/><w:bookmarkEnd w:id="{i}"/>"#, Xml(name))?;
        Ok(())
    }
    pub fn wrap(&mut self, xml: &mut String, runs: &str, f: Fragment, origin: Origin<'_>) -> Result<()> {
        let (open, close) = self.delimit(f, origin, None)?;
        xml.push_str(&open);
        xml.push_str(runs);
        xml.push_str(&close);
        Ok(())
    }
    pub fn delimit(&mut self, f: Fragment, origin: Origin<'_>, target: Option<Value>) -> Result<(String, String)> {
        if !self.enabled || f.text.is_empty() {
            return Ok((String::new(), String::new()));
        }
        let id = base36(self.main.len() + self.notes.len());
        self.bookmark += 1;
        let i = self.bookmark;
        let open = format!(r#"<w:bookmarkStart w:id="{i}" w:name="_ptx_{id}"/>"#);
        let close = format!(r#"<w:bookmarkEnd w:id="{i}"/>"#);
        let mut entry = json!({"id":id,"block":origin.block,"part":origin.part});
        entry["target"] = target.unwrap_or_else(|| json!({"kind":"markdown","chapter":origin.chapter}));
        if self.qualify_figures && matches!(origin.role, "caption" | "note") && entry["target"]["kind"] == "resource" {
            entry["figureChapter"] = origin.chapter.into();
        }
        entry["text"] = Value::String(f.text);
        if !f.atoms.is_empty() {
            entry["atoms"] = Value::Array(f.atoms);
        }
        if !f.formats.is_empty() {
            entry["formats"] = Value::Array(f.formats);
        }
        entry["range"] = json!([origin.range.start, origin.range.end]);
        if !origin.role.is_empty() {
            entry["role"] = json!(origin.role);
        }
        entry["m"] = Value::Array(f.runs.into_iter().map(Value::from).collect());
        if origin.note {
            self.notes.push(entry)
        } else {
            self.main.push(entry)
        }
        Ok((open, close))
    }
}

pub(super) struct MapPart {
    pub xml: String,
    pub guid: String,
    pub props: Vec<(&'static str, String)>,
    pub batches: Vec<String>,
}

fn stable(s: &mut String, v: &Value, resource: bool) {
    match v {
        Value::Array(a) => {
            s.push('[');
            for (i, c) in a.iter().enumerate() {
                if i > 0 {
                    s.push(',');
                }
                stable(s, c, resource)
            }
            s.push(']');
        }
        Value::Object(o) => {
            let mut keys =
                o.keys().filter(|k| !resource || !matches!(k.as_str(), "createdAt" | "updatedAt")).collect::<Vec<_>>();
            keys.sort_unstable_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
            s.push('{');
            for (i, k) in keys.into_iter().enumerate() {
                if i > 0 {
                    s.push(',');
                }
                s.push_str(&serde_json::to_string(k).unwrap());
                s.push(':');
                stable(s, &o[k], resource);
            }
            s.push('}');
        }
        Value::Number(n) if n.is_f64() => s.push_str(&n.as_f64().unwrap().to_string()),
        _ => s.push_str(&v.to_string()),
    }
}

impl Writer<'_> {
    pub(super) fn map_part(&mut self, sources: &[&Chapter], job: &Job<'_>) -> Result<Option<MapPart>> {
        if !self.review.enabled {
            return Ok(None);
        }
        let mut log = std::mem::take(&mut self.review);
        let mut chapters = vec![];
        let mut snapshot = vec![];
        let mut batches = vec![];
        let mut batch = String::new();
        let date = &self.meta.modified;
        let mut key = fold(fold(OFFSET, date), "\0");
        let mut all = OFFSET;
        let mut hashes = vec![];
        for (i, c) in sources.iter().enumerate() {
            job.cancel.check()?;
            let id = c.file.as_ref();
            let text = c.source.text();
            let h = hash(&text);
            if self.fixed {
                hashes.push(h.clone());
            } else {
                if i > 0 {
                    all = fold(all, "\u{1}");
                    key = fold(key, "\u{1}");
                }
                all = fold(all, &text);
                if self.options.word.export_id.is_none() {
                    key = fold(fold(fold(key, id), "\0"), &text);
                }
                let item = format!("{}.{}.{}", &hash(id)[..8], &h[..8], base36(log.first[i]));
                if batch.len() + 1 + item.len() > 240 {
                    batches.push(std::mem::take(&mut batch));
                }
                if !batch.is_empty() {
                    batch.push(' ');
                }
                batch.push_str(&item);
            }
            chapters.push(json!({"id":id,"title":c.title.as_ref(),"hash":h}));
            snapshot.push(json!({"id":id,"markdown":text}));
        }
        if !batch.is_empty() {
            batches.push(batch);
        }
        let id = self.options.word.export_id.clone().unwrap_or_else(|| {
            if self.fixed {
                guid(&format!("formatted\0{date}\0{}", hashes.join(","))).trim_matches(['{', '}']).to_ascii_lowercase()
            } else {
                format!("ptx-{key:016x}")
            }
        });
        if id.trim().is_empty() || id.chars().any(|c| c.is_control()) {
            return Err(Error::Configuration("invalid Word export id".into()));
        }
        let variant = if self.fixed { "formatted" } else { "semantic" };
        let engine = format!("postext-word-{variant}/1 config/{CONFIG_VERSION}");
        let design = if self.plain { "plain" } else { "book" };
        let name = if self.fixed {
            "facsimile"
        } else if self.plain {
            "semantic"
        } else {
            "formatted"
        };
        log.main.append(&mut log.notes);
        let mut props = vec![
            ("exportId", id.clone()),
            ("variant", variant.into()),
            ("export", name.into()),
            ("version", engine.clone()),
        ];
        let mut map = json!({"version":1,"exportId":id,"variant":variant,"engine":engine,"createdAt":date});
        if self.fixed {
            map["holders"] = Value::Bool(true);
        } else {
            map["design"] = json!(design);
            let mut config = String::new();
            stable(&mut config, &self.styles.settings, false);
            let mut resources = String::new();
            let value = Value::Object(std::mem::take(&mut log.resources));
            stable(&mut resources, &value, true);
            if let Value::Object(o) = value {
                log.resources = o;
            }
            write!(resources, "\u{1}{}", self.picture_ids.len())?;
            config.push_str("\u{1}null");
            let digest = format!(
                "text={all:016x} resources={} config={} fragments={}",
                hash(&resources),
                hash(&config),
                log.main.len()
            );
            props.extend([("design", design.into()), ("digest", digest), ("chapters", sources.len().to_string())]);
        }
        map["chapters"] = Value::Array(chapters);
        map["fragments"] = Value::Array(log.main);
        map["snapshot"] = Value::Object(Default::default());
        map["snapshot"]["chapters"] = Value::Array(snapshot);
        if !log.resources.is_empty() {
            map["snapshot"]["resources"] = Value::Object(log.resources);
        }
        job.cancel.check()?;
        let data = serde_json::to_vec(&map).map_err(|e| Error::Export(e.to_string()))?;
        drop(map);
        let compressed = postext_compress::deflate_raw(&data, 9);
        job.cancel.check()?;
        drop(data);
        let payload = STANDARD.encode(compressed);
        let xml = format!(
            r#"<postextExportMap xmlns="{NAMESPACE}" v="1" exportId="{}" variant="{variant}" engine="{engine}">{payload}</postextExportMap>"#,
            Xml(&id)
        );
        let guid = guid(&format!("postext-map:{id}"));

        Ok(Some(MapPart { xml, guid, props, batches }))
    }
}
