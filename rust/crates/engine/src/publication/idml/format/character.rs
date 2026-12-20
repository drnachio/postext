use super::super::{design::language_tag, story::Direction};
use super::{Capitalization, Cascade, CharacterFormat, Kenten, Position, Ruby, plain};

impl Cascade<'_> {
    /// Resolved line advance and whether it uses automatic leading.
    pub fn leading(self, point_size: f64) -> (f64, bool) {
        let fixed = self
            .property("Leading")
            .filter(|p| p.attr("type") != Some("enumeration"))
            .and_then(|p| p.numeric_text())
            .or_else(|| self.number("Leading"));
        if let Some(value) = fixed {
            (value, false)
        } else {
            (point_size * self.number("AutoLeading").unwrap_or(120.) / 100., true)
        }
    }
    fn open_type(self) -> Vec<String> {
        let mut flags = Vec::new();
        for p in self.layers.into_iter().flatten() {
            for name in p.attrs.keys() {
                if name.as_bytes().strip_prefix(b"OTF").and_then(|s| s.first()).is_some_and(u8::is_ascii_uppercase)
                    && self.flag(name)
                    && !flags.contains(name)
                {
                    flags.push(name.clone());
                }
            }
        }
        flags
    }
    /// Resolve the effective character format, including language,
    /// positional features, ruby, tate-chu-yoko and kenten.
    pub fn character_format(self) -> CharacterFormat {
        let point_size = self.number("PointSize").unwrap_or(12.);
        let (leading, auto_leading) = self.leading(point_size);
        let font_family = self
            .text("AppliedFont")
            .or_else(|| self.nonempty("AppliedFont").map(String::from))
            .map(|s| plain(&s).into());
        let font_style = self.attr("FontStyle").map(plain).filter(|s| !s.is_empty()).unwrap_or("Regular").to_owned();
        let language = self.named("AppliedLanguage");
        let language_tag = language.as_deref().and_then(language_tag);
        let language = language.as_deref().map(|s| plain(s.strip_prefix("Language/").unwrap_or(s)).into());
        let capitalization = match self.attr("Capitalization") {
            Some("SmallCaps") => Capitalization::SmallCaps,
            Some("AllCaps") => Capitalization::AllCaps,
            Some("CapToSmallCap") => Capitalization::CapToSmallCap,
            _ => Capitalization::Normal,
        };
        let position = match self.attr("Position") {
            Some("Superscript") => Position::Superscript,
            Some("Subscript") => Position::Subscript,
            Some("OTSuperscript") => Position::OtSuperscript,
            Some("OTSubscript") => Position::OtSubscript,
            Some("OTNumerator") => Position::OtNumerator,
            Some("OTDenominator") => Position::OtDenominator,
            _ => Position::Normal,
        };
        let character_direction = match self.attr("CharacterDirection") {
            Some("RightToLeftDirection") => Some(Direction::Rtl),
            Some("LeftToRightDirection") => Some(Direction::Ltr),
            _ => None,
        };
        let ruby = self
            .nonempty("RubyString")
            .filter(|_| !matches!(self.attr("RubyFlag"), None | Some("false" | "0")))
            .map(|s| Ruby {
                text: s.into(),
                kind: self.attr("RubyType").unwrap_or("PerCharacterRuby").into(),
                position: self.attr("RubyPosition").unwrap_or("AboveRight").into(),
                alignment: self.attr("RubyAlignment").unwrap_or("RubyJIS").into(),
            });
        let kenten = self.nonempty("KentenKind").filter(|s| *s != "None").map(|kind| Kenten {
            kind: kind.into(),
            character: self.nonempty("KentenCustomCharacter").map(String::from),
            position: self.attr("KentenPosition").unwrap_or("AboveRight").into(),
        });
        CharacterFormat {
            font_family,
            font_style,
            point_size,
            leading,
            auto_leading,
            fill_color: self.named("FillColor"),
            fill_tint: self.tint("FillTint"),
            stroke_color: self.named("StrokeColor"),
            stroke_weight: self.number("StrokeWeight"),
            tracking: self.number("Tracking").unwrap_or_default(),
            kerning: self.nonempty("KerningMethod").map(|s| plain(s).into()),
            capitalization,
            position,
            underline: self.flag("Underline"),
            strike_thru: self.flag("StrikeThru"),
            baseline_shift: self.number("BaselineShift").unwrap_or_default(),
            horizontal_scale: self.number("HorizontalScale").unwrap_or(100.),
            vertical_scale: self.number("VerticalScale").unwrap_or(100.),
            skew: self.number("Skew").unwrap_or_default(),
            language,
            language_tag,
            no_break: self.flag("NoBreak"),
            ligatures: self.attr("Ligatures") != Some("false"),
            character_direction,
            ruby,
            tatechuyoko: self.flag("Tatechuyoko"),
            kenten,
            open_type: self.open_type(),
        }
    }
}
