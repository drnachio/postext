use super::{Reader, Xml};
use crate::{Result, publication::book::words};
use std::fmt::Write;

pub(super) struct Target {
    pub level: usize,
    pub title: String,
    pub href: String,
}
impl Reader<'_> {
    pub(super) fn labels(&self) -> [&'static str; 4] {
        match self.book.meta.language.split('-').next().unwrap_or_default() {
            "es" => ["Índice", "Páginas", "Puntos de referencia", "Inicio"],
            "fr" => ["Sommaire", "Pages", "Repères", "Début"],
            "de" => ["Inhalt", "Seiten", "Orientierung", "Anfang"],
            "it" => ["Indice", "Pagine", "Riferimenti", "Inizio"],
            "pt" => ["Sumário", "Páginas", "Referências", "Início"],
            "ar" => ["المحتويات", "الصفحات", "المعالم", "البداية"],
            "ja" => ["目次", "ページ", "ランドマーク", "本文"],
            "zh" => ["目录", "页码", "地标", "正文"],
            "ko" => ["목차", "페이지", "랜드마크", "본문"],
            "ru" => ["Содержание", "Страницы", "Ориентиры", "Начало"],
            "nl" => ["Inhoud", "Pagina’s", "Oriëntatie", "Begin"],
            _ => ["Contents", "Pages", "Landmarks", "Start of content"],
        }
    }
    pub(super) fn toc(&self) -> Vec<Target> {
        let mut out = vec![];
        let mut under_part = false;
        let mut stack = vec![];
        // The reading outline is continuous across files. The semantic
        // h1..h6 sequence starts again in each chapter.
        let settings = &self.book.view.styles().settings;
        let depth = settings["toc"]["levels"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v["level"].as_u64())
            .fold(3, u64::max);
        let excluded: std::collections::BTreeSet<_> = settings["headingStyles"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|v| v["toc"] == false)
            .filter_map(|v| v["id"].as_str())
            .collect();
        for (c, range) in self.book.chapters.iter().enumerate() {
            let mut found = false;
            // A part may introduce a run of separate Markdown chapters.
            if self.fixed {
                stack.clear();
                if under_part {
                    stack.push(0);
                }
            }
            for i in range.clone() {
                let item = &self.book.items[i];
                let Some(level) = item.outline_level() else { continue };
                let Some(t) = item.read.text else { continue };
                let title = words(&t.value);
                if title.is_empty() {
                    continue;
                }
                found = true;
                if !self.fixed
                    && level > 0
                    && (u64::from(level) > depth
                        || item.read.block.attrs.get("style").is_some_and(|name| excluded.contains(name.as_str())))
                {
                    continue;
                }
                while stack.last().is_some_and(|&n| n >= level) {
                    stack.pop();
                }
                under_part |= level == 0;
                stack.push(level);
                out.push(Target { level: stack.len(), title, href: self.nav_link(self.part(i), &item.key) });
            }
            if !found && !range.is_empty() {
                let i = range.start;
                stack.truncate(usize::from(under_part));
                out.push(Target {
                    level: 1 + usize::from(under_part),
                    title: self.book.titles[c].clone(),
                    href: self.nav_link(self.part(i), &self.book.items[i].key),
                })
            }
        }
        // A list without entries is not valid, not even for an empty book.
        if out.is_empty() && self.count() > 0 {
            out.push(Target {
                title: self.book.meta.title.clone(),
                level: 1,
                href: match (self.epub, self.fixed) {
                    (true, _) => self.path(0),
                    (_, true) => "#page-1".into(),
                    _ => "#chapter-1".into(),
                },
            });
        }
        out
    }
    pub(super) fn page_target(&self, n: usize) -> String {
        self.nav_link(if self.fixed { n } else { self.book.pages[n] }, &format!("page-{}", n + 1))
    }
    pub(super) fn navigation(&self, out: &mut String) -> Result<()> {
        let [title, pages, landmarks, start] = self.labels();
        write!(out, "<nav{} id=\"toc\" role=\"doc-toc\"><h2>{title}</h2>", self.kind("toc"))?;
        let mut depth = 0;
        for t in self.toc() {
            if t.level > depth {
                out.push_str("<ol>")
            } else {
                for _ in t.level..depth {
                    out.push_str("</li></ol>")
                }
                out.push_str("</li>")
            }
            write!(out, "<li><a href=\"{}\">{}</a>", t.href, Xml(&t.title))?;
            depth = t.level;
        }
        for _ in 0..depth {
            out.push_str("</li></ol>")
        }
        out.push_str("</nav>\n");
        if self.epub {
            write!(
                out,
                "<nav epub:type=\"landmarks\" hidden=\"hidden\"><h2>{landmarks}</h2><ol><li><a epub:type=\"bodymatter\" href=\"{}\">{start}</a></li></ol></nav>",
                self.path(0)
            )?;
        }
        if self.book.view.page_count() > 0 && self.count() > 0 {
            write!(
                out,
                "<nav{} id=\"page-list\" hidden=\"hidden\" role=\"doc-pagelist\"><h2>{pages}</h2><ol>",
                self.kind("page-list")
            )?;
            for p in self.book.view.pages() {
                let label = if p.label.is_empty() { (p.index + 1).to_string() } else { p.label.to_string() };
                write!(out, "<li><a href=\"{}\">{}</a></li>", self.page_target(p.index), Xml(&label))?
            }
            out.push_str("</ol></nav>\n")
        }
        Ok(())
    }
    pub(super) fn ncx(&self) -> Result<String> {
        let entries = self.toc();
        let levels = entries.iter().map(|t| t.level).max().unwrap_or(1);
        let m = &self.book.meta;
        let mut s = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<ncx xmlns="http://www.daisy.org/z3986/2005/ncx/" version="2005-1" xml:lang="{}"><head>
<meta name="dtb:uid" content="{}"/><meta name="dtb:depth" content="{levels}"/>
<meta name="dtb:totalPageCount" content="0"/><meta name="dtb:maxPageNumber" content="0"/></head>
<docTitle><text>{}</text></docTitle><navMap>"#,
            Xml(&m.language),
            Xml(&m.identifier),
            Xml(&m.title)
        );
        let mut depth = 0;
        for (i, t) in entries.into_iter().enumerate() {
            while depth >= t.level {
                s.push_str("</navPoint>");
                depth -= 1
            }
            let n = i + 1;
            write!(
                s,
                r#"<navPoint id="n{n}" playOrder="{n}"><navLabel><text>{}</text></navLabel><content src="{}"/>"#,
                Xml(&t.title),
                t.href
            )?;
            depth = t.level;
        }
        for _ in 0..depth {
            s.push_str("</navPoint>")
        }
        s.push_str("</navMap></ncx>");
        Ok(s)
    }
}
