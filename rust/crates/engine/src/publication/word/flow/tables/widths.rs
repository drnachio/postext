//! Word reflows cells when opened. Allocate space for the longest
//! unbreakable word, then distribute the rest in the requested proportions.
use super::{Style, Value};

fn longest(input: &str, em: f64) -> f64 {
    let (mut width, mut longest) = (0f64, 0f64);
    let mut code = false;
    let mut rest = input;
    while let Some(c) = rest.chars().next() {
        rest = &rest[c.len_utf8()..];
        if c == '$'
            && let Some((_, end)) = rest.split_once('$')
        {
            width += 4. * em;
            rest = end;
            continue;
        }
        if c == ':' && rest.as_bytes().first().is_some_and(u8::is_ascii_alphabetic) {
            let t = rest.trim_start_matches(|c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'));
            if let Some((label, end)) = t.strip_prefix('[').and_then(|s| s.split_once(']')) {
                for ch in label.chars() {
                    if ch.is_whitespace() {
                        longest = longest.max(width);
                        width = 0.;
                    } else if !matches!(ch, '*' | '_' | '~' | '^' | '`' | '\\') {
                        width += em;
                    }
                }
                rest = end.strip_prefix('{').and_then(|s| s.split_once('}')).map_or(end, |(_, end)| end);
                continue;
            }
        }
        if c.is_whitespace() || c == '`' {
            longest = longest.max(width);
            width = 0.;
            if c == '`' {
                code = !code;
            }
        } else if !matches!(c, '*' | '_' | '~' | '^' | '\\') {
            width += if code { em.max(0.62) } else { em };
        }
    }
    longest.max(width) * 1.12
}

pub(super) fn fractions(
    model: &Value,
    rows: &[Value],
    cols: usize,
    headers: usize,
    total: f64,
    style: &Style,
) -> Vec<f64> {
    let mut weights = vec![1.; cols];
    if let Some(ws) = model["columnWidths"].as_array()
        && ws.len() == cols
        && ws.iter().all(|w| w.as_f64().is_some_and(|n| n > 0. && n.is_finite()))
    {
        let largest = ws.iter().filter_map(Value::as_f64).fold(0., f64::max);
        for (weight, w) in weights.iter_mut().zip(ws) {
            *weight = w.as_f64().unwrap() / largest;
        }
    }
    let mut minimum = vec![0f64; cols];
    for (r, row) in rows.iter().enumerate() {
        for (m, cell) in minimum.iter_mut().zip(row.as_array().into_iter().flatten()) {
            if !cell["hiddenBy"].is_null() || cell["colSpan"].as_u64().unwrap_or(1) > 1 {
                continue;
            }
            let text = cell["content"].as_str().unwrap_or("");
            let header = cell["isHeader"].as_bool().unwrap_or(r < headers);
            let em = if header && !style.plain && style.spec["headerTextTransform"] == "uppercase" {
                0.75
            } else if header && (style.plain || style.spec["headerBold"] == true) || text.contains("**") {
                0.66
            } else {
                0.6
            };
            *m = m.max(longest(text, em) * style.px[header as usize] + 2. * style.padding);
        }
    }
    let sum = minimum.iter().sum::<f64>();
    if sum >= total {
        return minimum.into_iter().map(|m| m / sum).collect();
    }
    let mut fixed = vec![false; cols];
    let mut widths = vec![0.; cols];
    let mut room = total;
    loop {
        let free = weights.iter().enumerate().filter(|(i, _)| !fixed[*i]).map(|(_, x)| x).sum::<f64>();
        if free == 0. {
            break;
        }
        let mut done = true;
        let space = room;
        for i in 0..cols {
            if fixed[i] {
                continue;
            }
            widths[i] = space * weights[i] / free;
            if widths[i] < minimum[i] - 0.01 {
                done = false;
                fixed[i] = true;
                widths[i] = minimum[i];
                room -= minimum[i];
            }
        }
        if done {
            break;
        }
    }
    let sum = widths.iter().sum::<f64>();
    widths.into_iter().map(|w| w / sum).collect()
}
