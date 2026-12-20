//! Normalized authoring properties for runs and paragraphs.
use super::super::story::Direction;
use serde::Serialize;

/// IDML capitalization rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize)]
#[serde(rename_all = "PascalCase")]
pub enum Capitalization {
    /// Authored case.
    #[default]
    Normal,
    /// Small capitals.
    SmallCaps,
    /// Uppercase.
    AllCaps,
    /// Capitals replaced with small capitals.
    CapToSmallCap,
}

/// Baseline and OpenType position rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize)]
#[serde(rename_all = "PascalCase")]
pub enum Position {
    /// Normal baseline.
    #[default]
    Normal,
    /// Synthetic superscript.
    Superscript,
    /// Synthetic subscript.
    Subscript,
    /// OpenType superscript.
    #[serde(rename = "OTSuperscript")]
    OtSuperscript,
    /// OpenType subscript.
    #[serde(rename = "OTSubscript")]
    OtSubscript,
    /// OpenType numerator.
    #[serde(rename = "OTNumerator")]
    OtNumerator,
    /// OpenType denominator.
    #[serde(rename = "OTDenominator")]
    OtDenominator,
}

/// Basic visual alignment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Alignment {
    /// Left.
    #[default]
    Left,
    /// Centered.
    Center,
    /// Right.
    Right,
    /// Justified.
    Justify,
}

/// Alignment of a tab stop.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize)]
#[serde(rename_all = "PascalCase")]
pub enum TabAlignment {
    /// Left aligned.
    #[default]
    LeftAlign,
    /// Centered.
    CenterAlign,
    /// Right aligned.
    RightAlign,
    /// Aligned to a specific character.
    CharacterAlign,
}

/// Full authored paragraph alignment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize)]
#[serde(rename_all = "PascalCase")]
pub enum Justification {
    /// Ragged right.
    #[default]
    LeftAlign,
    /// Ragged left.
    RightAlign,
    /// Centered.
    CenterAlign,
    /// Last line left.
    LeftJustified,
    /// Last line right.
    RightJustified,
    /// Last line centered.
    CenterJustified,
    /// Last line justified.
    FullyJustified,
    /// Toward the spine.
    ToBindingSide,
    /// Away from the spine.
    AwayFromBindingSide,
}

/// Type of a list marker.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ListKind {
    /// Bullet.
    #[default]
    Bullet,
    /// Automatic numbering.
    Numbered,
}

/// Reference for the length of a paragraph rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize)]
#[serde(rename_all = "PascalCase")]
pub enum RuleWidth {
    /// Full column measure.
    #[default]
    ColumnWidth,
    /// Line measure.
    TextWidth,
}

/// Ruby annotation settings.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Ruby {
    /// Authored annotation.
    pub text: String,
    /// Group or per-character annotation.
    #[serde(rename = "type")]
    pub kind: String,
    /// Placement relative to the main text.
    pub position: String,
    /// Alignment rule.
    pub alignment: String,
}

/// Japanese emphasis mark.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Kenten {
    /// Mark type.
    pub kind: String,
    /// Custom character.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub character: Option<String>,
    /// Position relative to text.
    pub position: String,
}

/// Resolved local and inherited character settings.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CharacterFormat {
    /// Family without the built-in name prefix.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_family: Option<String>,
    /// Selected font style.
    pub font_style: String,
    /// Nominal size in points.
    pub point_size: f64,
    /// Line advance in points.
    pub leading: f64,
    /// Leading is calculated from a percentage.
    pub auto_leading: bool,
    /// Foreground swatch.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill_color: Option<String>,
    /// Foreground tint percentage.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill_tint: Option<f64>,
    /// Outline swatch.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stroke_color: Option<String>,
    /// Outline thickness.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stroke_weight: Option<f64>,
    /// Tracking in thousandths of an em.
    pub tracking: f64,
    /// Kerning strategy.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kerning: Option<String>,
    /// Capitalization rule.
    pub capitalization: Capitalization,
    /// Superscript, subscript or feature.
    pub position: Position,
    /// Underline applied.
    pub underline: bool,
    /// Strike through applied.
    pub strike_thru: bool,
    /// Baseline shift in points.
    pub baseline_shift: f64,
    /// Horizontal percentage.
    pub horizontal_scale: f64,
    /// Vertical percentage.
    pub vertical_scale: f64,
    /// Slant angle.
    pub skew: f64,
    /// Authored dictionary name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// Corresponding language tag if known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language_tag: Option<String>,
    /// Prevent line breaks inside the run.
    pub no_break: bool,
    /// Standard ligatures enabled.
    pub ligatures: bool,
    /// Explicit character direction.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub character_direction: Option<Direction>,
    /// Ruby settings.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ruby: Option<Ruby>,
    /// Horizontal run within a vertical line.
    pub tatechuyoko: bool,
    /// Emphasis mark.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kenten: Option<Kenten>,
    /// Enabled OpenType flags in inherited source order.
    pub open_type: Vec<String>,
}

