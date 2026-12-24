//! What every Mermaid diagram shares: front matter, directives, comments,
//! accessibility lines, class definitions and the words of labels.
use crate::{
    model::{ClassDefs, Init, SourceStyle},
    pattern::re,
    text::{leading_number, trim},
};
use serde_json::Value;

/// A line of the source, counted from 1, without its comment or indentation.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SourceLine {
    pub line: usize,
    pub text: String,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Prelude {
    pub lines: Vec<SourceLine>,
    pub title: Option<String>,
    pub acc_title: Option<String>,
    pub acc_descr: Option<String>,
    pub init: Option<Init>,
}

/// The `%%{init: …}%%` directive, an object with loose quotes.
fn read_init(body: &str) -> Option<Init> {
    let m = re!(r"^\s*(?:init|initialize)\s*:\s*([\s\S]*)$").find(body)?;
    let json = m.at(1).replace('\'', "\"");
    let json = re!(r"([{,]\s*)([A-Za-z_][\w-]*)\s*:").replace(&json, |m| format!("{}\"{}\":", m.at(1), m.at(2)));
    let json = re!(r",\s*([}\]])").replace(&json, |m| m.at(1).into());
    let value: Value = serde_json::from_str(&json).ok()?;
    if value.is_null() {
        return None;
    }
    let text = |k: String, v: &Value| Some((k, v.as_str()?.to_owned()));
    let variables = match &value["themeVariables"] {
        Value::Object(all) => Some(all.iter().filter_map(|(k, v)| text(k.clone(), v)).collect()),
        Value::Array(all) => Some(all.iter().enumerate().filter_map(|(i, v)| text(i.to_string(), v)).collect()),
        _ => None,
    };
    Some(Init { theme: value["theme"].as_str().map(Into::into), theme_variables: variables })
}

/// Split a source into its lines and take out what is no statement. Blank
/// lines are dropped and each kept line keeps its number.
pub(crate) fn read_prelude(source: &str) -> Prelude {
    let source = source.replace("\r\n", "\n").replace('\r', "\n");
    let raw: Vec<&str> = source.split('\n').collect();
    let mut out = Prelude::default();
    let mut i = raw.iter().position(|l| !trim(l).is_empty()).unwrap_or(raw.len());
    if raw.get(i).is_some_and(|l| trim(l) == "---") {
        let mut j = i + 1;
        while j < raw.len() && trim(raw[j]) != "---" {
            if let Some(m) = re!(r"^\s*title\s*:\s*(.+?)\s*$").find(raw[j]) {
                out.title = Some(unquote(m.at(1)).into());
            }
            if let Some(m) = re!(r#"^\s*theme\s*:\s*['"]?([\w-]+)['"]?\s*$"#).find(raw[j]) {
                out.init.get_or_insert_default().theme = Some(m.at(1).into());
            }
            j += 1;
        }
        if j < raw.len() {
            i = j + 1;
        }
    }
    while i < raw.len() {
        let mut text = raw[i].to_owned();
        while let Some(open) = text.find("%%{") {
            let mut body = text[open + 3..].to_owned();
            let mut close = body.find("}%%");
            let mut j = i;
            while close.is_none() && j + 1 < raw.len() {
                j += 1;
                body.push('\n');
                close = raw[j].find("}%%").map(|at| body.len() + at);
                body.push_str(raw[j]);
            }
            // Without an end the opening line is a comment.
            let Some(close) = close else { break };
            if let Some(v) = read_init(&body[..close]) {
                let init = out.init.get_or_insert_default();
                init.theme = v.theme.or(init.theme.take());
                init.theme_variables = v.theme_variables.or(init.theme_variables.take());
            }
            let after = &body[close + 3..];
            text = if j == i { format!("{}{after}", &text[..open]) } else { after.to_owned() };
            i = j;
        }
        let line = trim(text.split("%%").next().unwrap_or_default());
        i += 1;
        if line.is_empty() {
            continue;
        }
        if let Some(m) = re!(r"^accTitle\s*:\s*(.*)$").find(line) {
            out.acc_title = Some(trim(m.at(1)).into());
        } else if let Some(m) = re!(r"^accDescr\s*:\s*(.*)$").find(line) {
            out.acc_descr = Some(trim(m.at(1)).into());
        } else if let Some(m) = re!(r"^accDescr\s*\{").find(line) {
            let mut parts = Vec::new();
            let mut rest = &line[m.end()..];
            loop {
                if let Some(close) = rest.find('}') {
                    parts.push(trim(&rest[..close]));
                    break;
                }
                parts.push(trim(rest));
                let Some(next) = raw.get(i) else { break };
                rest = next;
                i += 1;
            }
            parts.retain(|p| !p.is_empty());
            out.acc_descr = Some(parts.join(" "));
        } else {
            out.lines.push(SourceLine { line: i, text: line.into() });
        }
    }
    out
}

