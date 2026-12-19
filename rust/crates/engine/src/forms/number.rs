use serde_json::Value;

/// Display convention for a number in a form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumberFormat {
    /// Show a currency symbol and two decimal places.
    Currency,
    /// Show two decimal places.
    Decimal,
    /// Round to an integer.
    Integer,
    /// The viewer interprets percentages. Preserve the authored text.
    Percent,
}
impl NumberFormat {
    /// Read a format name.
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "currency" => Self::Currency,
            "decimal" => Self::Decimal,
            "integer" => Self::Integer,
            "percent" => Self::Percent,
            _ => return None,
        })
    }
    /// Document format name.
    pub fn name(self) -> &'static str {
        match self {
            Self::Currency => "currency",
            Self::Decimal => "decimal",
            Self::Integer => "integer",
            Self::Percent => "percent",
        }
    }
}
/// Resolved field-number settings. Independent of system locale.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NumberStyle {
    /// Currency label.
    pub currency: String,
    /// Place the symbol before the amount.
    pub before: bool,
    /// 0 comma group, 1 no group, 2 point group, 3 no group with comma decimal.
    pub separator: u8,
}
impl NumberStyle {
    /// Read the forms object from the configuration, with a language fallback.
    pub fn resolve(options: &Value, language: &str) -> Self {
        let language = language.split(|c: char| !c.is_ascii_alphabetic()).next().unwrap_or("").to_ascii_lowercase();
        let comma = matches!(
            language.as_str(),
            "de" | "fr"
                | "es"
                | "it"
                | "pt"
                | "nl"
                | "da"
                | "sv"
                | "nb"
                | "nn"
                | "fi"
                | "pl"
                | "cs"
                | "sk"
                | "hu"
                | "ro"
                | "ru"
                | "uk"
                | "tr"
                | "el"
                | "hr"
                | "sl"
                | "bg"
                | "lt"
                | "lv"
                | "et"
                | "ca"
        );
        Self {
            currency: options["currency"].as_str().unwrap_or("€").into(),
            before: options["currencyBefore"].as_bool().unwrap_or(true),
            separator: options["separatorStyle"].as_u64().map(|n| n.min(4) as u8).unwrap_or(if comma { 2 } else { 0 }),
        }
    }
    /// Interpret either decimal convention. A final separator with one
    /// or two digits after it marks the fraction. Reject non-numbers.
    pub fn format(&self, raw: &str, format: NumberFormat) -> Option<String> {
        if format == NumberFormat::Percent {
            return None;
        }
        let raw = raw.trim();
        let sign = raw.starts_with('-');
        let mut digits = String::with_capacity(raw.len());
        let mut split = None;
        for c in raw.strip_prefix('-').unwrap_or(raw).chars() {
            match c {
                '0'..='9' => digits.push(c),
                '.' | ',' => split = Some(digits.len()),
                _ if c.is_whitespace() || c == '\u{feff}' => (),
                _ => return None,
            }
        }
        if digits.is_empty() {
            return None;
        }
        if let Some(at) = split.filter(|&s| (1..=2).contains(&(digits.len() - s))) {
            digits.insert(at, '.')
        }
        let n = digits.parse::<f64>().ok()?;
        if !n.is_finite() {
            return None;
        }
        let n = if format == NumberFormat::Integer { n.round() } else { n };
        let fixed = if format == NumberFormat::Integer { format!("{n:.0}") } else { format!("{n:.2}") };
        let (whole, frac) = fixed.split_once('.').unwrap_or((&fixed, ""));
        let mut s = String::with_capacity(fixed.len() + 6);
        if sign && n > 0. {
            s.push('-')
        }
        if format == NumberFormat::Currency && self.before {
            s.push_str(&self.currency);
            s.push(' ')
        }
        for (i, c) in whole.bytes().enumerate() {
            if i > 0 && (whole.len() - i).is_multiple_of(3) && matches!(self.separator, 0 | 2) {
                s.push(if self.separator == 0 { ',' } else { '.' })
            }
            s.push(c as char)
        }
        if !frac.is_empty() {
            s.push(if self.separator < 2 { '.' } else { ',' });
            s.push_str(frac)
        }
        if format == NumberFormat::Currency && !self.before {
            s.push(' ');
            s.push_str(&self.currency)
        }
        Some(s)
    }
}
