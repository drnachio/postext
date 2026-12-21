//! Render compile-checked TypeScript from the native spelling tables.
use super::vocabulary::*;

const HEADER: &str = r#"// Generated from rust/crates/engine/src/config/vocabulary.rs.
// Run the config_keys example with --typescript. Preserve spelling order.
import type {
  PostextConfig, PageConfig, LayoutConfig, BodyTextConfig, MarkdownConfig, MathConfig, FootnotesConfig,
  LinksConfig, TableStyleConfig, CaptionStyleConfig, DiagramStyleLayer, DiagramsConfig, DiagramThemeConfig,
  DiagramFontConfig, DiagramNodeConfig, DiagramEdgeConfig, DiagramGroupConfig, DiagramNoteConfig,
  DiagramSpacingConfig, DiagramClassConfig, DiagramTypeName,
  HeadingsConfig, ColumnBalancingConfig, HeadingLevelConfig, HeadingStyleConfig, ParagraphStyleConfig,
  ParagraphDropCap, DropCapLeadIn, TabStop, CanvasViewerConfig, ChecksConfig, ContentInConfigCheckConfig,
  LineNumbersConfig, CodeStyleConfig, CodeCalloutsConfig, CodeCalloutListConfig, CodeTokenStyle,
  InlineCodeStyleConfig, ComicsConfig, PanelStyleConfig, NamedPanelStyleConfig, LetteringConfig,
  BalloonStyleConfig, ComicCastMember, CodeTokenKind,
} from '../../types.js';"#;