/// Paragraph tab in points from the left text edge.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct TabStop {
    /// Distance to the stop.
    pub position: f64,
    /// Alignment rule.
    pub alignment: TabAlignment,
    /// Character for a character-aligned tab.
    pub alignment_character: String,
    /// Fill pattern before the stop.
    pub leader: String,
}

/// Paragraph rule above or below the lines.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Rule {
    /// Line thickness.
    pub weight: f64,
    /// Optional stroke swatch.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// Tint percentage.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tint: Option<f64>,
    /// Vertical offset.
    pub offset: f64,
    /// Indent at start.
    pub left_indent: f64,
    /// Indent at end.
    pub right_indent: f64,
    /// Length rule.
    pub width: RuleWidth,
    /// Stroke style.
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
}

/// Resolved bullet or number style.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ListFormat {
    /// List marker type.
    #[serde(rename = "type")]
    pub kind: ListKind,
    /// One-based level.
    pub level: usize,
    /// Bullet character.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bullet: Option<String>,
    /// Bullet font.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bullet_font: Option<String>,
    /// Font-specific glyph identifier.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bullet_glyph: Option<f64>,
    /// Numbering expression.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expression: Option<String>,
    /// Number format.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub number_format: Option<String>,
    /// Numbering restart value.
    pub start_at: f64,
    /// Continue existing list.
    pub continues: bool,
    /// Text after a marker.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_after: Option<String>,
    /// Numbering list ID.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub numbering_list: Option<String>,
    /// Character style for the marker.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub character_style: Option<String>,
}

/// Initial letter or group spanning lines.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DropCap {
    /// Number of initial characters.
    pub characters: f64,
    /// Number of lines to span.
    pub lines: f64,
    /// Applied character style.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub character_style: Option<String>,
}

/// Page break constraints of a paragraph.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Keep {
    /// Number of lines to keep with the next paragraph.
    pub with_next: f64,
    /// Constrain breaks within the paragraph.
    pub lines_together: bool,
    /// Disallow all breaks within the paragraph.
    pub all_lines_together: bool,
    /// Minimum lines at the start.
    pub first_lines: f64,
    /// Minimum lines at the end.
    pub last_lines: f64,
    /// Keep with the preceding paragraph.
    pub with_previous: bool,
}

/// Background of a paragraph.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Shading {
    /// Background swatch.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// Optional tint.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tint: Option<f64>,
}

/// Paragraph border.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Border {
    /// Stroke swatch.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// Thickness of the top border in points.
    pub weight: f64,
}

/// Resolved paragraph formatting in points.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParagraphFormat {
    /// Exact authoring rule.
    pub justification: Justification,
    /// Basic alignment.
    pub align: Alignment,
    /// Left indentation.
    pub left_indent: f64,
    /// Right indentation.
    pub right_indent: f64,
    /// Additional first line offset.
    pub first_line_indent: f64,
    /// Last line offset.
    pub last_line_indent: f64,
    /// Spacing before.
    pub space_before: f64,
    /// Spacing after.
    pub space_after: f64,
    /// Paragraph direction.
    pub direction: Direction,
    /// Automatic hyphenation enabled.
    pub hyphenation: bool,
    /// Stops sorted by position.
    pub tabs: Vec<TabStop>,
    /// Initial letter formatting.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drop_cap: Option<DropCap>,
    /// Page break constraints.
    pub keep: Keep,
    /// Explicit start rule.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_paragraph: Option<String>,
    /// List marker.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub list: Option<ListFormat>,
    /// Rule before the paragraph.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rule_above: Option<Rule>,
    /// Rule after the paragraph.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rule_below: Option<Rule>,
    /// Number of columns spanned, or All.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub span_columns: Option<String>,
    /// Background color.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shading: Option<Shading>,
    /// Border color and width.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub border: Option<Border>,
    /// Composer name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub composer: Option<String>,
}
