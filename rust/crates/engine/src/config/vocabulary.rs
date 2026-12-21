//! Canonical, ordered vocabulary for authored settings. The order
//! breaks ties in suggestions. Export the compatibility view with
//! `cargo run -p postext-engine --example config_keys -- --typescript`.

#[derive(Clone, Copy)]
pub(crate) struct Names {
    inherited: &'static [&'static str],
    keys: &'static [&'static str],
}
impl Names {
    const fn new(keys: &'static [&'static str]) -> Self {
        Self { inherited: &[], keys }
    }
    const fn layer(keys: &'static [&'static str]) -> Self {
        Self { inherited: LAYER_KEYS.keys, keys }
    }
    pub(crate) fn iter(self) -> impl Iterator<Item = &'static str> {
        self.inherited.iter().chain(self.keys).copied()
    }
}

pub(crate) const CONFIG_KEYS: Names = Names::new(&[
    "page",
    "layout",
    "bodyText",
    "headings",
    "tableStyle",
    "tableStyles",
    "captionStyle",
    "diagramStyle",
    "diagrams",
    "diagramThemes",
    "scoreStyle",
    "scoreStyles",
    "videoStyle",
    "paragraphStyles",
    "calloutStyles",
    "chipStyles",
    "characterStyles",
    "markStyles",
    "parts",
    "headingStyles",
    "toc",
    "index",
    "unorderedLists",
    "orderedLists",
    "math",
    "footnotes",
    "crossRefs",
    "citations",
    "links",
    "markdown",
    "typography",
    "conditions",
    "variables",
    "glossary",
    "cjk",
    "lineNumbers",
    "codeStyle",
    "header",
    "footer",
    "locale",
    "direction",
    "numerals",
    "debug",
    "htmlViewer",
    "canvasViewer",
    "folio",
    "production",
    "cover",
    "dieCuts",
    "comics",
    "pageTemplates",
    "chapterStyles",
    "labelStyles",
    "frameLooks",
    "composedViewerLeaf",
    "pdfGeneration",
    "epubGeneration",
    "braille",
    "print",
    "contrast",
    "checks",
    "colorPalette",
    "customFonts",
    "fontVariations",
    "symbolFont",
    "resourceTypes",
    "numbering",
    "exerciseStyles",
    "exercises",
]);

pub(crate) const PAGE_KEYS: Names = Names::new(&[
    "backgroundColor",
    "sizePreset",
    "width",
    "height",
    "margins",
    "dpi",
    "cutLines",
    "baselineGrid",
    "pageNumbering",
    "binding",
]);

pub(crate) const LAYOUT_KEYS: Names = Names::new(&[
    "layoutType",
    "columnCount",
    "gutterWidth",
    "sideColumnPercent",
    "sideColumnRole",
    "sideColumnSide",
    "columnRule",
    "fitFiguresToPage",
    "bitmapResolution",
    "floatShrink",
    "wrap",
    "floatsAtCitingPage",
    "maxTopFraction",
    "hugClosingFloats",
    "footFloatRow",
    "alignFloatsAcrossColumns",
    "pullFloatsToCitation",
    "floatsUnderOpener",
    "openerFloats",
    "inlineResourceGap",
    "inlineCaptionSide",
    "inlineResourceGapInBoxes",
    "flowColumns",
    "boxChildSplitMinLines",
    "writingMode",
]);

