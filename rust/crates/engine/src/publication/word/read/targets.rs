//! Resolve named styles and their inherited roles at the Word boundary.
use super::{Flags, Index, Item, Paragraph, Value, WordDocument};
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Role {
    Body,
    Drop,
    Markup,
    Chapter,
    Heading(u8, String),
    Quote,
    Caption,
    Callout(String, bool),
    Paragraphs(String),
    Verse(String),
}
pub(super) fn clean(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").replace('"', "”").replace(['{', '}'], "")
}
fn key(s: &str) -> String {
    s.trim().to_lowercase()
}
fn heading(n: u64) -> u8 {
    n.clamp(1, 6) as u8
}
fn named(v: &Value, k: &str) -> String {
    clean(v[k].as_str().unwrap_or_default())
}
fn paragraph(v: &Value) -> Role {
    match v["kind"].as_str() {
        Some("drop") => Role::Drop,
        Some("chapter") => Role::Chapter,
        Some("markup") => Role::Markup,
        Some("heading") => Role::Heading(heading(v["level"].as_u64().unwrap_or(1)), named(v, "style")),
        Some("quote") => Role::Quote,
        Some("caption") => Role::Caption,
        Some("callout" | "calloutTitle") => Role::Callout(named(v, "type"), v["kind"] == "calloutTitle"),
        Some("paragraphs") => Role::Paragraphs(named(v, "style")),
        Some("verse") => Role::Verse(named(v, "style")),
        _ => Role::Body,
    }
}
fn builtin(s: &str, first: bool) -> Option<Role> {
    let s = key(s);
    let stem = s.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end();
    let number = s[stem.len()..].trim().parse::<u8>().ok();
    Some(match s.as_str() {
        "postext markup" if first => Role::Markup,
        "postext chapter" if first => Role::Chapter,
        "title" if first => Role::Heading(1, String::new()),
        "quote" | "intense quote" | "block text" => Role::Quote,
        "caption" => Role::Caption,
        "toc heading" | "index heading" | "header" | "footer" | "table of figures" => Role::Drop,
        _ if matches!(stem, "toc" | "index") && number.is_some() => Role::Drop,
        _ if first
            && matches!(
                stem,
                "verse"
                    | "verses"
                    | "poem"
                    | "poetry"
                    | "poesía"
                    | "poesia"
                    | "poema"
                    | "poemes"
                    | "poemas"
                    | "verso"
                    | "versos"
                    | "vers"
                    | "诗"
                    | "詩"
                    | "诗歌"
                    | "詩歌"
                    | "韻文"
                    | "شعر"
                    | "قصيدة"
            ) =>
        {
            Role::Verse(String::new())
        }
        _ if matches!(
            stem,
            "heading" | "título" | "titulo" | "titre" | "überschrift" | "titolo" | "títol" | "标题" | "見出し"
        ) =>
        {
            Role::Heading(number.filter(|v| (1..=6).contains(v))?, String::new())
        }
        _ => return None,
    })
}

