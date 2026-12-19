use super::evaluate::Eval;
use super::{Node, Processor, Rich, Value, list, s, scalar};

pub(super) fn year(v: &Value) -> String {
    let y = scalar(&v["date-parts"][0][0]);
    if !y.is_empty() {
        return y;
    }
    let literal = s(&v["literal"]);
    if literal.is_empty() { scalar(v) } else { literal.into() }
}
fn date_part(p: &Processor, kind: &str, form: &str, v: i64) -> String {
    match (kind, form) {
        ("year", "short") => format!("{:02}", v.unsigned_abs() % 100),
        ("year", _) if v < 0 => format!("{} {}", v.unsigned_abs(), p.term("bc", "", false)),
        ("month", "" | "long" | "short") if (1..=12).contains(&v) => {
            p.term(&format!("month-{v:02}"), form, false).into()
        }
        ("month", _) if (13..=16).contains(&v) => p.term(&format!("season-{:02}", v - 12), form, false).into(),
        (_, "numeric-leading-zeros") => format!("{v:02}"),
        ("day", "ordinal") if v > 0 && (!p.option("limit-day-ordinals-to-day-1") || v == 1) => {
            p.ordinal(v as usize, false, "day")
        }
        _ => v.to_string(),
    }
}
impl Eval<'_> {
    pub(super) fn date(&self, n: &Node) -> Rich {
        let var = n.get("variable");
        let value = &self.data[var];
        let parts = list(&value["date-parts"]);
        if parts.is_empty() {
            return Rich::text(year(value));
        }
        let fmt = self.p.date_format(n.get("form")).unwrap_or(n);
        let mut out = Rich::default();
        let mut sep = "–";
        for (i, d) in parts.iter().take(2).enumerate() {
            let mut fields = Vec::new();
            for node in fmt.elements("date-part") {
                let kind = node.get("name");
                let field = match kind {
                    "year" => 0,
                    "month" => 1,
                    "day" => 2,
                    _ => continue,
                };
                if matches!((n.get("date-parts"), field), ("year", 1 | 2) | ("year-month", 2)) {
                    continue;
                }
                let Some(v) = d[field].as_i64().or_else(|| s(&d[field]).parse().ok()) else {
                    continue;
                };
                let selected = n.elements("date-part").find(|x| x.get("name") == kind).unwrap_or(node);
                if let Some(delimiter) = selected.attr("range-delimiter") {
                    sep = delimiter;
                }
                let form = selected.attr("form").unwrap_or_else(|| node.get("form"));
                let mut text = date_part(self.p, kind, form, v);
                if selected.is("strip-periods") {
                    text.retain(|c| c != '.');
                }
                if kind == "year" && var == "issued" && i == 0 && !self.p.style.explicit_year_suffix && !self.sorting {
                    text += self.suffix;
                }
                if !text.is_empty() {
                    fields.push((node, selected, text));
                }
            }
            let mut out_date = Rich::default();
            let count = fields.len();
            for (index, (node, selected, text)) in fields.into_iter().enumerate() {
                let mut val = Rich::text(text);
                val.format(selected);
                let mut left = selected.attr("prefix").unwrap_or_else(|| node.get("prefix"));
                let mut right = selected.attr("suffix").unwrap_or_else(|| node.get("suffix"));
                if index == 0 && fmt.has("form") {
                    left = left.trim_start_matches(|c: char| c.is_whitespace() || "/,.-".contains(c));
                }
                if index + 1 == count
                    && fmt.has("form")
                    && (node.get("name") != "year" || right.chars().all(char::is_whitespace))
                {
                    if right.chars().all(|c| c.is_whitespace() || "/,.-".contains(c)) {
                        right = "";
                    } else {
                        right = right.trim_end();
                    }
                }
                val.wrap(left, right);
                out_date.append(val, fmt.get("delimiter"));
            }
            out.append(out_date, sep);
        }
        out
    }
}

pub(super) fn plural(s: &str) -> bool {
    s.contains([',', '-', '–', '—', '&']) || s.contains(" and ")
}
pub(super) fn page_range(p: &Processor, v: &str) -> String {
    let mode = p.style.root.get("page-range-format");
    let dash = p.term("page-range-delimiter", "", false);
    let mut out = String::new();
    let mut start = 0;
    for (i, c) in v.char_indices() {
        if i < start || !matches!(c, '-' | '–' | '—') {
            continue;
        }
        let first = v[..i].trim_end();
        let left = first;
        let a = &left[left.trim_end_matches(|c: char| c.is_ascii_digit()).len()..];
        let mut tail = v[i + c.len_utf8()..].trim_start();
        let prefix = &tail[..tail.len() - tail.trim_start_matches(|c: char| c.is_ascii_alphabetic()).len()];
        if mode.starts_with("minimal") && !prefix.is_empty() && left[..left.len() - a.len()].ends_with(prefix) {
            tail = &tail[prefix.len()..];
        }
        let b = &tail[..tail.len() - tail.trim_start_matches(|c: char| c.is_ascii_digit()).len()];
        if a.is_empty() || b.is_empty() || first.len() < start {
            continue;
        }
        out += &v[start..first.len()];
        out += if dash.is_empty() { "–" } else { dash };
        let same = a.bytes().zip(b.bytes()).take_while(|(l, r)| l == r).count();
        let keep = match mode {
            "minimal" => 1,
            "minimal-two" => 2,
            "chicago" | "chicago-15" | "chicago-16" if a.len() > 2 && !a.ends_with("00") => {
                if a.as_bytes()[a.len() - 2] == b'0' { 1 } else { 2 }
            }
            _ => b.len(),
        };
        if mode == "expanded" && a.len() > b.len() {
            out += &a[..a.len() - b.len()];
        }
        let cut = if a.len() == b.len() { same.min(b.len().saturating_sub(keep)) } else { 0 };
        out += &b[cut..];
        start = v.len() - tail.len() + b.len();
    }
    out += &v[start..];
    out
}
