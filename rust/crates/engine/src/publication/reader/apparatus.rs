//! Rules of the notes and of the lists that the book writes itself, from the
//! type they have in print. Only those in use are written.
use super::{
    Book,
    css::{lettering, ratio},
    text::{align, emphasis, hyphens, legible},
};
use crate::{
    Color, ParagraphStyle, Result, Styles,
    layout::{IndexLook, bibliography_look, definition_look, glossary_look},
    vdt::{GeneratedKind, Role},
};
use std::fmt::Write;

#[derive(Default)]
pub(super) struct Apparatus {
    notes: bool,
    contents: bool,
    glossary: bool,
    definitions: bool,
    bibliography: bool,
    /// Width in characters of the widest label of the bibliography.
    label: usize,
    /// Deepest level of the index, one for a main entry.
    index: usize,
}

/// How a paragraph differs from the text of the book.
fn face(out: &mut String, p: &ParagraphStyle, styles: &Styles) -> Result<()> {
    let (t, body) = (&p.text, &styles.body.text);
    lettering(out, t, body, &styles.settings["symbolFont"])?;
    let leading = ratio(t.leading / t.size);
    if leading.0 != ratio(body.leading / body.size).0 {
        write!(out, "line-height:{leading};")?;
    }
    if t.color != body.color {
        write!(out, "color:{};", legible(styles, t.color).css_hex())?;
    }
    Ok(())
}

/// Turned lines hang past the first one.
fn hang(out: &mut String, px: f64, em: f64) -> Result<()> {
    let hang = ratio(px / em);
    Ok(write!(out, "padding-inline-start:{hang}em;text-indent:{}em;", ratio(-px / em))?)
}

impl Apparatus {
    pub fn record(&mut self, book: &Book<'_>, i: usize) {
        let read = &book.items[i].read;
        self.notes |= matches!(read.first.role, Role::Note(_));
        let Some(g) = read.first.generated.as_deref() else { return };
        match &g.kind {
            GeneratedKind::Contents(_) => self.contents = true,
            GeneratedKind::Glossary(_) => self.glossary = true,
            GeneratedKind::Definition(_) => self.definitions = true,
            GeneratedKind::BibliographyHeading => self.bibliography = true,
            GeneratedKind::BibliographyEntry(_) => {
                self.bibliography = true;
                let mut label = 0;
                for (span, text) in g.text.runs() {
                    if matches!(&span.role, crate::Inline::Mark(name) if &**name == "label-gap") {
                        self.label = self.label.max(label);
                        break;
                    }
                    if !matches!(&span.role, crate::Inline::Mark(name) if &**name == "label-lead") {
                        label += text.chars().count();
                    }
                }
            }
            GeneratedKind::Index(entry) => {
                let deepest = entry.terms.iter().map(|t| t.level + 1).max();
                self.index = self.index.max(deepest.unwrap_or(1));
            }
            _ => (),
        }
    }

    pub fn css(&self, out: &mut String, book: &Book<'_>) -> Result<()> {
        let styles = book.view.styles();
        let config = book.view.document().config();
        if self.notes {
            self.footnotes(out, styles)?;
        }
        if self.contents {
            out.push_str(include_str!("contents.css"));
        }
        if self.bibliography {
            self.works(out, styles)?;
        }
        if self.glossary {
            glossary(out, styles, config["glossary"]["paragraphStyle"].as_str().filter(|s| !s.is_empty()))?;
        }
        if self.definitions {
            definitions(out, styles, &definition_look(styles, &config["glossary"]["margin"]))?;
        }
        if self.index > 0 {
            self.entries(out, styles, &IndexLook::new(&config["index"], styles, &styles.body)?)?;
        }
        Ok(())
    }

    fn footnotes(&self, out: &mut String, styles: &Styles) -> Result<()> {
        let p = &*styles.note;
        let em = p.text.size;
        out.push_str(".footnote{");
        face(out, p, styles)?;
        writeln!(out, "text-align:{};margin-block-end:{}em}}", align(p.align), ratio(p.after / em))?;
        out.push_str(".chapter .footnote p{margin:0;");
        hang(out, p.indent, em)?;
        if p.first_indent != 0. {
            write!(out, "text-indent:{}em;", ratio((p.first_indent - p.indent) / em))?;
        }
        out.push_str("}\n:not(.footnote)+.footnote{margin-block-start:2em;border-block-start:1px solid;");
        out.push_str("padding-block-start:.5em}\na[role=doc-backlink]{text-decoration:none}\n");
        emphasis(out, ".footnote ", p, Some(&styles.body), |c| legible(styles, c))
    }