fn entries(items: impl Iterator<Item = String>) {
    let mut line = String::new();
    for entry in items {
        if line.len() + entry.len() + 2 > 114 {
            println!("  {line}");
            line.clear();
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(&entry);
        line.push(',');
    }
    if !line.is_empty() {
        println!("  {line}");
    }
}

pub(super) fn write() {
    println!("{HEADER}");
    let groups = [
        ("CONFIG_KEYS", CONFIG_KEYS, "keyof PostextConfig"),
        ("PAGE_KEYS", PAGE_KEYS, "keyof PageConfig"),
        ("LAYOUT_KEYS", LAYOUT_KEYS, "keyof LayoutConfig"),
        ("BODY_TEXT_KEYS", BODY_TEXT_KEYS, "keyof BodyTextConfig"),
        ("MARKDOWN_KEYS", MARKDOWN_KEYS, "keyof MarkdownConfig"),
        ("MATH_KEYS", MATH_KEYS, "keyof MathConfig"),
        ("FOOTNOTES_KEYS", FOOTNOTES_KEYS, "keyof FootnotesConfig"),
        ("LINKS_KEYS", LINKS_KEYS, "keyof LinksConfig"),
        ("TABLE_STYLE_KEYS", TABLE_STYLE_KEYS, "keyof TableStyleConfig"),
        ("CAPTION_STYLE_KEYS", CAPTION_STYLE_KEYS, "keyof CaptionStyleConfig"),
        ("LAYER_KEYS", LAYER_KEYS, "keyof DiagramStyleLayer"),
        ("DIAGRAMS_KEYS", DIAGRAMS_KEYS, "keyof DiagramsConfig"),
        ("DIAGRAM_THEME_KEYS", DIAGRAM_THEME_KEYS, "keyof DiagramThemeConfig"),
        ("DIAGRAM_FONT_KEYS", DIAGRAM_FONT_KEYS, "keyof DiagramFontConfig"),
        ("DIAGRAM_NODE_KEYS", DIAGRAM_NODE_KEYS, "keyof DiagramNodeConfig"),
        ("DIAGRAM_EDGE_KEYS", DIAGRAM_EDGE_KEYS, "keyof DiagramEdgeConfig"),
        ("DIAGRAM_GROUP_KEYS", DIAGRAM_GROUP_KEYS, "keyof DiagramGroupConfig"),
        ("DIAGRAM_NOTE_KEYS", DIAGRAM_NOTE_KEYS, "keyof DiagramNoteConfig"),
        ("DIAGRAM_SPACING_KEYS", DIAGRAM_SPACING_KEYS, "keyof DiagramSpacingConfig"),
        ("DIAGRAM_PRINT_KEYS", DIAGRAM_PRINT_KEYS, "keyof NonNullable<DiagramsConfig['print']>"),
        ("DIAGRAM_GRID_KEYS", DIAGRAM_GRID_KEYS, "keyof NonNullable<DiagramThemeConfig['grid']>"),
        ("DIAGRAM_CLASS_KEYS", DIAGRAM_CLASS_KEYS, "keyof DiagramClassConfig"),
        ("DIAGRAM_CLASS_NODE_KEYS", DIAGRAM_CLASS_NODE_KEYS, "keyof NonNullable<DiagramClassConfig['node']>"),
        ("DIAGRAM_CLASS_EDGE_KEYS", DIAGRAM_CLASS_EDGE_KEYS, "keyof NonNullable<DiagramClassConfig['edge']>"),
        ("DIAGRAM_TYPE_KEYS", DIAGRAM_TYPE_KEYS, "DiagramTypeName"),
        ("HEADINGS_KEYS", HEADINGS_KEYS, "keyof HeadingsConfig"),
        ("BALANCING_KEYS", BALANCING_KEYS, "keyof ColumnBalancingConfig"),
        ("HEADING_LEVEL_KEYS", HEADING_LEVEL_KEYS, "keyof HeadingLevelConfig"),
        ("HEADING_STYLE_KEYS", HEADING_STYLE_KEYS, "keyof HeadingStyleConfig"),
        ("PARAGRAPH_STYLE_KEYS", PARAGRAPH_STYLE_KEYS, "keyof ParagraphStyleConfig"),
        ("DROP_CAP_KEYS", DROP_CAP_KEYS, "keyof ParagraphDropCap"),
        ("DROP_CAP_LEAD_IN_KEYS", DROP_CAP_LEAD_IN_KEYS, "keyof DropCapLeadIn"),
        ("TAB_STOP_KEYS", TAB_STOP_KEYS, "keyof TabStop"),
        ("CANVAS_VIEWER_KEYS", CANVAS_VIEWER_KEYS, "keyof CanvasViewerConfig"),
        ("CHECKS_KEYS", CHECKS_KEYS, "keyof ChecksConfig"),
        ("CONTENT_IN_CONFIG_KEYS", CONTENT_IN_CONFIG_KEYS, "keyof ContentInConfigCheckConfig"),
        ("LINE_NUMBERS_KEYS", LINE_NUMBERS_KEYS, "keyof LineNumbersConfig"),
        ("CODE_STYLE_KEYS", CODE_STYLE_KEYS, "keyof CodeStyleConfig"),
        ("CODE_CALLOUTS_KEYS", CODE_CALLOUTS_KEYS, "keyof CodeCalloutsConfig"),
        ("CODE_CALLOUT_LIST_KEYS", CODE_CALLOUT_LIST_KEYS, "keyof CodeCalloutListConfig"),
        ("CODE_TOKEN_STYLE_KEYS", CODE_TOKEN_STYLE_KEYS, "keyof CodeTokenStyle"),
        ("INLINE_CODE_KEYS", INLINE_CODE_KEYS, "keyof InlineCodeStyleConfig"),
        ("COMICS_KEYS", COMICS_KEYS, "keyof ComicsConfig"),
        ("COMICS_FRAME_KEYS", COMICS_FRAME_KEYS, "keyof NonNullable<ComicsConfig['frame']>"),
        ("COMICS_GUTTER_KEYS", COMICS_GUTTER_KEYS, "keyof NonNullable<ComicsConfig['gutter']>"),
        ("PANEL_STYLE_KEYS", PANEL_STYLE_KEYS, "keyof PanelStyleConfig"),
        ("NAMED_PANEL_STYLE_KEYS", NAMED_PANEL_STYLE_KEYS, "keyof NamedPanelStyleConfig"),
        ("LETTERING_KEYS", LETTERING_KEYS, "keyof LetteringConfig"),
        ("BALLOON_STYLE_KEYS", BALLOON_STYLE_KEYS, "keyof BalloonStyleConfig"),
        ("CAST_KEYS", CAST_KEYS, "keyof ComicCastMember"),
        ("CODE_TOKEN_KIND_KEYS", CODE_TOKEN_KIND_KEYS, "CodeTokenKind"),
    ];
    for (name, group, ty) in groups {
        println!("\nexport const {name} = {{");
        entries(group.iter().map(|key| format!("{key}: true")));
        println!("}} satisfies Record<{ty}, true>;");
    }
    let hints = [("TOP_LEVEL_HINTS", TOP_LEVEL_HINTS), ("LAYER_HINTS", LAYER_HINTS), ("CLASS_HINTS", CLASS_HINTS)];
    for (name, pairs) in hints {
        println!("\nexport const {name}: Readonly<Record<string, string>> = {{");
        entries(pairs.iter().map(|(key, value)| format!("{key}: '{value}'")));
        println!("}};");
    }
}
