//! Resolve style names from the whole book. Running text counts in
//! UTF-16 units. The most frequent setting wins each numeric property,
//! preserving the unrounded value of its first occurrence.
mod format;
use super::{
    defaults,
    markup::{Attr, N, attr, part},
};
use format::hundredths;
pub(super) use format::{Format, Props, Tab, round};
use indexmap::IndexMap;
use std::{
    collections::{HashMap, HashSet},
    fmt::Write,
    hash::Hash,
    sync::Arc,
};

#[derive(Clone, Debug)]
pub(super) struct Style {
    pub id: String,
    pub name: String,
    pub props: Props,
    pub leading: f64,
    pub alignment: &'static str,
    pub format: Format,
}
fn id(kind: &str, name: &str) -> String {
    format!("{kind}Style/{}", name.replace('%', "%25").replace(':', "%3a"))
}

#[derive(Clone, Hash, PartialEq, Eq)]
struct Key {
    family: Arc<str>,
    style: Arc<str>,
    size: i64,
    color: Arc<str>,
    tracking: u64,
    caps: bool,
    position: Option<&'static str>,
    shift: Option<u64>,
    underline: bool,
    strike: bool,
    stroke: Option<(Arc<str>, u64)>,
}
impl Key {
    fn new(p: &Props) -> Self {
        Self {
            family: p.font.clone(),
            style: p.style.clone(),
            size: hundredths(p.size),
            color: p.color.clone(),
            tracking: p.tracking.to_bits(),
            caps: p.caps,
            position: p.position,
            shift: p.shift.map(f64::to_bits),
            underline: p.underline,
            strike: p.strike,
            stroke: p.stroke.as_ref().map(|(c, w)| (c.clone(), w.to_bits())),
        }
    }
}
type Counts<K, V> = IndexMap<K, (V, usize)>;
fn count<K: Eq + Hash, T>(map: &mut Counts<K, T>, key: K, value: impl FnOnce() -> T) {
    map.entry(key).or_insert_with(|| (value(), 0)).1 += 1;
}
fn most<K, T>(map: Counts<K, T>) -> T {
    map.into_values().rev().max_by_key(|(_, n)| *n).expect("at least one observation").0
}

struct Observed {
    props: Props,
    chars: usize,
    geometry: [Counts<i64, f64>; 5],
    alignment: Counts<&'static str, &'static str>,
    tabs: Counts<String, Vec<Tab>>,
}
impl Observed {
    fn record(&mut self, format: &Format, leading: f64, alignment: &'static str, chars: usize) {
        self.chars += chars;
        for (map, v) in self.geometry.iter_mut().zip(format.values().into_iter().chain([leading])) {
            count(map, hundredths(v), || v)
        }
        count(&mut self.alignment, alignment, || alignment);
        let mut key = String::new();
        for t in &format.tabs {
            write!(key, "{}:{}:{:?}:{:?},", hundredths(t.position), t.alignment, t.character, t.leader)
                .expect("String writer")
        }
        count(&mut self.tabs, key, || format.tabs.clone());
    }
    fn settle(self, name: String) -> Style {
        let [left, first, right, after, leading] = self.geometry.map(most);
        Style {
            id: id("Paragraph", &name),
            name,
            props: self.props,
            leading,
            alignment: most(self.alignment),
            format: Format { left, first, right, after, tabs: most(self.tabs) },
        }
    }
}
fn unique(taken: &mut HashSet<String>, preferred: String) -> String {
    let mut name = preferred.clone();
    let mut n = 2;
    while !taken.insert(name.to_lowercase()) {
        name = format!("{preferred} {n}");
        n += 1;
    }
    name
}
#[derive(Default)]
pub(super) struct Styles {
    survey: IndexMap<String, IndexMap<Key, Observed>>,
    resolved: HashMap<String, HashMap<Key, Arc<Style>>>,
    paragraphs: IndexMap<String, Arc<Style>>,
    characters: IndexMap<String, (String, Props)>,
    boxes: IndexMap<String, String>,
    pub ready: bool,
}
impl Styles {
    /// InDesign writes all four insets on the style even when its IDML
    /// writer reduces the same settings on an anchored frame to one value.
    pub fn box_style(&mut self, preference: &str) -> &str {
        let next = self.boxes.len() + 1;
        if !self.boxes.contains_key(preference) {
            self.boxes.insert(preference.to_owned(), format!("Box insets {next}"));
        }
        &self.boxes[preference]
    }