pub(crate) const BODY_TEXT_KEYS: Names = Names::new(&[
    "fontFamily",
    "figureStyle",
    "fontSize",
    "lineHeight",
    "paragraphSpacing",
    "color",
    "boldColor",
    "italicColor",
    "referenceColor",
    "referenceBold",
    "referenceItalic",
    "textAlign",
    "fontWeight",
    "boldFontWeight",
    "hyphenation",
    "firstLineIndent",
    "hangingIndent",
    "indentAfterHeading",
    "indentFirstInBox",
    "maxWordSpacing",
    "minWordSpacing",
    "wordSpacing",
    "maxJustifyTracking",
    "kashida",
    "kashidaPatterns",
    "kashidaPerWord",
    "kashidaMaxLength",
    "optimalLineBreaking",
    "optimalRagged",
    "breakAfterDashes",
    "breakAfterHyphens",
    "breakAfterSlashes",
    "hardLineBreaks",
    "justifyHardBreaks",
    "plusUnderline",
    "sectionBreak",
    "scriptContext",
    "shapingLanguage",
    "tabStops",
    "tabInterval",
    "repeatHyphen",
    "blockquote",
    "verse",
    "avoidOrphans",
    "orphanMinLines",
    "orphanPenalty",
    "avoidOrphansInLists",
    "avoidWidows",
    "widowMinLines",
    "widowPenalty",
    "avoidWidowsInLists",
    "shortListSplit",
    "shortListMaxItems",
    "slackWeight",
    "avoidRunts",
    "runtMinCharacters",
    "runtPenalty",
    "gradedRuntPenalty",
    "stacks",
    "stackMinCharacters",
    "stackPenalty",
    "citationBreaks",
    "citationBreakPenalty",
    "operatorBreaks",
    "operatorBreakPenalty",
    "wordTies",
    "wordTiePenalty",
    "avoidRuntsInLists",
    "tightenRunts",
    "maxRuntTracking",
    "keepColonWithList",
    "colonListRoom",
    "hyphenateAcrossColumns",
    "snapTopToGrid",
    "paragraphContainerSpacing",
    "paragraphStylesInBoxes",
    "emphasis",
    "tashkil",
]);

pub(crate) const MARKDOWN_KEYS: Names = Names::new(&["compat", "mathml", "trailingSpaceBreaks", "figurePlacement"]);

pub(crate) const MATH_KEYS: Names = Names::new(&[
    "enabled",
    "fontSizeScale",
    "color",
    "marginTop",
    "marginBottom",
    "indentAfterDisplay",
    "keepWithLeadIn",
    "snapToGrid",
    "snapTopToGrid",
    "equationNumbering",
    "macros",
    "output",
    "altText",
    "speech",
]);

pub(crate) const FOOTNOTES_KEYS: Names = Names::new(&[
    "placement",
    "numbering",
    "numberFormat",
    "symbols",
    "markerPosition",
    "markerSize",
    "markerTemplate",
    "noteNumberPosition",
    "chapterEndAlign",
    "fontSize",
    "lineHeight",
    "color",
    "textAlign",
    "wordBreak",
    "hangingIndent",
    "firstLineIndent",
    "numberGap",
    "spaceBetween",
    "spaceAbove",
    "spaceBelowRule",
    "separator",
]);

pub(crate) const LINKS_KEYS: Names =
    Names::new(&["print", "show", "urlDisplay", "repeat", "visibleUrls", "qr", "style"]);

pub(crate) const TABLE_STYLE_KEYS: Names = Names::new(&[
    "bodyFontFamily",
    "figureStyle",
    "bodyFontSize",
    "bodyColor",
    "headerFontFamily",
    "headerFontSize",
    "headerColor",
    "headerBold",
    "headerItalic",
    "headerLetterSpacing",
    "headerTextTransform",
    "headerBackgroundEnabled",
    "headerBackground",
    "bodyBackgroundEnabled",
    "bodyBackground",
    "bodyAlternateBackgroundEnabled",
    "bodyAlternateBackground",
    "borders",
    "borderColor",
    "borderWidth",
    "cellPadding",
    "rules",
    "borderRadius",
    "heavyRuleWidth",
    "lightRuleWidth",
    "spanRuleWidth",
    "spanRules",
    "spanRuleTrim",
    "groupRules",
    "continuedFootRule",
    "overflow",
    "splitInline",
    "continuedSuffix",
    "continuesMarkerEnabled",
    "continuesMarker",
    "hyphenation",
]);

pub(crate) const CAPTION_STYLE_KEYS: Names = Names::new(&[
    "fontFamily",
    "figureStyle",
    "fontSize",
    "color",
    "align",
    "hyphenation",
    "lineHeight",
    "gap",
    "labelBold",
    "labelItalic",
    "labelColor",
    "descriptionItalic",
    "position",
    "backgroundEnabled",
    "background",
    "padding",
    "note",
    "labelNumberGap",
    "labelSeparator",
    "labelLine",
    "labelAlign",
]);

pub(crate) const LAYER_KEYS: Names =
    Names::new(&["font", "node", "edge", "group", "note", "spacing", "textColor", "background", "palette"]);

pub(crate) const DIAGRAMS_KEYS: Names = Names::layer(&[
    "enabled",
    "inputs",
    "theme",
    "resourceType",
    "fit",
    "minScale",
    "align",
    "classes",
    "types",
    "sourceStyles",
    "print",
    "stepReveal",
]);

