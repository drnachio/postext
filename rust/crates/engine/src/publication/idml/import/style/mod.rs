//! Map inherited typography to reusable project styles.
mod list;
mod paragraph;
use super::super::format::ListKind;
use super::{
    CancellationToken, Finding, Map, Plan, Reporter, Result, Serialize,
    Severity::*,
    Value, checkpoint,
    editions::{Ids, slug},
    json,
    looks::{Look, Looks, Role},
    palette::{Palette, black},
    setup::rounded,
};
use indexmap::IndexMap;
use std::cmp::Reverse;

/// An effective source style and its interpretation in the book.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct StyleMapping {
    /// InDesign style path.
    pub style: String,
    /// Number of paragraphs counted, including notes and table cells.
    pub paragraphs: usize,
    /// Role or named project style.
    pub target: String,
    /// Reason for choosing this role.
    pub reason: String,
}

/// Style and palette review before writing content or resolving assets.
#[derive(Debug)]
pub struct StylePreview {
    /// Project style properties and color palette.
    pub config: Map<String, Value>,
    /// Effective paragraph styles in descending character count.
    pub styles: Vec<StyleMapping>,
    /// Findings from the style pass only.
    pub findings: Vec<Finding>,
}

pub(super) fn pt(n: f64) -> Value {
    json!({"value":rounded(n,1000.),"unit":"pt"})
}
pub(super) struct Pass<'s, 'p> {
    pub palette: &'s mut Palette<'p>,
    pub rep: &'s mut Reporter,
    pub ids: &'s mut Ids,
}
impl Pass<'_, '_> {
    fn color(&mut self, l: &Look<'_>) -> Result<Value> {
        Ok(self
            .palette
            .color(self.rep, l.cf.fill_color.as_deref(), l.cf.fill_tint, Some(&l.path))?
            .unwrap_or_else(black))
    }
    fn headings(&mut self, looks: &mut Looks<'_>, ordered: &[usize], out: &mut Map<String, Value>) -> Result<()> {
        let mut levels = IndexMap::new();
        let mut named = Vec::new();
        for &i in ordered {
            let l = &mut looks.all[i];
            let Role::Heading(level) = l.role else { continue };
            if let indexmap::map::Entry::Vacant(slot) = levels.entry(level) {
                slot.insert(i);
            } else {
                let base = format!("heading-{level}");
                l.id = Some(self.ids.take(&slug(l.name, &base, false)));
                let mut h = self.heading(l)?;
                h["id"] = json!(l.id);
                h["name"] = l.path.as_str().into();
                h["numbered"] = false.into();
                named.push(h);
            }
        }
        if let Some((&_, &index)) = levels.iter().min_by_key(|(k, _)| **k) {
            let align = looks.all[index].pf.align;
            let mut rows: Vec<_> = levels.iter().map(|(&l, &i)| (l, i)).collect();
            rows.sort_by_key(|p| p.0);
            let mut entries = Vec::new();
            for (level, i) in rows {
                let mut row = self.heading(&looks.all[i])?;
                row["level"] = level.into();
                entries.push(row);
            }
            out.insert("headings".into(), json!({"textAlign":align,"snapToGrid":false,"levels":entries}));
            for &i in levels.values() {
                let l = &looks.all[i];
                if l.pf.align != align {
                    let a = json!(l.pf.align);
                    self.rep.add("headingAlignment",Warning,"Postext aligns every heading level alike; a level aligned differently takes the first level's alignment",Some(&format!("{}: {}",l.path,a.as_str().unwrap_or("left"))));
                }
            }
        }
        if !named.is_empty() {
            out.insert("headingStyles".into(), Value::Array(named));
        }
        Ok(())
    }