    pub fn settle(&mut self) {
        let mut taken = HashSet::new();
        for name in self.survey.keys() {
            unique(&mut taken, name.clone());
        }
        for (name, looks) in self.survey.drain(..) {
            let mut list = looks.into_iter().collect::<Vec<_>>();
            list.sort_by_key(|(_, t)| std::cmp::Reverse(t.chars));
            let mut faces = HashMap::new();
            for (_, t) in &list {
                *faces.entry(t.props.face()).or_insert(0usize) += 1;
            }
            let mut resolved = HashMap::new();
            for (i, (key, t)) in list.into_iter().enumerate() {
                let style_name = if i == 0 {
                    name.clone()
                } else {
                    let mut face = t.props.face();
                    if faces[&face] > 1 {
                        face.push(' ');
                        face.push_str(t.props.color.strip_prefix("Color/").unwrap_or(&t.props.color));
                    }
                    unique(&mut taken, format!("{name} · {face}"))
                };
                resolved.insert(key, Arc::new(t.settle(style_name)));
            }
            self.resolved.insert(name, resolved);
        }
        self.ready = true;
    }
    pub fn paragraph(
        &mut self,
        name: &str,
        props: &Props,
        leading: f64,
        alignment: &'static str,
        format: &Format,
        chars: usize,
    ) -> Option<Arc<Style>> {
        let key = Key::new(props);
        if !self.ready {
            let t = self.survey.entry(name.into()).or_default().entry(key).or_insert_with(|| Observed {
                props: props.clone(),
                chars: 0,
                geometry: Default::default(),
                alignment: Default::default(),
                tabs: Default::default(),
            });
            t.record(format, leading, alignment, chars);
            return None;
        }
        let def = self.resolved.get(name).and_then(|looks| looks.get(&key)).cloned().unwrap_or_else(|| {
            let mut own = name.to_owned();
            let mut n = 2;
            while self.paragraphs.contains_key(&own) {
                own = format!("{name} · {}", props.face());
                if n > 2 {
                    write!(own, " {n}").expect("String writer")
                }
                n += 1;
            }
            let def = Arc::new(Style {
                id: id("Paragraph", &own),
                name: own,
                props: props.clone(),
                leading,
                alignment,
                format: format.clone(),
            });
            self.resolved.entry(name.to_owned()).or_default().insert(key, def.clone());
            def
        });
        if !self.paragraphs.contains_key(&def.name) {
            self.paragraphs.insert(def.name.clone(), def.clone());
        }
        Some(def)
    }
    pub fn character(&mut self, name: &str, p: &Props, base: &Props) -> (&str, Props) {
        let (id, style) = self.characters.entry(name.into()).or_insert_with(|| {
            (
                id("Character", name),
                Props {
                    font: p.font.clone(),
                    style: p.style.clone(),
                    size: p.size,
                    color: p.color.clone(),
                    tracking: p.tracking,
                    caps: p.caps,
                    overprint: p.overprint,
                    ..Default::default()
                },
            )
        });
        (
            id,
            Props {
                font: style.font.clone(),
                style: style.style.clone(),
                size: style.size,
                color: style.color.clone(),
                tracking: style.tracking,
                caps: base.caps || style.caps,
                overprint: base.overprint || style.overprint,
                ..base.clone()
            },
        )
    }
    pub fn xml(&self, keep: bool) -> String {
        let mut out = part("Styles");
        out.push_str(defaults::CHARACTER_STYLES);
        for (name, (id, p)) in &self.characters {
            write!(out, r#"<CharacterStyle Self="{}" Name="{}" Imported="false""#, Attr(id), Attr(name))
                .expect("String writer");
            p.attrs(&mut out, None);
            write!(out,r#"><Properties><BasedOn type="string">$ID/[No character style]</BasedOn><AppliedFont type="string">{}</AppliedFont></Properties></CharacterStyle>"#,Attr(&p.font)).expect("String writer");
        }
        out.push_str(defaults::PARAGRAPH_STYLES);
        for s in self.paragraphs.values() {
            write!(
                out,
                r#"<ParagraphStyle Self="{}" Name="{}" Imported="false" NextStyle="{}" Hyphenation="false""#,
                Attr(&s.id),
                Attr(&s.name),
                Attr(&s.id)
            )
            .expect("String writer");
            if keep {
                out.push_str(defaults::KEPT_LINES)
            }
            s.props.attrs(&mut out, None);
            attr(&mut out, "Justification", s.alignment);
            s.format.attrs(&mut out, None);
            write!(out,r#"><Properties><BasedOn type="object">ParagraphStyle/$ID/NormalParagraphStyle</BasedOn><AppliedFont type="string">{}</AppliedFont><Leading type="unit">{}</Leading>"#,Attr(&s.props.font),N(s.leading)).expect("String writer");
            if !s.format.tabs.is_empty() {
                out.push_str(&s.format.tabs())
            }
            out.push_str("</Properties></ParagraphStyle>");
        }
        out.push_str(defaults::OBJECT_STYLES);
        for (preference, name) in &self.boxes {
            write!(out, r#"<ObjectStyle Self="ObjectStyle/{name}" Name="{name}" EnableTextFrameGeneralOptions="true" EnableTextFrameBaselineOptions="true"><Properties><BasedOn type="string">$ID/[None]</BasedOn></Properties>{preference}</ObjectStyle>"#).expect("String writer");
        }
        out.push_str(defaults::END_STYLES);
        out
    }
}
