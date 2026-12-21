//! Stops keep em lengths until the paragraph receives its final face size.
use super::length_px;
use crate::markup::Attributes;
use serde_json::Value;
use std::sync::Arc;

/// Which point of the field following a tab meets the stop.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TabAlign {
    /// Leading edge in logical order.
    #[default]
    Start,
    /// Trailing edge.
    End,
    /// Half the measured field advance.
    Center,
    /// The first decimal separator, or the end of an integer.
    Decimal,
}

impl TabAlign {
    fn parse(s: Option<&str>) -> Self {
        match s {
            Some("end") => Self::End,
            Some("center") => Self::Center,
            Some("decimal") => Self::Decimal,
            _ => Self::Start,
        }
    }

    /// Name used by the document format.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::End => "end",
            Self::Center => "center",
            Self::Decimal => "decimal",
        }
    }
}

/// A distance for an aligned field, resolved against its final font size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TabLength {
    /// A physical length converted at the document's resolution.
    Pixels(f64),
    /// A fraction or multiple of the current font size.
    Em(f64),
}

impl TabLength {
    /// Distance in the paragraph's coordinate space.
    pub fn pixels(self, em: f64) -> f64 {
        match self {
            Self::Pixels(v) => v,
            Self::Em(v) => v * em,
        }
    }

    fn from_parts(n: f64, unit: &str, dpi: f64) -> Option<Self> {
        let v = length_px(n, unit, dpi, 1.).ok()?.max(0.);
        Some(if matches!(unit, "em" | "rem") { Self::Em(v) } else { Self::Pixels(v) })
    }

    fn parse(text: &str, dpi: f64) -> Option<Self> {
        let s = text.trim().to_ascii_lowercase();
        let k = s.find(|c: char| !c.is_ascii_digit() && !matches!(c, '.' | '-')).unwrap_or(s.len());
        let unit = s[k..].trim();
        Self::from_parts(s[..k].parse().ok()?, if unit.is_empty() { "pt" } else { unit }, dpi)
    }

    fn read(value: &Value, dpi: f64) -> Option<Self> {
        if let Some(s) = value.as_str() {
            return Self::parse(s, dpi);
        }
        Self::from_parts(value.get("value")?.as_f64()?, value.get("unit")?.as_str()?, dpi)
    }
}

/// Requested distance from the logical start of a paragraph's measure.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TabPosition {
    /// A physical or font-relative length.
    Length(TabLength),
    /// A percentage, with 100 representing the full measure.
    Percent(f64),
    /// The available end of the current line.
    End,
}

impl TabPosition {
    fn parse(s: &str, dpi: f64) -> Option<Self> {
        let s = s.trim();
        if s.eq_ignore_ascii_case("end") {
            return Some(Self::End);
        }
        if let Some(raw) = s.strip_suffix('%') {
            let percent = raw.trim_end().parse::<f64>().ok()?;
            return (0.0..=1e8).contains(&percent).then_some(Self::Percent(percent));
        }
        Some(Self::Length(TabLength::parse(s, dpi)?))
    }
}

/// One stop in a paragraph style or a single inline override.
#[derive(Clone, Debug, PartialEq)]
pub struct TabStop {
    /// Requested position.
    pub position: TabPosition,
    /// Anchor in the field after the tab.
    pub align: TabAlign,
    /// Repeating pattern or the reserved value `rule`.
    pub leader: Option<Arc<str>>,
    /// Minimum separation of the leader from neighbouring text.
    pub gap: TabLength,
    /// Separator to use instead of the publication's default.
    pub decimal: Option<Arc<str>>,
}

fn present(s: Option<&str>) -> Option<Arc<str>> {
    s.filter(|t| !t.is_empty()).map(Into::into)
}

impl TabStop {
    /// A leading stop without a leader or decimal override.
    pub fn new(position: TabPosition) -> Self {
        Self { position, align: TabAlign::Start, leader: None, gap: TabLength::Em(0.5), decimal: None }
    }