fn named_styles(config: &Value, field: &str, fallback: &str) -> Index<String> {
    let mut found = Index::new();
    if let Some(styles) = config[field].as_array() {
        for item in styles {
            let Some(id) = item["id"].as_str().filter(|s| !s.trim().is_empty()) else {
                continue;
            };
            for label in [Some(id), item["name"].as_str()].into_iter().flatten() {
                let k = slug(label);
                if !k.is_empty() {
                    found.entry(k).or_insert_with(|| clean(id));
                }
            }
        }
    } else if !fallback.is_empty() {
        found.insert(fallback.into(), fallback.into());
    }
    found
}
fn slug(name: &str) -> String {
    crate::Chapter::slug(name).replace('-', "")
}
fn unprefix<'a>(s: &'a str, keys: &[&str]) -> &'a str {
    if let Some((head, tail)) = s.split_once([':', '：', '·'])
        && keys.contains(&head.trim())
    {
        return tail.trim();
    }
    s
}
pub(super) struct Targets<'a> {
    pub doc: &'a WordDocument,
    paragraphs: Index<&'a Value>,
    characters: Index<&'a Value>,
    para: Index<String>,
    headings: Index<String>,
    boxes: Index<String>,
    chips: Index<String>,
    spans: Index<String>,
    pub config: &'a Value,
    pub options: &'a Value,
    pub tidy: bool,
}
fn entries(v: &Value) -> Index<&Value> {
    v.as_object().into_iter().flatten().map(|(name, v)| (key(name), v)).collect()
}
impl<'a> Targets<'a> {
    pub fn new(doc: &'a WordDocument, t: &'a Value, config: &'a Value) -> Self {
        Self {
            doc,
            config,
            para: named_styles(config, "paragraphStyles", ""),
            headings: named_styles(config, "headingStyles", ""),
            boxes: named_styles(config, "calloutStyles", "note"),
            chips: named_styles(config, "chipStyles", "chip"),
            spans: named_styles(config, "characterStyles", ""),
            paragraphs: entries(&t["paragraphs"]),
            characters: entries(&t["characters"]),
            options: &t["options"],
            tidy: doc.template.is_none(),
        }
    }
    pub fn role(&self, p: &Paragraph) -> Role {
        self.style_role(&p.style)
    }
    pub fn style_role(&self, style_id: &str) -> Role {
        let mut chain = self.doc.chain(style_id).peekable();
        let name = chain.peek().map_or(style_id, |s| &s.name);
        if let Some(v) = self.paragraphs.get(&key(name)) {
            return paragraph(v);
        }
        let label = key(name);
        let role = builtin(&label, true);
        if matches!(role, Some(Role::Markup | Role::Chapter)) {
            return role.unwrap_or(Role::Body);
        }
        if !label.is_empty() {
            let callout =
                unprefix(&label, &["callout", "recuadro", "encadré", "destacado", "caixa", "框注", "囲み", "مربع"]);
            if callout != label {
                let (name, title) = callout
                    .rsplit_once([':', '：', '·'])
                    .filter(|(_, end)| matches!(end.trim(), "title" | "título" | "títol" | "标题" | "見出し" | "عنوان"))
                    .map_or((callout, false), |(s, _)| (s, true));
                if let Some(id) = self.boxes.get(&slug(name)) {
                    return Role::Callout(id.clone(), title);
                }
            }
            let k = slug(name);
            if matches!(role, Some(Role::Verse(_))) {
                return Role::Verse(self.para.get(&k).cloned().unwrap_or_default());
            }
            if let Some(id) = self.para.get(&k) {
                return Role::Paragraphs(id.clone());
            }
            if let Some(id) = self.boxes.get(&k) {
                return Role::Callout(id.clone(), false);
            }
            if let Some(id) = self.headings.get(&k) {
                let level = self
                    .doc
                    .chain(style_id)
                    .find_map(|s| match builtin(&s.name, true) {
                        Some(Role::Heading(l, _)) => Some(l),
                        _ => None,
                    })
                    .or_else(|| self.doc.chain(style_id).find_map(|s| s.outline))
                    .unwrap_or(1);
                return Role::Heading(level, id.clone());
            }
        }
        if let Some(role) = role {
            return role;
        }
        let mut outline = None;
        for (i, s) in chain.enumerate() {
            if i != 0
                && let Some(role) = builtin(&s.name, false)
            {
                return role;
            }
            outline = outline.or(s.outline);
        }
        outline.map_or(Role::Body, |l| Role::Heading(l, String::new()))
    }
    pub fn manual(&self, p: &Paragraph, text: &str) -> Option<Role> {
        let level = self.options["manualHeadings"].as_u64().filter(|v| (1..=6).contains(v))?;
        if p.list.is_some()
            || text.is_empty()
            || text.encode_utf16().count() > 120
            || text.ends_with(['.', ':', ';', ','])
        {
            return None;
        }
        for r in &p.items {
            if let Item::Text(s, f) = r
                && !s.trim().is_empty()
                && !f.bold
                && !self.flags(f, true).is_some_and(|(t, _)| t.bold)
            {
                return None;
            }
        }
        Some(Role::Heading(level as u8, String::new()))
    }
    pub fn flags(&self, f: &Flags, heading: bool) -> Option<(Flags, bool)> {
        let mut out = Flags::default();
        if self.options["directFormatting"] != "ignore" {
            out.bold = f.bold;
            out.italic = f.italic;
            out.small_caps = f.small_caps;
            out.script.clone_from(&f.script);
        }
        if !heading {
            out.href.clone_from(&f.href);
        }
        if f.style.is_empty() {
            return Some((out, false));
        }
        let mut chain = self.doc.chain(&f.style).peekable();
        let name = key(chain.peek().map_or(&f.style, |s| &s.name));
        let target = self.characters.get(&name);
        let mut raw = false;
        if target.is_none() && name != "postext markup inline" {
            let chip = unprefix(&name, &["chip", "etiqueta", "标签", "チップ", "شارة"]);
            let span = unprefix(
                &name,
                &[
                    "postext style",
                    "character style",
                    "estilo de carácter",
                    "estilo de caracter",
                    "estil de caràcter",
                    "字符样式",
                    "文字スタイル",
                    "نمط الأحرف",
                    "نمط الحروف",
                    "estilo de caractere",
                    "style de caractère",
                    "zeichenformat",
                    "zeichenstil",
                    "stile carattere",
                    "stile di carattere",
                    "стиль символов",
                    "стиль знака",
                    "стиль знаков",
                    "στυλ χαρακτήρα",
                ],
            );
            if !heading && let Some(id) = self.chips.get(&slug(chip)) {
                out.style = format!("chip:{id}");
                return Some((out, false));
            }
            if let Some(id) = self.spans.get(&slug(span)) {
                out.style = format!("span:{id}");
                return Some((out, false));
            }
        }
        match target.and_then(|v| v["kind"].as_str()).unwrap_or(name.as_str()) {
            "drop" => return None,
            "markup" | "postext markup inline" => {
                raw = true;
                out.script.clear();
            }
            "bold" | "strong" | "intense emphasis" | "book title" => out.bold = true,
            "italic" | "emphasis" | "subtle emphasis" => out.italic = true,
            "boldItalic" => {
                out.bold = true;
                out.italic = true;
            }
            "smallCaps" => out.small_caps = true,
            "sup" | "sub" => out.script = target.map_or(name, |v| named(v, "kind")),
            k @ ("chip" | "charStyle") if (k != "chip" || !heading) && target.is_some() => {
                let style = named(target?, "style");
                out.style = format!("{}:{style}", if k == "chip" { "chip" } else { "span" });
            }
            _ if target.is_some()
                || [
                    "hyperlink",
                    "footnote reference",
                    "endnote reference",
                    "page number",
                    "line number",
                    "annotation reference",
                    "placeholder text",
                ]
                .iter()
                .any(|k| name.contains(k)) => {}
            _ => {
                let mut off = 0;
                for s in chain {
                    let g = &s.flags;
                    if g.bold && off & 1 == 0 {
                        out.bold = true;
                    }
                    if g.italic && off & 2 == 0 {
                        out.italic = true;
                    }
                    if g.small_caps && off & 4 == 0 {
                        out.small_caps = true;
                    }
                    if out.script.is_empty() {
                        out.script.clone_from(&g.script);
                    }
                    off |= g.off;
                }
            }
        }
        out.bold &= f.off & 1 == 0;
        out.italic &= f.off & 2 == 0;
        out.small_caps &= f.off & 4 == 0;
        Some((out, raw))
    }
}
