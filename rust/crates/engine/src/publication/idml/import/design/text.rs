use super::super::escape::{attribute, clean};
use super::*;
struct Line<'a> {
    key: &'a str,
    words: &'a mut Words,
    n: usize,
    literal: String,
    text: String,
}
impl Line<'_> {
    fn flush(&mut self, rep: &mut Reporter, code: &str) {
        let s = &self.literal;
        let core = s.trim();
        if core.is_empty() {
            self.text.push_str(s)
        } else {
            let (v, changed) = attribute(core);
            if changed {
                rep.add("masterTextRewritten",Warning,"Master text holding a quote or a brace is carried with a look-alike character (it travels as an attribute of the Markdown)",Some(core))
            }
            let mut k = self.key.to_owned();
            if self.n != 0 {
                k.push(char::from(b'a' + (self.n % 26) as u8))
            }
            self.n += 1;
            let lead = &s[..s.len() - s.trim_start().len()];
            let tail = &s[s.trim_end().len()..];
            let _ = write!(self.text, "{lead}{{attr.{k}}}{tail}");
            self.words.insert(k, v);
        }
        self.literal.clear();
        self.text.push_str(code);
    }
}
impl<'p> Context<'p> {
    fn master_placeholder(&mut self, p: &[Paragraph], key: &str, words: &mut Words) -> String {
        let mut lines = Vec::new();
        let mut line = Line { key, words, n: 0, literal: String::new(), text: String::new() };
        for para in p {
            for i in para.runs.iter().flat_map(|r| &r.content) {
                let kind = match i {
                    Inline::Text { text } => {
                        line.literal.push_str(&clean(text).replace('\t', " "));
                        continue;
                    }
                    Inline::Special { character, .. } => {
                        match character {
                            Special::PageNumber => line.flush(&mut self.rep, "{pageNumber}"),
                            Special::SectionMarker => {
                                if let Some(s) = self.doc.design.sections.first() {
                                    line.literal.push_str(&s.marker)
                                }
                            }
                            Special::ForcedLineBreak => line.literal.push(' '),
                            _ => {}
                        }
                        continue;
                    }
                    Inline::Variable { variable, result } => {
                        let var = self.doc.design.text_variables.get(variable);
                        let kind = var.map(|v| v.kind.to_ascii_lowercase()).unwrap_or_default();
                        if ["matchparagraphstyle", "matchcharacterstyle", "runningheader"]
                            .iter()
                            .any(|s| kind.contains(s))
                        {
                            line.flush(&mut self.rep, "{chapterTitle}");
                            self.rep.add(
                                "runningHeaderVariable",
                                Info,
                                "A running-header variable prints the chapter title ({chapterTitle})",
                                var.map(|v| v.name.as_str()),
                            )
                        } else if kind.contains("chapternumber") {
                            line.flush(&mut self.rep, "{chapterNumber}")
                        } else if kind.contains("lastpagenumber") {
                            line.flush(&mut self.rep, "{totalPages}")
                        } else {
                            line.literal.push_str(result)
                        }
                        continue;
                    }
                    Inline::Destination { .. } | Inline::IndexMark { .. } => continue,
                    Inline::Note { .. } => "note",
                    Inline::Item { .. } => "item",
                    Inline::Table { .. } => "table",
                    Inline::Footnote { .. } => "footnote",
                    Inline::Endnote { .. } => "endnote",
                };
                self.rep.add("masterTextObjects",Loss,"A note, a table or an anchored object in the text of a master frame is left out: the running head prints the words about it only",Some(kind))
            }
            line.flush(&mut self.rep, "");
            if !line.text.trim().is_empty() {
                lines.push(line.text.trim().to_owned())
            }
            line.text.clear();
        }
        if lines.len() > 1 {
            self.rep.add(
                "masterTextLines",
                Info,
                "Master text of several paragraphs is set on one line",
                Some(&lines.join(" / ")),
            )
        }
        lines.join(" ")
    }
    pub(super) fn master_text(
        &mut self,
        item: &'p Item,
        o: &Element<'_>,
        words: &mut Words,
        b: Bounds,
        p: &'p [Paragraph],
    ) -> Result<Option<Value>> {
        let Some(first) = p.iter().find(|q| !q.runs.is_empty()).or(p.first()) else { return Ok(None) };
        let idx = self.looks.ensure(first);
        let key = o.id.chars().filter(char::is_ascii_alphanumeric).collect::<String>();
        let text = self.master_placeholder(p, &key, words);
        if text.is_empty() {
            return Ok(None);
        }
        let setup = self.frame_setup(item);
        let [top, left, bottom, right] = setup.inset;
        let mut inner =
            Bounds { left: b.left + left, top: b.top + top, right: b.right - right, bottom: b.bottom - bottom };
        if setup.starts_at_top() {
            inner.top += self.line_shift(&setup, p, false, o.place)
        }
        let look = &self.looks.all[idx];
        let cf = &look.cf;
        inner.bottom = inner.bottom.max(inner.top + cf.leading);
        let color = self
            .palette
            .color(&mut self.rep, cf.fill_color.as_deref(), cf.fill_tint, Some(o.place))?
            .unwrap_or_else(|| json!({"hex":"#000000","model":"hex"}));
        let mut v = o.base("text", inner);
        v["id"] = json!(format!("{}-text", o.id));
        v["content"] = json!(text);
        if let Some(f) = cf.font_family.as_deref().filter(|s| !s.is_empty()) {
            v["fontFamily"] = json!(f)
        }
        v["fontSize"] = pt(cf.point_size);
        v["fontWeight"] = json!(look.weight);
        v["italic"] = json!(look.italic);
        v["color"] = color;
        v["align"] = json!(look.pf.align);
        v["verticalAlign"] = json!(match setup.vertical {
            "CenterAlign" => "middle",
            "BottomAlign" => "bottom",
            _ => "top",
        });
        v["lineHeight"] = pt(cf.leading);
        if cf.tracking != 0. {
            v["letterSpacing"] = json!({"value":cf.tracking/1000.,"unit":"em"})
        }
        if cf.capitalization == Capitalization::AllCaps {
            v["textTransform"] = json!("uppercase")
        }
        v["hyphenate"] = json!(false);
        Ok(Some(v))
    }
}
