//! Render compile-checked TypeScript from the native spelling tables.
use super::vocabulary::*;

const HEADER: &str = r#"// Generated from rust/crates/engine/src/config/vocabulary.rs.
// Run the config_keys example with --typescript. Preserve spelling order.
import type {
  PostextConfig, PageConfig, LayoutConfig, BodyTextConfig, MarkdownConfig, MathConfig, FootnotesConfig,
  LinksConfig, TableStyleConfig, CaptionStyleConfig, DiagramStyleLayer, DiagramsConfig, DiagramThemeConfig,
  DiagramFontConfig, DiagramNodeConfig, DiagramEdgeConfig, DiagramGroupConfig, DiagramNoteConfig,
  DiagramSpacingConfig, DiagramClassConfig, DiagramTypeName,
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