/// A label without its quotes, its breaks as `\n` and its entities read.
/// Marks for bold and italic are dropped.
pub(crate) fn label_text(raw: &str) -> String {
    let mut s = unquote(raw);
    if s.len() >= 2 && s.starts_with('`') && s.ends_with('`') {
        s = &s[1..s.len() - 1];
    }
    let s = re!(r"<br\s*\/?>", "i").replace(s, |_| "\n".into()).replace("\\n", "\n");
    let s = re!(r"#(\w+);").replace(&s, |m| {
        let known = match m.at(1) {
            "quot" => "\"",
            "amp" => "&",
            "lt" => "<",
            "gt" => ">",
            "nbsp" => "\u{a0}",
            "hash" => "#",
            "semi" => ";",
            "colon" => ":",
            name => {
                let code = name.bytes().all(|b| b.is_ascii_digit()).then(|| name.parse().ok().and_then(char::from_u32));
                return code.flatten().map_or_else(|| m.at(0).into(), String::from);
            }
        };
        known.into()
    });
    let s = re!(r"&(amp|lt|gt|quot|nbsp);").replace(&s, |m| {
        match m.at(1) {
            "amp" => "&",
            "lt" => "<",
            "gt" => ">",
            "quot" => "\"",
            _ => "\u{a0}",
        }
        .into()
    });
    let s = re!(r"\*\*(.+?)\*\*").replace(&s, |m| m.at(1).into());
    let s = re!(r"(^|[^*])\*([^*]+)\*").replace(&s, |m| format!("{}{}", m.at(1), m.at(2)));
    let lines: Vec<&str> = s.split('\n').map(trim).collect();
    trim(&lines.join("\n")).into()
}

pub(crate) fn unquote(s: &str) -> &str {
    let t = trim(s);
    let quoted = |q| t.len() >= 2 && t.starts_with(q) && t.ends_with(q);
    if quoted('"') || quoted('\'') { &t[1..t.len() - 1] } else { t }
}

/// A list of styles as `classDef`, `style` and `linkStyle` write it.
pub(crate) fn read_style_list(list: &str) -> SourceStyle {
    let mut out = SourceStyle::default();
    for part in re!(r"[,;](?![^(]*\))").split(list) {
        let Some(m) = re!(r"^\s*([\w-]+)\s*:\s*(.+?)\s*$").find(part) else { continue };
        let value = || Some(m.at(2).to_owned());
        match m.at(1).to_ascii_lowercase().as_str() {
            "fill" | "background" => out.fill = value(),
            "stroke" => out.stroke = value(),
            "stroke-width" => out.stroke_width = leading_number(m.at(2)).filter(|n| n.is_finite()).or(out.stroke_width),
            "color" => out.color = value(),
            "stroke-dasharray" => out.dash = true,
            "font-weight" => out.font_weight = value(),
            _ => {}
        }
    }
    out
}

/// Lay `over` on `under`, setting by setting.
pub(crate) fn lay_style(under: &mut SourceStyle, over: SourceStyle) {
    let old = std::mem::take(under);
    *under = SourceStyle {
        fill: over.fill.or(old.fill),
        stroke: over.stroke.or(old.stroke),
        stroke_width: over.stroke_width.or(old.stroke_width),
        color: over.color.or(old.color),
        dash: over.dash || old.dash,
        font_weight: over.font_weight.or(old.font_weight),
    };
}

/// Read `classDef a,b fill:…` into `defs`. True when the line was one.
pub(crate) fn read_class_def(text: &str, defs: &mut ClassDefs) -> bool {
    let Some(m) = re!(r"^classDef\s+([\w,-]+)\s+(.+)$").find(text) else { return false };
    let style = read_style_list(m.at(2));
    for name in m.at(1).split(',') {
        lay_style(defs.entry(name.into()).or_default(), style.clone());
    }
    true
}

/// The type that the first line names and the rest of that line.
pub(crate) fn diagram_header(first: &str) -> Option<(String, String)> {
    let m = re!(r"^([A-Za-z][\w-]*)\b\s*(.*)$").find(first)?;
    Some((m.at(1).into(), trim(m.at(2)).into()))
}

/// Split a line at `;` outside quotes and brackets.
pub(crate) fn split_statements(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut quote = None;
    let mut start = 0;
    for (i, c) in text.char_indices() {
        if quote.is_some() {
            if quote == Some(c) {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '`' => quote = Some(c),
            '[' | '(' | '{' => depth += 1,
            ']' | ')' | '}' => depth = depth.saturating_sub(1),
            ';' if depth == 0 => {
                out.push(&text[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(&text[start..]);
    out.into_iter().map(trim).filter(|s| !s.is_empty()).collect()
}

/// A web page, a mail or telephone address, a relative path or a fragment.
/// Never a script.
pub(crate) fn safe_link(url: &str) -> bool {
    let u = trim(url);
    !u.is_empty()
        && re!(r"^(?:https?:|mailto:|tel:|#|\.{0,2}\/|[\w.-]+(?:[/?#]|$))", "i").test(u)
        && !re!(r"^(?:javascript|data|vbscript):", "i").test(u)
}