    fn read(v: &Value, dpi: f64) -> Option<Self> {
        let pos = v.get("position")?;
        let position = match pos.as_str() {
            Some(s) => TabPosition::parse(s, dpi)?,
            None => TabPosition::Length(TabLength::read(pos, dpi)?),
        };
        Some(Self {
            position,
            align: TabAlign::parse(v["align"].as_str()),
            leader: present(v["leader"].as_str()),
            gap: TabLength::read(&v["leaderGap"], dpi).unwrap_or(TabLength::Em(0.5)),
            decimal: present(v["decimalChar"].as_str()),
        })
    }

    pub(crate) fn inline(attrs: &Attributes, dpi: f64) -> Option<Self> {
        let get = |name| attrs.get(name).map(String::as_str);
        Some(Self {
            position: TabPosition::parse(get("at")?, dpi)?,
            align: TabAlign::parse(get("align").map(|s| s.trim().to_ascii_lowercase()).as_deref()),
            leader: present(get("leader")),
            gap: get("gap").and_then(|v| TabLength::parse(v, dpi)).unwrap_or(TabLength::Em(0.5)),
            decimal: present(get("decimal")),
        })
    }
}

/// Shared tab stops. The order in the file is retained for equal positions.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TabSettings {
    /// Local settings replace the complete inherited list.
    pub stops: Arc<[TabStop]>,
    /// Repeated leading stops beyond the last configured position.
    pub interval: Option<TabLength>,
}

impl TabSettings {
    pub(super) fn inherit(base: Option<&Arc<Self>>, local: &Value, dpi: f64) -> Option<Arc<Self>> {
        let list = local["tabStops"].as_array();
        let interval = &local["tabInterval"];
        if list.is_none() && interval.is_null() {
            return base.cloned();
        }
        let stops = match list {
            Some(s) => s.iter().filter_map(|v| TabStop::read(v, dpi)).collect(),
            None => base.map(|v| v.stops.clone()).unwrap_or_default(),
        };
        let interval = if interval.is_null() {
            base.and_then(|v| v.interval)
        } else {
            TabLength::read(interval, dpi).filter(|v| v.pixels(1.) > 0.)
        };
        (!stops.is_empty() || interval.is_some()).then(|| Arc::new(Self { stops, interval }))
    }
}

/// The publication's Western-digit decimal separator. Each twelve-byte row
/// holds language, script, region, separator and newline. See decimal-data.mjs.
pub(super) fn decimal(locale: &str) -> char {
    use crate::language::tag::{normalized, parts};
    const DATA: &[[u8; 12]] = {
        let (rows, rest) = include_bytes!("../../data/decimals.txt").as_chunks::<12>();
        assert!(rest.is_empty());
        rows
    };
    let tag = normalized(locale);
    let p = parts(&tag);
    let mut key = [b'.'; 10];
    if !(2..=3).contains(&p.language.len()) {
        return '.';
    }
    key[..p.language.len()].copy_from_slice(p.language.as_bytes());
    let find = |k: &[u8; 10]| DATA.binary_search_by(|row| row[..10].cmp(k)).ok().map(|i| DATA[i][10] as char);
    if p.region.len() <= 3 {
        key[7..7 + p.region.len()].copy_from_slice(p.region.as_bytes());
    }
    if p.explicit && p.script.len() == 4 {
        let mut with = key;
        with[3..7].copy_from_slice(p.script.as_bytes());
        if let Some(mark) = find(&with) {
            return mark;
        }
        if !p.region.is_empty() {
            with[7..].fill(b'.');
            if let Some(mark) = find(&with) {
                return mark;
            }
        }
    }
    if !p.region.is_empty() {
        if let Some(mark) = find(&key) {
            return mark;
        }
        key[7..].fill(b'.');
    }
    find(&key).unwrap_or('.')
}

#[cfg(test)]
mod tests {
    #[test]
    fn decimal_mark_uses_the_publication_locale() {
        for tag in ["es", "es-ES", "ar-MA", "en-ZA", "de", "fr-CA", "ff-Latn", "pt-BR", "spa"] {
            assert_eq!(super::decimal(tag), ',', "{tag}");
        }
        for tag in ["en", "ar", "es-MX", "es-419", "ja-JP", "de-CH", "ff-Adlm-SN", "und"] {
            assert_eq!(super::decimal(tag), '.', "{tag}");
        }
    }
}
