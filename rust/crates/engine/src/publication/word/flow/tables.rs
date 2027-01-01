//! Editable Word tables. Each cell has its own UTF-16 address space and
//! each continuation points to the original cell in the resource model.
mod styles;
mod widths;

use super::super::{Xml, columns, furniture::hex};
use super::{Result, Story, Writer, figures::range, twips};
use crate::{BlockId, Error, Parser, Resource, style::dim};
use serde_json::{Value, json};
use std::fmt::Write;
use styles::Style;

fn index(v: &Value, default: usize) -> usize {
    v.as_u64().and_then(|n| usize::try_from(n).ok()).unwrap_or(default)
}

/// The order of the columns. It goes before the width in the schema.
pub(super) fn order(rtl: bool) -> &'static str {
    if rtl { "<w:bidiVisual/>" } else { "" }
}

/// What stands before a cell in a row of Markdown.
fn bar(c: char) -> bool {
    matches!(c, '|' | '\n')
}

impl Writer<'_> {
    /// Whether every cell of a table in the text can be found there. One
    /// that cannot is kept as it is written.
    pub(super) fn cells_written(&self, s: &Story<'_>, id: BlockId, res: &Resource) -> Result<bool> {
        let mut from = 0;
        if s.source.chapters[id.chapter].block(id.index).is_some_and(crate::Block::has_table_gaps)
            && s.exercises().is_some_and(|all| all.at(id).is_some())
        {
            return Ok(true);
        }
        let rows = res.metadata()["table"]["model"]["rows"].as_array();
        for cell in rows.into_iter().flatten().filter_map(Value::as_array).flatten() {
            let raw = cell["content"].as_str().unwrap_or("");
            if !raw.is_empty() && self.written(s, id, raw, &mut from, bar)?.is_none() {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub(super) fn flow_table(&mut self, s: &mut Story<'_>, id: BlockId, res: &Resource, above: bool) -> Result<()> {
        let doc = s.source.document;
        let spec = res.metadata();
        let table = &spec["table"];
        let styles = self.styles.clone();
        let mut questions = if s.local
            && let Some(all) = s.exercises()
        {
            crate::exercises::print::Questions::table(all, id, &s.source.chapters[id.chapter], &styles, true)?
        } else {
            None
        };
        let model = questions.as_ref().map_or(&table["model"], |q| &q.model["table"]["model"]);
        let rows = model["rows"].as_array().ok_or_else(|| Error::Layout("table has no rows".into()))?;
        let cols = rows.iter().filter_map(Value::as_array).map(Vec::len).max().unwrap_or(0);
        if rows.is_empty() || cols == 0 {
            self.warnings.push(crate::Diagnostic::warning("docxEmptyTable", format!("empty table {}", res.id())));
            return Ok(());
        }
        if cols > 1024 || rows.len().saturating_mul(cols) > 1_000_000 {
            return Err(Error::Limit("table cells"));
        }
        let headers = index(&model["headerRowCount"], 0).min(rows.len());
        let style = self.table_style(table["styleId"].as_str())?;
        let dpi = style.dpi;
        let sheet = self.sheet(s);
        let page = &sheet.page;
        let span = res.placement_in(doc).spans_page(columns::crossed(page), true);
        let full = page.content_area(0).width;
        let width = if self.plain {
            160. * dpi / 25.4
        } else if span {
            full
        } else {
            page.frames(0, false).first().map_or(full, |r| r.width)
        };
        let width_tw = twips(width, dpi);
        let width_tw = s.inner().map_or(width_tw, |w| width_tw.min(w)).max(cols as i64 * 20);
        let width = width_tw as f64 * dpi / 1440.;
        let fractions = widths::fractions(model, rows, cols, headers, width, &style);
        let pct: Vec<_> = fractions.iter().map(|x| (5000. * x).round().max(1.) as usize).collect();
        let pad = twips(style.padding, dpi);
        let keep_caption = (!above && spec["caption"].as_str().is_some_and(|s| !s.is_empty()))
            || spec["note"].as_str().is_some_and(|s| !s.is_empty());
        write!(
            self.body,
            r#"<w:tbl><w:tblPr>{}<w:tblW w:w="5000" w:type="pct"/><w:jc w:val="center"/><w:tblBorders>{}</w:tblBorders><w:tblLayout w:type="autofit"/><w:tblCellMar>"#,
            order(self.styles.body.rtl),
            style.rules()
        )?;
        for edge in ["top", "left", "bottom", "right"] {
            write!(self.body, r#"<w:{edge} w:w="{pad}" w:type="dxa"/>"#)?;
        }
        self.body.push_str(r#"</w:tblCellMar><w:tblLook w:val="0000" w:firstRow="0" w:lastRow="0" w:firstColumn="0" w:lastColumn="0" w:noHBand="1" w:noVBand="1"/></w:tblPr><w:tblGrid>"#);
        for f in fractions {
            write!(self.body, r#"<w:gridCol w:w="{}"/>"#, (f * width_tw as f64).round().max(1.) as i64)?;
        }
        self.body.push_str("</w:tblGrid>");
        let mut from = 0;
        for (r, row) in rows.iter().enumerate() {
            s.cancel.check()?;
            self.body.push_str("<w:tr><w:trPr><w:cantSplit/>");
            if r < headers {
                self.body.push_str("<w:tblHeader/>");
            }
            self.body.push_str("</w:trPr>");
            let last_header = r + 1 == headers && headers < rows.len();
            let keep = if r + 1 == rows.len() { keep_caption } else { rows.len() <= 12 };
            let visible: Vec<_> = row.as_array().into_iter().flatten().filter(|c| c["hiddenBy"].is_null()).collect();
            let group = r > headers
                && !visible.is_empty()
                && ((visible.len() == 1 && cols > 1 && index(&visible[0]["colSpan"], 1) >= cols)
                    || visible.iter().all(|c| c["isHeader"] == true));
            let mut c = 0;
            while c < cols {
                let cell = &row[c];
                let hidden = &cell["hiddenBy"];
                let start = index(&hidden["row"], r);
                let first = index(&hidden["col"], c);
                let continuing = hidden.is_object() && start < r && first < cols;
                let primary = if continuing { &rows[start][first] } else { cell };
                let span = index(&primary["colSpan"], 1).clamp(1, cols - c);
                let length = index(&primary["rowSpan"], 1).clamp(1, rows.len() - start.min(r));
                let cell_width = pct[c..c + span].iter().sum::<usize>();
                let header = primary["isHeader"].as_bool().unwrap_or(start < headers);
                write!(self.body, r#"<w:tc><w:tcPr><w:tcW w:w="{cell_width}" w:type="pct"/>"#)?;
                if span > 1 {
                    write!(self.body, r#"<w:gridSpan w:val="{span}"/>"#)?;
                }
                if continuing {
                    self.body.push_str("<w:vMerge/>");
                } else if length > 1 {
                    self.body.push_str(r#"<w:vMerge w:val="restart"/>"#);
                }
                let span_rule = start < headers && span > 1 && r + 1 == start.saturating_add(length) && r + 1 < headers;
                self.body.push_str(&style.cell_rules(group, last_header, span_rule));
                if let Some(fill) = style.fill(primary, start, headers, header) {
                    write!(self.body, r#"<w:shd w:val="clear" w:color="auto" w:fill="{fill}"/>"#)?;
                }
                if let Some(va) = match primary["verticalAlign"].as_str() {
                    Some("top") => Some("top"),
                    Some("middle") => Some("center"),
                    Some("bottom") => Some("bottom"),
                    _ => None,
                } {
                    write!(self.body, r#"<w:vAlign w:val="{va}"/>"#)?;
                }
                self.body.push_str("</w:tcPr>");
                let raw = if continuing { "" } else { cell["content"].as_str().unwrap_or("") };
                let align = match primary["align"].as_str() {
                    Some("right" | "end") => "right",
                    Some("center") => "center",
                    _ => "left",
                };
                let picture = if continuing {
                    String::new()
                } else {
                    self.cell_picture(doc, cell, width * cell_width as f64 / 5000. - 2. * style.padding)?
                };
                let tall = raw.contains('$') || (!continuing && cell["image"].is_object());
                let mut runs = String::new();
                if !raw.is_empty() {
                    let own = if s.local { self.written(s, id, raw, &mut from, bar)? } else { None };
                    s.in_resource = false;
                    if let Some(q) = questions.as_mut().filter(|_| own.is_none() || raw.contains("[[")) {
                        runs = self.exercise_cell(s, id, q, raw, own)?;
                    } else {
                        let text = Parser::cell(raw, doc.config());
                        let extent = own.unwrap_or(range(s.chapter, raw));
                        let (content, log) = self.runs_of(s, id, extent, raw, &text, false)?;
                        let target = json!({"kind":"resource","resourceId":res.id(),"field":"cell","row":r,"col":c});
                        let target = own.is_none().then_some(target);
                        let (open, close) = self.review.delimit(log, s.origin(extent, "cell", false), target)?;
                        write!(runs, "{open}{content}{close}")?;
                    }
                    s.in_resource = true;
                }
                let paragraph = |xml: &mut String, content: &str, next: bool, before: bool| -> Result<()> {
                    write!(xml, r#"<w:p><w:pPr><w:pStyle w:val="{}"/>"#, style.ids[header as usize])?;
                    if next {
                        xml.push_str("<w:keepNext/>");
                    }
                    if tall || before {
                        xml.push_str("<w:spacing");
                        if before {
                            write!(xml, r#" w:before="{pad}""#)?;
                        }
                        if tall {
                            write!(xml, r#" w:line="{}" w:lineRule="atLeast""#, style.pitch[header as usize])?;
                        }
                        xml.push_str("/>");
                    }
                    write!(xml, r#"<w:jc w:val="{align}"/></w:pPr>{content}</w:p>"#)?;
                    Ok(())
                };
                if !picture.is_empty() && !runs.is_empty() {
                    paragraph(&mut self.body, &picture, false, false)?;
                    paragraph(&mut self.body, &runs, keep, true)?;
                } else {
                    paragraph(&mut self.body, if picture.is_empty() { &runs } else { &picture }, keep, false)?;
                }
                self.body.push_str("</w:tc>");
                c += span;
            }
            self.body.push_str("</w:tr>");
        }
        self.body.push_str("</w:tbl>");
        Ok(())
    }
}