pub(crate) const DIAGRAM_THEME_KEYS: Names =
    Names::layer(&["id", "name", "extends", "sketch", "grid", "classes", "types", "sourceStyles"]);

pub(crate) const DIAGRAM_FONT_KEYS: Names =
    Names::new(&["family", "size", "labelSize", "titleSize", "weight", "titleWeight"]);

pub(crate) const DIAGRAM_NODE_KEYS: Names = Names::new(&[
    "fill",
    "stroke",
    "strokeWidth",
    "radius",
    "paddingX",
    "paddingY",
    "maxWidth",
    "textColor",
    "shadow",
    "dash",
]);

pub(crate) const DIAGRAM_EDGE_KEYS: Names =
    Names::new(&["color", "width", "routing", "cornerRadius", "arrowHead", "capSize", "labelBackground", "textColor"]);

pub(crate) const DIAGRAM_GROUP_KEYS: Names =
    Names::new(&["fill", "stroke", "strokeWidth", "textColor", "padding", "radius", "dash", "titleAlign"]);

pub(crate) const DIAGRAM_NOTE_KEYS: Names = Names::new(&["fill", "stroke", "textColor"]);

pub(crate) const DIAGRAM_SPACING_KEYS: Names = Names::new(&["node", "rank"]);

pub(crate) const DIAGRAM_PRINT_KEYS: Names = Names::new(&["minStrokeWidth", "minTextSize", "thickenStrokes"]);

pub(crate) const DIAGRAM_GRID_KEYS: Names = Names::new(&["color", "step"]);

pub(crate) const DIAGRAM_CLASS_KEYS: Names = Names::new(&["id", "name", "node", "edge"]);

pub(crate) const DIAGRAM_CLASS_NODE_KEYS: Names =
    Names::new(&["fill", "stroke", "strokeWidth", "textColor", "dash", "fontWeight"]);

pub(crate) const DIAGRAM_CLASS_EDGE_KEYS: Names = Names::new(&["color", "width", "dash"]);

pub(crate) const DIAGRAM_TYPE_KEYS: Names = Names::new(&[
    "flowchart",
    "sequence",
    "state",
    "class",
    "er",
    "pie",
    "xychart",
    "quadrant",
    "gantt",
    "timeline",
    "mindmap",
    "gitgraph",
    "journey",
]);

pub(crate) const TOP_LEVEL_HINTS: &[(&str, &str)] = &[
    ("code", "codeStyle"),
    ("codeBlocks", "codeStyle"),
    ("table", "tableStyle"),
    ("tables", "tableStyle"),
    ("caption", "captionStyle"),
    ("captions", "captionStyle"),
    ("diagram", "diagrams"),
    ("mermaid", "diagrams"),
    ("footnote", "footnotes"),
    ("font", "customFonts"),
    ("fonts", "customFonts"),
    ("heading", "headings"),
    ("body", "bodyText"),
    ("text", "bodyText"),
    ("palette", "colorPalette"),
    ("colors", "colorPalette"),
    ("link", "links"),
    ("callouts", "calloutStyles"),
];

pub(crate) const LAYER_HINTS: &[(&str, &str)] = &[
    ("fontFamily", "font.family"),
    ("fontSize", "font.size"),
    ("fontWeight", "font.weight"),
    ("labelSize", "font.labelSize"),
    ("titleSize", "font.titleSize"),
    ("strokeWidth", "node.strokeWidth"),
    ("stroke", "node.stroke"),
    ("fill", "node.fill"),
    ("radius", "node.radius"),
    ("borderRadius", "node.radius"),
    ("edgeColor", "edge.color"),
    ("lineColor", "edge.color"),
    ("edgeWidth", "edge.width"),
    ("lineWidth", "edge.width"),
    ("routing", "edge.routing"),
    ("nodeSpacing", "spacing.node"),
    ("rankSpacing", "spacing.rank"),
    ("color", "textColor"),
];

pub(crate) const CLASS_HINTS: &[(&str, &str)] = &[
    ("fill", "node.fill"),
    ("stroke", "node.stroke"),
    ("strokeWidth", "node.strokeWidth"),
    ("color", "node.textColor"),
    ("textColor", "node.textColor"),
    ("fontWeight", "node.fontWeight"),
    ("dash", "node.dash"),
    ("edgeColor", "edge.color"),
    ("lineColor", "edge.color"),
];
