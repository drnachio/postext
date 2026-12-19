//! Serialize a restricted set of PDF viewer actions. These strings are
//! never evaluated by the exporter. Authored text can only be a literal.
use super::super::file::string;
use super::{Forms, WidgetSet};
use crate::{
    Diagnostic, Result,
    forms::{Argument, Calculation, NumberFormat, Operation},
};
use std::fmt::Write;

fn literal(s: &str) -> String {
    let mut out = String::from("\"");
    for unit in s.encode_utf16() {
        match unit {
            34 | 92 => {
                out.push('\\');
                out.push(unit as u8 as char)
            }
            32..=126 => out.push(unit as u8 as char),
            _ => {
                let _ = write!(out, "\\u{unit:04x}");
            }
        }
    }
    out.push('"');
    out
}
fn action(kind: &str, code: &str) -> String {
    format!(" /{kind} << /Type /Action /S /JavaScript /JS {} >>", string(code))
}
impl Forms {
    fn expression(&self, c: &Calculation) -> String {
        let terms = c
            .arguments()
            .iter()
            .map(|arg| match arg {
                Argument::Number(n) => n.to_string(),
                Argument::Field(field) if self.fields.contains_key(field) => {
                    format!("(AFMakeNumber(this.getField({}).value) || 0)", literal(field))
                }
                Argument::Field(_) => "0".into(),
                Argument::Call(inner) => self.expression(inner),
            })
            .collect::<Vec<_>>();
        match c.operation() {
            Operation::Sum => format!("({})", terms.join(" + ")),
            Operation::Product => format!("({})", terms.join(" * ")),
            Operation::Min => format!("Math.min({})", terms.join(", ")),
            Operation::Max => format!("Math.max({})", terms.join(", ")),
            Operation::Average => format!("(({}) / {})", terms.join(" + "), terms.len()),
        }
    }
    fn calculate(&self, c: &Calculation) -> String {
        if c.arguments().iter().all(|a| matches!(a, Argument::Field(_))) {
            let op = match c.operation() {
                Operation::Sum => "SUM",
                Operation::Product => "PRD",
                Operation::Min => "MIN",
                Operation::Max => "MAX",
                Operation::Average => "AVG",
            };
            let args = c
                .arguments()
                .iter()
                .filter_map(|a| if let Argument::Field(k) = a { Some(literal(k)) } else { None })
                .collect::<Vec<_>>();
            format!("AFSimple_Calculate(\"{op}\", new Array ({}));", args.join(", "))
        } else {
            format!("event.value = Math.round(1e6 * {}) / 1e6;", self.expression(c))
        }
    }
    pub(super) fn actions(&self, set: &WidgetSet, log: &mut Vec<Diagnostic>) -> Result<String> {
        if !self.actions {
            return Ok(String::new());
        }
        let mut code = String::new();
        let style = &self.style;
        let spec = &set.spec;
        if let Some(fmt) = spec.format
            && fmt != NumberFormat::Percent
        {
            let decimals = if fmt == NumberFormat::Integer { 0 } else { 2 };
            let (currency, before) = if fmt == NumberFormat::Currency {
                if style.before {
                    (format!("{} ", style.currency), true)
                } else {
                    (format!(" {}", style.currency), false)
                }
            } else {
                (String::new(), true)
            };
            let args = format!("{decimals}, {}, 0, 0, {}, {before}", style.separator, literal(&currency));
            code += &action("F", &format!("AFNumber_Format({args});"));
            code += &action("K", &format!("AFNumber_Keystroke({args});"))
        }
        if let Some(c) = &spec.calculation {
            for key in c.fields() {
                if let Some(read) = self.fields.get(key) {
                    if read.spec.kind == crate::forms::Kind::Checkbox
                        && read.spec.on.as_deref().is_none_or(|v| v.replace(',', ".").parse::<f64>().is_err())
                    {
                        log.push(Diagnostic::warning(
                            "pdfFieldCheckbox",
                            format!("checkbox {key} has no numeric on state"),
                        ));
                    }
                } else {
                    log.push(Diagnostic::warning(
                        "pdfFieldReference",
                        format!("field {} refers to unknown field {key}", spec.name),
                    ))
                }
            }
            code += &action("C", &self.calculate(c))
        }
        Ok(if code.is_empty() { code } else { format!(" /AA <<{code} >>") })
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn javascript_strings_contain_only_ascii_and_escape_delimiters() {
        assert_eq!(super::literal("€\"\\\n😀"), "\"\\u20ac\\\"\\\\\\u000a\\ud83d\\ude00\"");
    }
}
