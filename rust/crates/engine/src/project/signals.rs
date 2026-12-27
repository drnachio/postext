//! Content-sensitive compatibility rules for older configuration stamps.
//! These are pre-parser predicates. A legacy pin can change the parser itself.
//! Each one reads the raw Markdown as bundle/configVersion/contentChecks.ts does.
use super::Chapter;
use unicode_properties::{GeneralCategoryGroup, UnicodeGeneralCategory};

mod checks;
use checks::*;

#[derive(Default)]
pub(super) struct Signals {
    pub math: bool,
    pub embedded: bool,
    pub boxes: bool,
    pub boxed: bool,
    pub headings: bool,
    pub heading_marks: bool,
    pub colon: bool,
    pub dashes: bool,
    pub paragraphs: bool,
    pub compounds: bool,
    /// A poem that names no layout and has no divider.
    pub plain_verse: bool,
    /// A poem of `layout=lines`, and one of no layout or `auto` with no divider.
    pub line_verse: bool,
    pub auto_verse: bool,
    pub forced: bool,
    pub code: bool,
    pub titles: bool,
    pub circled: bool,
    pub cjk: bool,
    pub columns: bool,
    pub floats: bool,
    pub off_grid: bool,
    pub index: bool,
    pub notes: bool,
    pub refs: bool,
    pub comics: bool,
    pub tasks: bool,
    pub marks: bool,
    pub scores: bool,
    pub gfm: bool,
    /// A diagram in any language, and one in a language later than Mermaid.
    pub diagrams: bool,
    pub diagram_input: bool,
    pub fpage: bool,
    pub mathml: bool,
    pub spaces: bool,
}

/// The blocks of the CJK scripts and their punctuation, as `hasCJK` has them.
pub(super) fn cjk(ch: char) -> bool {
    matches!(ch as u32,
        0x1100..=0x11ff | 0x2e80..=0x2fdf | 0x2ff0..=0x3370 | 0x337b..=0x337f | 0x33e0..=0x33fe | 0x3400..=0x4dbf
        | 0x4e00..=0x9fff | 0xa960..=0xa97f | 0xac00..=0xd7ff | 0xf900..=0xfaff | 0xfe10..=0xfe1f | 0xfe30..=0xfe6f
        | 0xff00..=0xffef | 0x16fe0..=0x16fff | 0x1b000..=0x1b16f | 0x1f200..=0x1f2ff | 0x20000..=0x3ffff)
}

impl Signals {
    pub fn read(chapters: &[Chapter], version: u64) -> Self {
        let mut signals = Self::default();
        for ch in chapters {
            signals.chapter(&ch.source.text(), version);
        }
        signals
    }

    fn chapter(&mut self, text: &str, version: u64) {
        self.spaces |= space_break(text);
        self.code |= text.split('\n').any(code_fence);
        for word in fence_words(text) {
            self.scores |= matches!(&*word, "abc" | "musicxml" | "mei" | "humdrum" | "kern");
            let input = matches!(&*word, "dot" | "graphviz" | "d2" | "plantuml" | "puml");
            self.diagrams |= input || word == "mermaid";
            self.diagram_input |= input;
        }
        if version < 27 {
            self.mathml |= crate::markup::mathml::found(text);
        }
        if version < 26 {
            self.fpage |= lines(text)
                .any(|l| trim_start(l).strip_prefix("fpage").is_some_and(|s| trim_start(s).starts_with(':')));
            self.boxes |= lines(text).any(|l| container(l, "callout"));
        }
        if version < 23 {
            self.gfm |= gfm(text);
        }
        if version < 18 {
            self.marks |= text.contains(":mark[");
        }
        if version < 13 {
            self.tasks |= lines(text).any(task);
        }
        if version < 12 {
            self.early(text);
        }
    }

    fn early(&mut self, text: &str) {
        self.math |= text.contains('$');
        self.notes |= text.contains(":warichu[");
        self.titles |= text.contains(['《', '〈', '︽', '︿']) || text.contains(":book[");
        self.circled |= text.contains(|c| matches!(c, '\u{2460}'..='\u{24ff}'|'\u{2776}'..='\u{2793}'));
        self.cjk |= text.contains(cjk);
        let cited = [":ref{", "\\ref{", "\\eqref{"].iter().any(|s| text.contains(s));
        self.refs |= cited
            || text
                .match_indices('@')
                .any(|(i, _)| !text[..i].ends_with(word) && text[i + 1..].starts_with(|c| c == '_' || word(c)));
        self.dashes |= closed_dash(text);
        self.compounds |=
            text.match_indices('-').any(|(i, _)| text[..i].ends_with(letter) && text[i + 1..].starts_with(letter));
        let embedded = lines(text).any(embed);
        self.embedded |= embedded;
        self.boxed |= embedded && embedded_in_box(text);
        self.floats |= embedded
            || cited
            || follows(text, ":ref", |s| s.starts_with(['[', '{']))
            || follows(text, "placement", |s| s.starts_with('='));
        self.off_grid |= text.contains("[@") || lines(text).any(off_grid);
        self.columns |= lines(text).any(|l| container(l, "columns"));
        self.paragraphs |= lines(text).any(|l| container(l, "paragraphs"));
        self.index |= lines(text).any(|l| container(l, "index"));
        self.comics |= lines(text).any(|l| {
            let name = l.trim_start_matches([' ', '\t']).strip_prefix(":::");
            let rest = name.and_then(|s| s.strip_prefix("page").or_else(|| s.strip_prefix("strip")));
            rest.is_some_and(|s| s.is_empty() || s.starts_with(|c| c == '{' || space(c)))
        });
        for title in lines(text).filter_map(heading) {
            self.headings = true;
            self.heading_marks |=
                title.contains(['*', '_', '^', '~']) || title.contains(":smallcaps[") || title.contains("](");
        }
        self.colon |= colon_list(text);
        self.forced |= forced_break(text);
        poems(text, |layout, plain| {
            self.plain_verse |= plain && layout.is_none();
            self.line_verse |= layout == Some("lines");
            self.auto_verse |= plain && matches!(layout.unwrap_or(""), "" | "auto");
        });
    }
}

fn letter(c: char) -> bool {
    c.general_category_group() == GeneralCategoryGroup::Letter
}

fn word(c: char) -> bool {
    matches!(c.general_category_group(), GeneralCategoryGroup::Letter | GeneralCategoryGroup::Number)
}
