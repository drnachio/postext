//! Interactive form data. Calculations and formatting can run without a
//! PDF reader. Attribute names and number formats follow the chip syntax.
mod calculation;
mod number;

use crate::markup::Attributes;
pub use calculation::{Argument, Calculation, Operation};
pub use number::{NumberFormat, NumberStyle};

/// Type of the control a native editor can use for a field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Free text.
    Text,
    /// Right-aligned numeric entry.
    Number,
    /// An on or off state.
    Checkbox,
    /// One of the listed options.
    Choice,
}
impl Kind {
    /// Name in the document interchange.
    pub fn name(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Number => "number",
            Self::Checkbox => "checkbox",
            Self::Choice => "choice",
        }
    }
}

/// A field declaration independent of its position and current value.
#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    /// Dotted name within the document.
    pub name: String,
    /// Type of control.
    pub kind: Kind,
    /// Optional display format.
    pub format: Option<NumberFormat>,
    /// Formula evaluated in the context of other fields.
    pub calculation: Option<Calculation>,
    /// Custom on state for a check box.
    pub on: Option<String>,
    /// Choices in source order.
    pub options: Vec<String>,
    /// Computed values are read-only.
    pub readonly: bool,
    /// Required for submission.
    pub required: bool,
    /// Permit multiple lines of text.
    pub multiline: bool,
    /// Accessible description, when provided.
    pub tooltip: Option<String>,
}
impl Field {
    /// Interpret a parsed chip's attributes. Invalid optional attributes
    /// are ignored. Call [Calculation::parse] to check a formula alone.
    pub fn parse(attrs: &Attributes) -> Option<Self> {
        let get = |key: &str| attrs.get(key).map_or("", String::as_str);
        let flag = |key: &str| attrs.get(key).is_some_and(|s| s != "false");
        let name = get("field").trim();
        if name.is_empty() {
            return None;
        }
        let kind = match get("kind") {
            "text" => Kind::Text,
            "number" => Kind::Number,
            "checkbox" => Kind::Checkbox,
            "choice" => Kind::Choice,
            _ if !get("calc").is_empty() || !get("format").is_empty() => Kind::Number,
            _ => Kind::Text,
        };
        let calculation = Calculation::parse(get("calc"));
        let on = get("on").trim();
        let tooltip = get("tooltip");
        Some(Self {
            name: name.into(),
            kind,
            format: NumberFormat::parse(get("format")),
            on: (kind == Kind::Checkbox && !on.is_empty()).then(|| on.to_owned()),
            options: get("options").split('|').map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned).collect(),
            readonly: flag("readonly") || calculation.is_some(),
            required: flag("required"),
            multiline: flag("multiline"),
            tooltip: (!tooltip.is_empty()).then(|| tooltip.to_owned()),
            calculation,
        })
    }
    /// Visible value, leaving the underlying input unchanged for calculations.
    pub fn display(&self, value: &str, style: &NumberStyle) -> String {
        if self.kind == Kind::Number
            && let Some(number) = self.format.and_then(|f| style.format(value, f))
        {
            return number;
        }
        value.to_owned()
    }
}
impl crate::Chip {
    /// Parse the field associated with this box, when it has a name.
    pub fn form_field(&self) -> Option<Field> {
        Field::parse(&self.attrs)
    }
}