    fn works(&self, out: &mut String, styles: &Styles) -> Result<()> {
        let p = bibliography_look(styles, self.label)?;
        let em = p.text.size;
        out.push_str("p.pt-bib,p.pt-bib-title{");
        face(out, &p, styles)?;
        out.push_str("text-align:start;");
        hyphens(out, p.hyphenate);
        writeln!(out, "margin-block-start:{}em;margin-block-end:{}em}}", ratio(p.before / em), ratio(p.after / em))?;
        out.push_str("p.pt-bib-title{text-indent:0;padding-inline-start:0;margin-block-start:1em;break-after:avoid}\n");
        out.push_str("p.pt-bib{overflow-wrap:anywhere;");
        hang(out, p.indent, em)?;
        out.push_str("}\np.pt-bib+p.pt-bib,p.pt-bib-title+p.pt-bib{margin-block-start:0}\n");
        Ok(())
    }

    fn entries(&self, out: &mut String, styles: &Styles, look: &IndexLook) -> Result<()> {
        let body = &styles.body;
        let head = &look.head;
        out.push_str("p.pt-index-group{");
        face(out, head, styles)?;
        out.push_str("text-indent:0;padding-inline-start:0;text-align:start;break-after:avoid;");
        writeln!(out, "margin-block:{}em 0}}", ratio(look.before.0 / head.text.size))?;
        writeln!(out, ".pt-index-group strong{{color:inherit;font-weight:{}}}", head.text.bold_weight)?;
        let (p, em) = (&look.style, look.style.text.size);
        out.push_str("p.pt-index-entry{");
        face(out, p, styles)?;
        hang(out, look.turnover, em)?;
        out.push_str("text-align:start;");
        if body.hyphenate {
            hyphens(out, false);
        }
        writeln!(out, "margin-block:{}em 0}}", ratio(look.before.1 / em))?;
        for level in 1..self.index {
            let step = ratio(level as f64 * look.indent / em);
            writeln!(out, "p.pt-index-l{level}{{margin-inline-start:{step}em;margin-block-start:0}}")?;
        }
        emphasis(out, ".pt-index-entry ", p, Some(body), |c| legible(styles, c))
    }
}

fn glossary(out: &mut String, styles: &Styles, named: Option<&str>) -> Result<()> {
    let own = glossary_look(styles, named)?;
    let p = own.as_deref().unwrap_or(&styles.body);
    let em = p.text.size;
    out.push_str(".pt-gls{");
    face(out, p, styles)?;
    write!(out, "margin:{}em 0;text-align:{};", ratio(p.before / em), align(p.align))?;
    if p.hyphenate != styles.body.hyphenate {
        hyphens(out, p.hyphenate);
    }
    out.push_str("}\n.pt-gls>div{");
    hang(out, p.indent, em)?;
    if p.first_indent != 0. {
        write!(out, "text-indent:{}em;", ratio((p.first_indent - p.indent) / em))?;
    }
    writeln!(out, "margin-block-end:{}em}}\n.pt-gls dt,.pt-gls dd{{display:inline;margin:0}}", ratio(p.between / em))?;
    emphasis(out, ".pt-gls ", p, Some(&styles.body), |c| legible(styles, c))
}

/// Beside the text in print, below its paragraph on a screen.
fn definitions(out: &mut String, styles: &Styles, p: &ParagraphStyle) -> Result<()> {
    let ink = |c: Color| legible(styles, c);
    out.push_str(".pt-margin-gloss{margin:.45em 0 .85em;padding-inline-start:.75em;border-inline-start:2px solid ");
    write!(out, "{};", ink(p.text.bold_color).css_hex())?;
    face(out, p, styles)?;
    write!(out, "text-align:{};", align(p.align))?;
    if p.hyphenate != styles.body.hyphenate {
        hyphens(out, p.hyphenate);
    }
    out.push_str("}\n.chapter .pt-margin-gloss p{margin:0;padding:0;text-indent:0}\n");
    emphasis(out, ".pt-margin-gloss ", p, Some(&styles.body), ink)
}
