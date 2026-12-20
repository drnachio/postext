//! Bookmarks and compressed source maps use chapter-local UTF-16 units.
//! Consecutive source units and generated characters each form a run.
use super::{Error, Result, Writer, Xml};
use crate::{CONFIG_VERSION, Document, runtime::Job};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{fmt::Write, ops::Range};

pub(super) const NAMESPACE: &str = "https://postext.dev/ns/docx-map/1";
// Version 1 uses FNV-1a over UTF-8. Stream across chapters to avoid
// concatenating the book twice to derive the review ID and digest.
const OFFSET: u64 = 0xcbf29ce484222325;
fn fold(h: u64, s: &str) -> u64 {
    s.bytes().fold(h, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}
pub(super) fn hash(s: &str) -> String {
    format!("{:016x}", fold(OFFSET, s))
}
pub(super) fn guid(s: &str) -> String {
    let raw = format!("{}{}", hash(s), hash(&format!("{s}\0guid"))).to_ascii_uppercase();
    format!("{{{}-{}-{}-{}-{}}}", &raw[..8], &raw[8..12], &raw[12..16], &raw[16..20], &raw[20..])
}
fn base36(mut n: usize) -> String {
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
    pub fn format(&mut self, start: usize, flags: &str, href: Option<&str>) {
        if start == self.units || (flags.is_empty() && href.is_none()) {
            return;
        }
        if let Some(last) = self.formats.last_mut()
            && last["end"] == start
            && last["flags"] == flags
            && last["href"].as_str() == href
        {
            last["end"] = json!(self.units);
            return;
        }
        let mut f = json!({"start":start,"end":self.units,"flags":flags});
        if let Some(h) = href {
            f["href"] = json!(h);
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
    bookmark: usize,
    main: Vec<Value>,
    notes: Vec<Value>,
    first: Vec<usize>,
}
impl Log {
    pub fn new(enabled: bool) -> Self {
        Self { enabled, ..Self::default() }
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
        if !self.enabled || f.text.is_empty() {
            xml.push_str(runs);
            return Ok(());
        }
        let id = base36(self.main.len() + self.notes.len());
        self.bookmark += 1;
        let i = self.bookmark;
        write!(xml, r#"<w:bookmarkStart w:id="{i}" w:name="_ptx_{id}"/>{runs}<w:bookmarkEnd w:id="{i}"/>"#)?;
        let mut entry = json!({"id":id,"block":origin.block,"part":origin.part,"target":{"kind":"markdown","chapter":origin.chapter}});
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
        Ok(())
    }
}

pub(super) struct MapPart {
    pub xml: String,
    pub guid: String,
    pub props: Vec<(&'static str, String)>,
    pub batches: Vec<String>,
}

fn stable(s: &mut String, v: &Value) {
    match v {
        Value::Array(a) => {
            s.push('[');
            for (i, c) in a.iter().enumerate() {
                if i > 0 {
                    s.push(',');
                }
                stable(s, c)
            }
            s.push(']');
        }
        Value::Object(o) => {
            let mut keys = o.keys().collect::<Vec<_>>();
            keys.sort_unstable_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
            s.push('{');
            for (i, k) in keys.into_iter().enumerate() {
                if i > 0 {
                    s.push(',');
                }
                s.push_str(&serde_json::to_string(k).unwrap());
                s.push(':');
                stable(s, &o[k]);
            }
            s.push('}');
        }
        Value::Number(n) if n.is_f64() => s.push_str(&n.as_f64().unwrap().to_string()),
        _ => s.push_str(&v.to_string()),
    }
}

impl Writer<'_> {
    pub(super) fn map_part(&mut self, doc: &Document, job: &Job<'_>) -> Result<Option<MapPart>> {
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
        for (i, c) in doc.chapters().enumerate() {
            job.cancel.check()?;
            let id = c.file.as_ref();
            let text = c.source.text();
            if i > 0 {
                all = fold(all, "\u{1}");
                key = fold(key, "\u{1}");
            }
            all = fold(all, &text);
            if self.options.word.export_id.is_none() {
                key = fold(fold(fold(key, id), "\0"), &text);
            }
            let h = hash(&text);
            let item = format!("{}.{}.{}", &hash(id)[..8], &h[..8], base36(log.first[i]));
            if batch.len() + 1 + item.len() > 240 {
                batches.push(std::mem::take(&mut batch));
            }
            if !batch.is_empty() {
                batch.push(' ');
            }
            batch.push_str(&item);
            chapters.push(json!({"id":id,"title":c.title.as_ref(),"hash":h}));
            snapshot.push(json!({"id":id,"markdown":text}));
        }
        if !batch.is_empty() {
            batches.push(batch);
        }
        let id = self.options.word.export_id.clone().unwrap_or_else(|| format!("ptx-{key:016x}"));
        if id.trim().is_empty() || id.chars().any(|c| c.is_control()) {
            return Err(Error::Configuration("invalid Word export id".into()));
        }
        let engine = format!("postext-word-semantic/1 config/{CONFIG_VERSION}");
        let design = if self.plain { "plain" } else { "book" };
        let name = if self.plain { "semantic" } else { "formatted" };
        log.main.append(&mut log.notes);
        let mut config = String::new();
        stable(&mut config, &self.styles.settings);
        config.push_str("\u{1}null");
        let digest = format!(
            "text={all:016x} resources={} config={} fragments={}",
            hash("{}\u{1}0"),
            hash(&config),
            log.main.len()
        );
        let mut map =
            json!({"version":1,"exportId":id,"variant":"semantic","design":design,"engine":engine,"createdAt":date});
        map["chapters"] = Value::Array(chapters);
        map["fragments"] = Value::Array(log.main);
        map["snapshot"] = Value::Object(Default::default());
        map["snapshot"]["chapters"] = Value::Array(snapshot);
        job.cancel.check()?;
        let data = serde_json::to_vec(&map).map_err(|e| Error::Export(e.to_string()))?;
        drop(map);
        let compressed = postext_compress::deflate_raw(&data, 9);
        job.cancel.check()?;
        drop(data);
        let payload = STANDARD.encode(compressed);
        let xml = format!(
            r#"<postextExportMap xmlns="{NAMESPACE}" v="1" exportId="{}" variant="semantic" engine="{engine}">{payload}</postextExportMap>"#,
            Xml(&id)
        );
        let guid = guid(&format!("postext-map:{id}"));
        let props = vec![
            ("exportId", id),
            ("variant", "semantic".into()),
            ("export", name.into()),
            ("version", engine),
            ("design", design.into()),
            ("digest", digest),
            ("chapters", doc.chapter_count().to_string()),
        ];
        Ok(Some(MapPart { xml, guid, props, batches }))
    }
}
