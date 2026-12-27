use super::{super::nav::Target, AnswerPolicy, Reader, Sco, Unit, Xml, data, json, words};
use crate::{Error, Result};
use serde_json::Value;
use std::fmt::Write;

impl Reader<'_> {
    pub(super) fn page_label(&self, n: usize) -> String {
        let label = self.book.view.page(n).map_or("", |p| &*p.label);
        if label.is_empty() { (n + 1).to_string() } else { label.to_owned() }
    }

    pub(super) fn launch(&self, u: &Unit, sco: &mut Sco, outline: &[Target], passing: Option<f64>) -> Result<String> {
        let view = self.book.view;
        let m = &self.book.meta;
        let cfg = &self.options.course;
        let dir = self.direction();
        let digital = &view.exercises().digital;
        let mut docs = Vec::new();
        let mut fallback = String::new();
        for (i, path) in sco.paths.iter().enumerate() {
            // A file of text has the number of the last page in it.
            let page = if self.fixed {
                Some(u.pages.start + i)
            } else if i + 1 == sco.paths.len() {
                u.pages.clone().rfind(|&n| self.book.pages[n] == u.chapter)
            } else {
                None
            };
            let label = page.map_or_else(|| (i + 1).to_string(), |n| self.page_label(n));
            docs.push(json!({"href":path,"label":label}));
            writeln!(fallback, r#"<li><a href="{}">{}</a></li>"#, Xml(path), Xml(&label))?;
        }
        let mut toc = vec![];
        // The entries of the contents of the book that lead to this unit.
        for (t, i) in outline.iter().filter_map(|t| Some((t, t.item?))).filter(|&(_, i)| self.included(i)) {
            let doc = if self.fixed { self.book.first_page(i) - u.pages.start } else { sco.paths.len() - 1 };
            let key = t.href.rsplit_once('#').map_or(self.book.items[i].key.as_str(), |(_, key)| key);
            let href = format!("{}#{key}", sco.paths[doc]);
            toc.push(json!({"label":t.title,"doc":doc,"href":href,"depth":t.level.saturating_sub(1)}));
        }
        let mut exercises = vec![];
        if digital.interactive && digital.answers == AnswerPolicy::Include {
            let scope = u.scope(self.fixed);
            for e in view.exercises().chapter(u.chapter) {
                if !u.owned.contains(&e.id) || e.points() == 0 || e.overlay.is_some() && !self.fixed {
                    continue;
                }
                sco.points += e.points();
                let mut ex = json!({"key":e.storage_key(&scope),"points":e.points(),"number":e.number});
                if let Some(title) = &e.title {
                    ex["title"] = json!(title)
                }
                exercises.push(ex);
            }
        }
        let mut v = json!({"version":cfg.version.name(),"layout":cfg.layout.name(),"title":u.title,"book":m.title,
            "lang":m.language,"dir":dir,"docs":docs,"toc":toc,"storageKey":format!("pt-ex:{}",m.identifier),
            "exercises":exercises,"words":words(&m.language)["player"]});
        if self.fixed {
            let (w, h) = self.viewport(view.page(u.pages.start).ok_or(Error::InvalidPosition)?);
            v["page"] = json!({"width":w as u64,"height":h as u64});
        }
        if view.styles().page.right_binding {
            v["rtl"] = Value::Bool(true)
        }
        if let Some(p) = passing {
            v["passing"] = json!(p)
        }
        let s = format!(
            r#"<!DOCTYPE html>
<html lang="{}" dir="{dir}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{} · {}</title>
<link rel="stylesheet" href="player/player.css">
<script type="application/json" id="pt-scorm">{}</script>
<script src="player/player.js" defer></script>
</head>
<body>
<nav class="pt-sco-links"><h1>{}</h1><ol>
{fallback}</ol></nav>
</body>
</html>
"#,
            Xml(&m.language),
            Xml(&u.title),
            Xml(&m.title),
            data(&v),
            Xml(&u.title)
        );
        self.book.validate_size(s.len(), self.options)?;
        Ok(s)
    }
}
