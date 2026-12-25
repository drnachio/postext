use super::{AnswerPolicy, Reader, Sco, Unit, Xml, data, json, words};
use crate::{Error, Result, vdt::Role};
use serde_json::Value;
use std::fmt::Write;

impl Reader<'_> {
    pub(super) fn launch(&self, u: &Unit, sco: &mut Sco, passing: Option<f64>) -> Result<String> {
        let view = self.book.view;
        let m = &self.book.meta;
        let cfg = &self.options.course;
        let dir = self.direction();
        let digital = &view.exercises().digital;
        let mut docs = Vec::new();
        let mut fallback = String::new();
        for (i, path) in sco.paths.iter().enumerate() {
            let label = if self.fixed {
                let p = view.page(u.pages.start + i).ok_or(Error::InvalidPosition)?;
                if p.label.is_empty() { (p.index + 1).to_string() } else { p.label.to_string() }
            } else {
                (i + 1).to_string()
            };
            docs.push(json!({"href":path,"label":label}));
            writeln!(fallback, r#"<li><a href="{}">{}</a></li>"#, Xml(path), Xml(&label))?;
        }
        let mut toc = vec![];
        let mut stack = vec![];
        for &i in &u.included {
            let item = &self.book.items[i];
            let Role::Heading(level) = item.read.first.role else { continue };
            let Some(t) = item.read.text else { continue };
            if t.value.trim().is_empty() {
                continue;
            }
            let doc = if self.fixed {
                let page = self.book.first_page(i);
                if !u.pages.contains(&page) {
                    continue;
                }
                page - u.pages.start
            } else {
                sco.paths.len() - 1
            };
            while stack.last().is_some_and(|&n| n >= level) {
                stack.pop();
            }
            toc.push(json!({"label":t.value.split_whitespace().collect::<Vec<_>>().join(" "),
                "doc":doc,"href":format!("{}#{}",sco.paths[doc],item.key),"depth":stack.len()}));
            stack.push(level);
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
