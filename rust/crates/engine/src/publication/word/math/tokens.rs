//! Map presentation tokens to Word's mathematical alphabets and spacing.
use super::{Node, Result, Writer, Xml};
use std::fmt::Write;

/// Width in ems. Physical lengths are at a text size of ten points.
fn width(s: &str) -> f64 {
    let named = ["veryverythin", "verythin", "thin", "medium", "thick", "verythick", "veryverythick"];
    if let Some(i) = s.strip_suffix("mathspace").and_then(|s| named.iter().position(|n| *n == s)) {
        return (i + 1) as f64 / 18.;
    }
    let s = s.trim();
    let digits = s.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    let Ok(n) = digits.trim_end().parse::<f64>() else { return 0. };
    let inch = 72.27;
    n * match &s[digits.len()..] {
        "" | "em" => 1.,
        "ex" => 0.43,
        "pt" => 0.1,
        "px" => 1. / 16.,
        "mu" => 1. / 18.,
        "cm" => inch / 25.4,
        "mm" => inch / 254.,
        "in" => inch / 10.,
        "pc" => 1.2,
        "bp" => inch / 720.,
        _ => 0.,
    }
}
fn space(s: &str) -> &'static str {
    let n = width(s);
    if n <= 0.05 {
        return "";
    }
    for (width, chars) in [
        (2., "\u{2003}\u{2003}"),
        (1., "\u{2003}"),
        (0.5, "\u{2002}"),
        (0.278, "\u{2004}"),
        (0.222, "\u{205f}"),
        (0.167, "\u{2009}"),
    ] {
        if n >= width - 0.01 {
            return chars;
        }
    }
    "\u{200a}"
}

// Word assumes italic for a single identifier and upright for numbers.
fn style(n: &Node, text: &str) -> (&'static str, &'static str) {
    match n.attribute("mathvariant").unwrap_or("") {
        "normal" | "-tex-oldstyle" => ("", "p"),
        "bold" => ("", "b"),
        "italic" if n.name() != "mi" || text.chars().count() != 1 => ("", "i"),
        "italic" => ("", ""),
        "bold-italic" => ("", "bi"),
        "double-struck" => ("double-struck", "p"),
        "script" | "-tex-calligraphic" => ("script", "p"),
        "bold-script" | "-tex-bold-calligraphic" => ("script", "b"),
        "fraktur" => ("fraktur", "p"),
        "bold-fraktur" => ("fraktur", "b"),
        "sans-serif" => ("sans-serif", "p"),
        "bold-sans-serif" => ("sans-serif", "b"),
        "sans-serif-italic" => ("sans-serif", "i"),
        "sans-serif-bold-italic" => ("sans-serif", "bi"),
        "monospace" => ("monospace", "p"),
        _ if n.name() == "mi" && text.chars().count() > 1
            || n.name() == "mo" && text.len() > 1 && text.bytes().all(|c| c.is_ascii_alphabetic()) =>
        {
            ("", "p")
        }
        _ => ("", ""),
    }
}

impl Writer {
    pub(super) fn token(&mut self, node: &Node) -> Result<()> {
        if node.name() == "mspace" {
            return self.run(space(node.attribute("width").unwrap_or("")), None);
        }
        let text = node.text();
        let hidden = |c: char| matches!(c, '\u{2061}'..='\u{2064}');
        if text.contains(hidden) { self.run(&text.replace(hidden, ""), Some(node)) } else { self.run(text, Some(node)) }
    }

    pub(super) fn run(&mut self, text: &str, node: Option<&Node>) -> Result<()> {
        if text.is_empty() {
            return Ok(());
        }
        self.out.push_str("<m:r>");
        if let Some(n) = node {
            if matches!(n.name(), "mtext" | "ms") {
                self.out.push_str("<m:rPr><m:nor/></m:rPr>");
            } else {
                let (script, variant) = style(n, text);
                if !variant.is_empty() {
                    self.out.push_str("<m:rPr>");
                    if !script.is_empty() {
                        self.value("scr", script)?;
                    }
                    self.value("sty", variant)?;
                    self.out.push_str("</m:rPr>");
                }
            }
        }
        self.format_budget = self
            .format_budget
            .checked_sub(self.properties.len())
            .ok_or(crate::Error::Limit("Office Math run properties"))?;
        write!(self.out, r#"{}<m:t xml:space="preserve">{}</m:t></m:r>"#, self.properties, Xml(text))?;
        Ok(())
    }
}