    pub fn write(
        &mut self,
        looks: &mut Looks<'_>,
        out: &mut Map<String, Value>,
        cancel: &CancellationToken,
    ) -> Result<Vec<StyleMapping>> {
        let mut ordered: Vec<_> = (0..looks.all.len()).filter(|&i| looks.all[i].paragraphs > 0).collect();
        ordered.sort_by_key(|&i| Reverse(looks.all[i].characters));
        let mut text = if let Some(i) = looks.body {
            let b = &looks.all[i];
            self.body(b, looks.resolver.paragraph(b.first))?
        } else {
            json!({})
        };
        self.headings(looks, &ordered, out)?;
        let mut styles = Vec::new();
        for &i in &ordered {
            checkpoint(cancel)?;
            let l = &mut looks.all[i];
            if matches!(l.role, Role::Style | Role::Caption) {
                let base = if l.name.starts_with('[') || l.name == "NormalParagraphStyle" { "text" } else { l.name };
                l.id = Some(self.ids.take(&slug(base, "text", false)));
            }
            let l = &looks.all[i];
            let body = looks.body.map(|j| &looks.all[j]);
            if matches!(l.role, Role::Style | Role::Caption) {
                styles.push(self.paragraph(l, body)?);
            }
            if l.role == Role::Quote
                && let Some(b) = body
            {
                text["blockquote"] = json!({"color":self.color(l)?,"italic":l.italic,"indent":pt(l.pf.left_indent),"firstLineIndent":pt(l.pf.first_line_indent.max(0.))});
                if l.cf.point_size != b.cf.point_size || l.cf.font_family != b.cf.font_family {
                    self.rep.add("quoteType",Warning,"A quotation set in another size or typeface than the body keeps the body's: Postext quotations take their colour, slant and indent only",Some(&l.path));
                }
            }
            paragraph::report(self.rep, l);
        }
        if !styles.is_empty() {
            out.insert("paragraphStyles".into(), Value::Array(styles));
        }
        text["justifyHardBreaks"] = true.into();
        out.insert("bodyText".into(), text);
        self.lists(looks, &ordered, out)?;
        let mut assignments = Vec::with_capacity(ordered.len());
        for index in ordered {
            let l = &looks.all[index];
            let target = match l.role {
                Role::Heading(n) => match &l.id {
                    Some(id) => format!("heading {n} (heading style {id})"),
                    None => format!("heading {n}"),
                },
                Role::List => match l.pf.list.as_ref().map(|p| p.kind) {
                    Some(ListKind::Bullet) => "bullet list".into(),
                    _ => "numbered list".into(),
                },
                Role::Body => "body text".into(),
                Role::Quote => "quotation".into(),
                _ => format!("paragraph style {}", l.id.as_deref().unwrap_or("text")),
            };
            assignments.push(StyleMapping {
                style: l.path.clone(),
                paragraphs: l.paragraphs,
                target,
                reason: l.reason.into(),
            });
            if !l.overrides.is_empty() && l.role != Role::Body {
                let keys = l.overrides.iter().take(4).copied().collect::<Vec<_>>().join(", ");
                self.rep.add("localOverrides",Info,"Paragraphs formatted by hand over their style are read with what they look like, each distinct look a style of its own",Some(&format!("{}: {keys}",l.path)));
            }
        }
        Ok(assignments)
    }
}

impl Plan<'_> {
    /// Inspect paragraph roles, effective project styles, style losses and the
    /// available palette before placing material. Artwork can add palette uses.
    pub fn styles(&self, cancel: &CancellationToken) -> Result<StylePreview> {
        checkpoint(cancel)?;
        let mut rep = Reporter::default();
        let mut looks = Looks::read(self, cancel)?;
        let mut config = Map::new();
        let mut palette = Palette::new(&self.doc.resources);
        let styles = Pass { palette: &mut palette, rep: &mut rep, ids: &mut Ids::default() }.write(
            &mut looks,
            &mut config,
            cancel,
        )?;
        let colors = palette.finish()?;
        if !colors.is_empty() {
            config.insert("colorPalette".into(), Value::Array(colors));
        }
        let findings = rep.sorted().into_iter().cloned().collect();
        Ok(StylePreview { config, styles, findings })
    }
}
