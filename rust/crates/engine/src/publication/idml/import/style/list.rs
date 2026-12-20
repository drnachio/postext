use super::*;
use indexmap::IndexSet;
impl Pass<'_, '_> {
    pub(super) fn lists(&mut self, looks: &Looks<'_>, ordered: &[usize], out: &mut Map<String, Value>) -> Result<()> {
        let matching = |kind| {
            ordered
                .iter()
                .map(|&i| &looks.all[i])
                .filter(move |look| look.pf.list.as_ref().is_some_and(|l| l.kind == kind))
        };
        let body = looks.body.map(|i| &looks.all[i]);
        for kind in [ListKind::Bullet, ListKind::Numbered] {
            let Some(l) = matching(kind).next() else { continue };
            let p = &l.pf;
            let list = p.list.as_ref().expect("list group");
            let mut v = json!({"color":self.color(l)?,"indent":pt((p.left_indent+p.first_line_indent).max(0.)),
                "marginTop":pt(l.space_above()),"marginBottom":pt(p.space_after),"itemSpacing":pt(p.space_before+p.space_after)});
            if kind == ListKind::Bullet {
                v["gap"] = pt((-p.first_line_indent).max(0.));
                if let Some(b) = list.bullet.as_deref().filter(|s| !s.is_empty()) {
                    v["bulletChar"] = b.into()
                }
                if let Some(glyph) = list.bullet_glyph {
                    let font = list
                        .bullet_font
                        .as_deref()
                        .filter(|s| !s.is_empty())
                        .map(|s| format!(" of {s}"))
                        .unwrap_or_default();
                    self.rep.add(
                        "bulletGlyph",
                        Warning,
                        "A bullet taken from a font by glyph number is set as Postext's default bullet",
                        Some(&format!("{}: glyph {glyph}{font}", l.path)),
                    );
                }
                let marks: IndexSet<_> = matching(kind)
                    .filter_map(|b| b.pf.list.as_ref()?.bullet.as_deref())
                    .filter(|s| !s.is_empty())
                    .collect();
                if marks.len() > 1 {
                    self.rep.add(
                        "bulletCharacters",
                        Info,
                        "Lists with different bullets take the bullet of the most used list",
                        Some(&marks.into_iter().collect::<Vec<_>>().join(" ")),
                    );
                }
                out.insert("unorderedLists".into(), v);
            } else {
                v["fontWeight"] = l.weight.into();
                let raw = list.number_format.as_deref().unwrap_or("1,");
                let format = match raw.split_once(',').map(|s| s.0) {
                    Some("1" | "01") => Some("arabic"),
                    Some("I") => Some("upper-roman"),
                    Some("i") => Some("lower-roman"),
                    Some("A") => Some("upper-alpha"),
                    Some("a") => Some("lower-alpha"),
                    _ => None,
                };
                if let Some(f) = format {
                    v["numberFormat"] = f.into()
                } else if !raw.is_empty() {
                    self.rep.add(
                        "numberFormat",
                        Warning,
                        "A numbered list in a number format Postext does not have is numbered in decimal",
                        Some(&format!("{}: {raw}", l.path)),
                    );
                }
                let expr = list.expression.as_deref().unwrap_or("^#.^t");
                if let Some((prefix, tail)) = expr.split_once("^#") {
                    if !prefix.is_empty() {
                        v["prefix"] = prefix.into()
                    }
                    v["separator"] = tail
                        .strip_suffix("^t")
                        .or_else(|| tail.strip_suffix("^>"))
                        .unwrap_or_else(|| tail.trim_end())
                        .into();
                } else {
                    self.rep.add("numberingExpression",Warning,r#"A numbering expression that is more than a prefix, the number and a separator is set as "1.""#,Some(&format!("{}: {expr}",l.path)));
                }
                out.insert("orderedLists".into(), v);
            }
        }
        // The 1.x report counts these in both paragraph and list passes.
        for l in matching(ListKind::Bullet).chain(matching(ListKind::Numbered)) {
            if body.is_some_and(|b| l.cf.point_size != b.cf.point_size || l.cf.font_family != b.cf.font_family) {
                self.rep.add(
                    "listType",
                    Warning,
                    "A list set in another size or typeface than the body keeps the body's",
                    Some(&l.path),
                );
            }
            paragraph::report(self.rep, l);
        }
        Ok(())
    }
}
