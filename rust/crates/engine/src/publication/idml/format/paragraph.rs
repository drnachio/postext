use super::super::{
    story::Direction,
    xml::{Element, Node},
};
use super::{
    Alignment, Border, Cascade, DropCap, Justification, Keep, ListFormat, ListKind, ParagraphFormat, Rule, RuleWidth,
    Shading, TabAlignment, TabStop, plain,
};

fn field(el: &Element, name: &str) -> String {
    let mut out = String::new();
    if let Some(value) = el.elements().rev().find(|f| f.local() == name) {
        for child in &value.children {
            if let Node::Text(s) = child {
                out.push_str(s)
            }
        }
    }
    out
}
fn justification(value: Option<&str>) -> (Justification, Alignment) {
    use Justification::*;
    let kind = match value {
        Some("RightAlign") => RightAlign,
        Some("CenterAlign") => CenterAlign,
        Some("LeftJustified") => LeftJustified,
        Some("RightJustified") => RightJustified,
        Some("CenterJustified") => CenterJustified,
        Some("FullyJustified") => FullyJustified,
        Some("ToBindingSide") => ToBindingSide,
        Some("AwayFromBindingSide") => AwayFromBindingSide,
        _ => LeftAlign,
    };
    (
        kind,
        match kind {
            LeftJustified | RightJustified | CenterJustified | FullyJustified => Alignment::Justify,
            RightAlign => Alignment::Right,
            CenterAlign => Alignment::Center,
            _ => Alignment::Left,
        },
    )
}
impl Cascade<'_> {
    /// Sorted tab stops, including the leader and alignment character.
    pub fn tab_stops(self) -> Vec<TabStop> {
        let Some(list) = self.property("TabList") else { return Vec::new() };
        let mut stops: Vec<_> = list
            .named("ListItem")
            .filter_map(|record| {
                let pos = field(record, "Position");
                let position = if pos.trim().is_empty() {
                    0.
                } else {
                    pos.trim().parse::<f64>().ok().filter(|n| n.is_finite())?
                };
                let alignment = match field(record, "Alignment").as_str() {
                    "RightAlign" => TabAlignment::RightAlign,
                    "CenterAlign" => TabAlignment::CenterAlign,
                    "CharacterAlign" => TabAlignment::CharacterAlign,
                    _ => TabAlignment::LeftAlign,
                };
                Some(TabStop {
                    position,
                    alignment,
                    alignment_character: field(record, "AlignmentCharacter"),
                    leader: field(record, "Leader"),
                })
            })
            .collect();
        stops.sort_by(|a, b| a.position.partial_cmp(&b.position).unwrap());
        stops
    }
    fn rule(self, which: &str) -> Option<Rule> {
        if !self.flag(which) {
            return None;
        }
        let field = |s| format!("{which}{s}");
        let measure = |key| self.number(&field(key)).unwrap_or_default();
        Some(Rule {
            weight: self.number(&field("LineWeight")).unwrap_or(1.),
            color: self.property_ref(&field("Color")).filter(|s| s != "Text Color"),
            tint: self.tint(&field("Tint")),
            offset: measure("Offset"),
            left_indent: measure("LeftIndent"),
            right_indent: measure("RightIndent"),
            width: if self.attr(&field("Width")) == Some("TextWidth") {
                RuleWidth::TextWidth
            } else {
                RuleWidth::ColumnWidth
            },
            kind: self.property_ref(&field("Type")),
        })
    }
    fn list(self) -> Option<ListFormat> {
        let kind = match self.attr("BulletsAndNumberingListType")? {
            "BulletList" => ListKind::Bullet,
            "NumberedList" => ListKind::Numbered,
            _ => return None,
        };
        let level = self.number("NumberingLevel").unwrap_or(1.).round().max(1.) as usize;
        let mut list = ListFormat { kind, level, continues: true, start_at: 1., ..Default::default() };
        match kind {
            ListKind::Bullet => {
                let def = self.property("BulletChar");
                let code = def.and_then(|v| v.number("BulletCharacterValue"));
                if def.and_then(|v| v.attr("BulletCharacterType")) == Some("GlyphWithFont") {
                    list.bullet_glyph = code;
                } else {
                    list.bullet = Some(
                        code.filter(|n| *n > 0. && n.fract() == 0.)
                            .and_then(|n| char::from_u32(n as u32))
                            .unwrap_or('•')
                            .to_string(),
                    );
                }
                list.bullet_font = self.text("BulletsFont").map(|s| plain(&s).to_string()).filter(|s| !s.is_empty());
                list.text_after = self.attr("BulletsTextAfter").map(String::from);
                list.character_style = self.property_ref("BulletsCharacterStyle");
            }
            ListKind::Numbered => {
                list.expression = Some(self.attr("NumberingExpression").unwrap_or("^#.^t").into());
                list.number_format = self.text("NumberingFormat");
                list.start_at = self.number("NumberingStartAt").unwrap_or(1.);
                list.continues = self.attr("NumberingContinue") != Some("false");
                list.numbering_list = self.property_ref("AppliedNumberingList");
                list.character_style = self.property_ref("NumberingCharacterStyle");
            }
        }
        Some(list)
    }
    /// Resolve paragraph defaults, spacing, keep constraints, ornaments
    /// and list settings in the authoring coordinate space.
    pub fn paragraph_format(self) -> ParagraphFormat {
        let (justification, align) = justification(self.attr("Justification"));
        let distance = |key| self.number(key).unwrap_or_default();
        let direction = if self.attr("ParagraphDirection") == Some("RightToLeftDirection") {
            Direction::Rtl
        } else {
            Direction::Ltr
        };
        let keep = Keep {
            with_next: distance("KeepWithNext"),
            lines_together: self.flag("KeepLinesTogether"),
            all_lines_together: self.flag("KeepAllLinesTogether"),
            first_lines: self.number("KeepFirstLines").unwrap_or(2.),
            last_lines: self.number("KeepLastLines").unwrap_or(2.),
            with_previous: self.flag("KeepWithPrevious"),
        };
        let characters = distance("DropCapCharacters");
        let lines = distance("DropCapLines");
        let drop_cap = (characters > 0. && lines > 1.).then(|| DropCap {
            characters,
            lines,
            character_style: self.property_ref("DropCapStyle"),
        });
        let shading = self.flag("ParagraphShadingOn").then(|| Shading {
            color: self.property_ref("ParagraphShadingColor"),
            tint: self.tint("ParagraphShadingTint"),
        });
        let border = self.flag("ParagraphBorderOn").then(|| Border {
            color: self.property_ref("ParagraphBorderColor"),
            weight: self.number("ParagraphBorderTopLineWeight").unwrap_or(1.),
        });
        ParagraphFormat {
            justification,
            align,
            left_indent: distance("LeftIndent"),
            right_indent: distance("RightIndent"),
            first_line_indent: distance("FirstLineIndent"),
            last_line_indent: distance("LastLineIndent"),
            space_before: distance("SpaceBefore"),
            space_after: distance("SpaceAfter"),
            direction,
            hyphenation: self.attr("Hyphenation") != Some("false"),
            tabs: self.tab_stops(),
            drop_cap,
            keep,
            start_paragraph: self.nonempty("StartParagraph").filter(|s| *s != "Anywhere").map(String::from),
            list: self.list(),
            rule_above: self.rule("RuleAbove"),
            rule_below: self.rule("RuleBelow"),
            span_columns: (self.attr("SpanColumnType") == Some("SpanColumns"))
                .then(|| self.text("SpanSplitColumnCount").unwrap_or_else(|| "All".into())),
            shading,
            border,
            composer: self.nonempty("Composer").map(|v| plain(v).into()),
        }
    }
}
