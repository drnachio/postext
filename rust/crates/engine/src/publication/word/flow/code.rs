//! Listings. One that only shows its lines is a paragraph. When its fence
//! asks for a title, numbers, highlighted lines or callouts, every line is
//! a paragraph, so that nobody copies the numbers with the code.
use super::{
    super::{inline::text_run, objects::badge},
    Block, Fragment, Result, SourceRange, Story, Writer,
};
use crate::utf16::Utf16 as _;
use crate::{
    Color,
    paragraph::listing::{self, SourceRow},
    style::dim,
};
use std::fmt::Write;

fn ink(settings: &serde_json::Value, default: &str) -> String {
    let c = Color::read(settings, Color::from_hex(default).unwrap_or(Color::BLACK));
    hex(c)
}

fn hex(c: Color) -> String {
    format!("{:02X}{:02X}{:02X}", c.r, c.g, c.b)
}

impl Writer<'_> {
    /// Some lines of a listing, from a UTF-16 position of its text, in the
    /// colours of their syntax.
    fn code_lines(
        &mut self,
        s: &mut Story<'_>,
        (r, b): (SourceRange, &Block),
        rows: &[SourceRow<'_>],
        first: usize,
        role: &str,
    ) -> Result<String> {
        let source = &s.source.document.chapter(r.chapter).unwrap().source;
        let own = self.styles.code.text.color;
        let mut f = Fragment::default();
        let mut runs = String::new();
        let mut at = first;
        for (i, row) in rows.iter().enumerate() {
            let line_end = if i + 1 < rows.len() { "\n" } else { "" };
            for (text, color) in row.runs.iter().map(|(t, c, ..)| (*t, *c)).chain([(line_end, own)]) {
                let props = if color == own || self.plain {
                    String::new()
                } else {
                    format!(r#"<w:color w:val="{}"/>"#, hex(color))
                };
                text_run(&mut runs, text, &props)?;
                f.text.push_str(text);
                for _ in text.encode_utf16() {
                    f.unit(b.text.original(at).map(|n| r.start.utf16 + n));
                    at += 1;
                }
            }
        }
        let to = |at: usize| source.at_utf16(r.start.utf16 + b.text.original(at).unwrap_or_default());
        let range = SourceRange { chapter: r.chapter, start: to(first)?, end: to(at)? };
        let (mut xml, close) = self.review.delimit(f, s.origin(range, role, false), None)?;
        xml.push_str(&runs);
        xml.push_str(&close);
        Ok(xml)
    }

    /// The title that the fence gives, where it stands in the source.
    fn code_title(&mut self, s: &mut Story<'_>, r: SourceRange, title: &str) -> Result<String> {
        let source = &s.source.document.chapter(r.chapter).unwrap().source;
        let raw = source.slice(r.bytes())?;
        let role = "attr:code:title";
        let Some(at) = raw.lines().next().and_then(|line| line.find(title)) else {
            return self.generated_field(s, title, "code:title");
        };
        let at = r.start.utf8 + at;
        let range =
            SourceRange { chapter: r.chapter, start: source.at_byte(at)?, end: source.at_byte(at + title.len())? };
        self.mapped_run(s, range, title, role, &Default::default())
    }

    pub(super) fn listing(
        &mut self,
        s: &mut Story<'_>,
        (r, b): (SourceRange, &Block),
        language: &str,
        anchors: &[String],
    ) -> Result<()> {
        let styles = self.styles.clone();
        let rows = listing::rows(b, &styles);
        let role = if language.is_empty() { "code".to_owned() } else { format!("code:{language}") };
        let title = b.attrs.get("title").map_or("", |t| t.trim());
        let asks = |row: &SourceRow<'_>| row.number.is_some() || row.highlight || !row.callouts.is_empty();
        if title.is_empty() && !rows.iter().any(asks) {
            self.body.push_str(r#"<w:p><w:pPr><w:pStyle w:val="PostextCode"/></w:pPr>"#);
            self.marks_of(anchors)?;
            let runs = self.code_lines(s, (r, b), &rows, 0, &role)?;
            self.body.push_str(&runs);
            self.body.push_str("</w:p>");
            return Ok(());
        }
        self.control("ptx:code", None)?;
        let mut anchors = anchors;
        if !title.is_empty() {
            let title_style = "PostextCodetitle";
            let look = (r#"<w:keepNext/><w:spacing w:after="0"/>"#, "<w:b/><w:bCs/>");
            self.own_style(title_style, "Postext Code title", "PostextCode", look)?;
            write!(self.body, r#"<w:p><w:pPr><w:pStyle w:val="{title_style}"/></w:pPr>"#)?;
            self.marks_of(std::mem::take(&mut anchors))?;
            let runs = self.code_title(s, r, title)?;
            self.body.push_str(&runs);
            self.body.push_str("</w:p>");
        }
        let cfg = &styles.settings["codeStyle"];
        let em = styles.code.text.size;
        let digits = rows.iter().filter_map(|row| row.number).map(|n| n.to_string().len()).max().unwrap_or_default();
        // The figures of a code face are about 0.6 em wide. A long line goes
        // on under the code, not under its number.
        let gap = dim(&cfg["lineNumberGap"], styles.page.dpi, em, em).max(em / 2.);
        let hang = if digits > 0 { super::twips(digits as f64 * 0.65 * em + gap, styles.page.dpi) } else { 0 };
        let pale = ink(&cfg["lineNumberColor"], "#666666");
        let pale = if self.plain { String::new() } else { format!(r#"<w:color w:val="{pale}"/>"#) };
        let mut at = 0;
        for (i, row) in rows.iter().enumerate() {
            s.cancel.check()?;
            self.body.push_str(r#"<w:p><w:pPr><w:pStyle w:val="PostextCode"/>"#);
            let last = i + 1 == rows.len();
            if !last && rows.len() <= 12 {
                self.body.push_str("<w:keepNext/>");
            }
            if row.highlight {
                let fill = ink(&cfg["highlightBackground"], "#fff4c2");
                write!(self.body, r#"<w:shd w:val="clear" w:color="auto" w:fill="{fill}"/>"#)?;
            }
            let opens = i == 0 && title.is_empty();
            if !opens || !last {
                self.body.push_str("<w:spacing");
                self.body.push_str(if opens { "" } else { r#" w:before="0""# });
                self.body.push_str(if last { "" } else { r#" w:after="0""# });
                self.body.push_str("/>");
            }
            if hang > 0 {
                write!(self.body, r#"<w:ind w:left="{hang}" w:hanging="{hang}"/>"#)?;
            }
            self.body.push_str("</w:pPr>");
            self.marks_of(std::mem::take(&mut anchors))?;
            if let Some(n) = row.number {
                let number = self.generated_ink(s, &format!("{n:>digits$}\t"), "code:number", &pale)?;
                self.body.push_str(&number);
            }
            let units = row.runs.iter().map(|run| run.0.utf16_len()).sum::<usize>();
            if units > 0 {
                let words = self.code_lines(s, (r, b), std::slice::from_ref(row), at, &role)?;
                self.body.push_str(&words);
            }
            at += units + 1;
            let look = &styles.body.callout_numbers;
            for (k, n) in row.callouts.iter().enumerate() {
                let gap = self.generated_ink(s, if k == 0 { "  " } else { " " }, "code:callout", "")?;
                self.body.push_str(&gap);
                let (text, props) = badge(look, look.glyph, &n.to_string());
                let mark = self.generated_ink(s, &text, "code:callout", if self.plain { "" } else { &props })?;
                self.body.push_str(&mark);
            }
            self.body.push_str("</w:p>");
        }
        self.body.push_str("</w:sdtContent></w:sdt>");
        Ok(())
    }

    fn marks_of(&mut self, anchors: &[String]) -> Result<()> {
        for name in anchors {
            self.review.anchor(name, &mut self.body)?;
        }
        Ok(())
    }
}
