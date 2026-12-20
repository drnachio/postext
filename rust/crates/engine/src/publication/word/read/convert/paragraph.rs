use super::super::Block;
use super::{ChapterMode, Converter, Item, Kind, Paragraph, Result, Role, Runs, guard};
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    Body,
    Heading,
    Verse,
    Note,
    Cell,
}
#[derive(Default)]
pub(super) struct Lines {
    pub text: Vec<String>,
    images: Vec<usize>,
    equations: Vec<String>,
    page_break: bool,
}

fn visible(p: &Paragraph, markup: bool) -> String {
    let mut out = String::new();
    for r in &p.items {
        match r {
            Item::Text(t, _) => out.push_str(t),
            Item::Tab => out.push('\t'),
            Item::Break => out.push('\n'),
            Item::Page if !markup => out.push(' '),
            _ => {}
        }
    }
    if markup {
        out.truncate(out.trim_end().len());
        out
    } else {
        out.split_whitespace().collect::<Vec<_>>().join(" ")
    }
}
fn heading(text: &str, level: u8, style: &str) -> String {
    let hash = "#".repeat(usize::from(level));
    let attrs = text.strip_suffix('}').and_then(|s| s.rsplit_once(" {")).filter(|(_, a)| !a.contains(['{', '}']));
    if style.is_empty() {
        let suffix = if text.ends_with('}') && attrs.is_none() { "\u{2060}" } else { "" };
        return format!("{hash} {text}{suffix}");
    }
    if let Some((title, attrs)) = attrs {
        if attrs.split_whitespace().any(|a| a.starts_with("style=")) {
            return format!("{hash} {text}");
        }
        return format!("{hash} {title} {{style=\"{style}\" {}}}", attrs.trim());
    }
    format!("{hash} {text} {{style=\"{style}\"}}")
}
fn unlabel(text: &str) -> &str {
    let Some((label, rest)) = text.split_once(char::is_whitespace) else {
        return text;
    };
    if !matches!(
        label.to_lowercase().as_str(),
        "fig"
            | "fig."
            | "figs."
            | "figure"
            | "figura"
            | "table"
            | "tabla"
            | "tab."
            | "taula"
            | "tableau"
            | "tabelle"
            | "tabella"
            | "plate"
            | "lámina"
            | "làmina"
            | "chart"
            | "gráfico"
            | "map"
            | "mapa"
            | "image"
            | "imagen"
            | "imatge"
            | "ilustración"
            | "il·lustració"
            | "illustration"
            | "esquema"
            | "diagram"
            | "diagrama"
            | "图"
            | "表"
            | "図"
            | "شكل"
            | "جدول"
    ) {
        return text;
    }
    let rest = rest.trim_start();
    let number =
        rest.trim_start_matches(|c: char| c.is_ascii_digit() || matches!(c, '٠'..='٩' | 'I' | 'V' | 'X' | 'L' | 'C'));
    if number == rest {
        return text;
    }
    number.trim_start_matches(|c: char| c.is_whitespace() || matches!(c, '.' | ':' | '-' | '–' | '—'))
}

impl Converter<'_> {
    fn note(&mut self, key: &str, runs: &mut Runs) -> Result<()> {
        let Some(blocks) = self.rules.doc.notes.get(key) else {
            return Ok(());
        };
        self.note_count += 1;
        let n = self.note_count;
        let mut lines = vec![];
        for block in blocks {
            if let Block::Text(p) = block {
                lines.extend(self.lines(p, Mode::Note, false)?.text);
            }
        }
        let text = format!("[^{n}]: {}", lines.join(" "));
        self.charge(text.len())?;
        self.notes.push(text);
        runs.raw(&format!("[^{n}]"));
        Ok(())
    }
    pub(super) fn lines(&mut self, p: &Paragraph, mode: Mode, manual: bool) -> Result<Lines> {
        let mut out = Lines::default();
        let mut runs = Runs::default();
        let opts = self.rules.options;
        let split =
            mode == Mode::Verse || (mode == Mode::Body && opts["lineBreaks"] == "paragraph" && p.list.is_none());
        let own = if mode == Mode::Body
            && let Role::Paragraphs(id) = self.rules.role(p)
        {
            self.rules.config["paragraphStyles"]
                .as_array()
                .and_then(|v| v.iter().find(|style| style["id"] == id))
                .and_then(|style| style.get("tabStops"))
        } else {
            None
        };
        let configured =
            own.unwrap_or(&self.rules.config["bodyText"]["tabStops"]).as_array().is_some_and(|v| !v.is_empty());
        let tabs: &[String] = if configured {
            &[]
        } else if p.tabs.is_empty() {
            self.rules.doc.chain(&p.style).find(|s| !s.tabs.is_empty()).map_or(&p.tabs, |s| &s.tabs)
        } else {
            &p.tabs
        };
        let mut tab = 0;
        let tidy = self.rules.tidy;
        let finish = |r: Runs| r.render(tidy, mode == Mode::Cell, mode == Mode::Verse);
        for (i, item) in p.items.iter().enumerate() {
            if i % 256 == 0 {
                self.cancel.check()?;
            }
            match item {
                Item::Text(t, f) => {
                    if let Some((mut flags, raw)) = self.rules.flags(f, mode == Mode::Heading) {
                        if manual {
                            flags.bold = false;
                        }
                        self.charge(flags.href.len() + flags.style.len())?;
                        if !raw && t.contains(['\u{200b}', '\u{feff}']) {
                            runs.push(&t.replace(['\u{200b}', '\u{feff}'], ""), flags, false);
                        } else {
                            runs.push(t, flags, raw);
                        }
                    }
                }
                Item::Tab => {
                    match mode {
                        Mode::Verse => runs.push("\t", Default::default(), false),
                        Mode::Body => runs.raw(&format!(" {} ", tabs.get(tab).map_or(":tab", String::as_str))),
                        _ => runs.push(" ", Default::default(), false),
                    }
                    tab += 1;
                }
                Item::Break => {
                    tab = 0;
                    if split {
                        let text = finish(std::mem::take(&mut runs));
                        if !text.is_empty() {
                            out.text.push(text);
                        }
                    } else if mode == Mode::Heading {
                        runs.raw(" \\\\ ");
                    } else if mode == Mode::Cell {
                        runs.raw("\n");
                    } else if opts["lineBreaks"] == "space" || opts["lineBreaks"] == "paragraph" {
                        runs.raw(" ");
                    } else {
                        runs.raw("\u{2028}");
                    }
                }
                Item::Page => {
                    out.page_break = true;
                    runs.push(" ", Default::default(), false);
                }
                Item::Note(id) if matches!(mode, Mode::Body | Mode::Verse) => self.note(id, &mut runs)?,
                Item::Note(_) => self.out.dropped_heading_notes += 1,
                Item::Equation(tex, true) if !matches!(mode, Mode::Note | Mode::Cell) => {
                    out.equations.push(tex.clone())
                }
                Item::Equation(tex, _) => runs.raw(&format!("${tex}$")),
                Item::Picture(index) => out.images.push(*index),
                Item::Box(_) | Item::Hidden(..) => {}
            }
        }
        let text = finish(runs);
        if !text.is_empty() {
            out.text.push(text);
        }
        self.charge(out.text.iter().map(String::len).sum())?;
        Ok(out)
    }
    fn markup(&mut self, p: &Paragraph) -> Result<()> {
        self.close();
        self.flush_caption();
        let text = visible(p, true);
        self.charge(text.len())?;
        for line in text.lines() {
            let Some(tag) = line.trim().strip_prefix(":::").map(str::trim) else {
                continue;
            };
            if tag.is_empty() {
                self.depth = self.depth.saturating_sub(1);
            } else if matches!(
                tag.split(|c: char| !c.is_alphanumeric()).next(),
                Some(
                    "callout" | "paragraphs" | "part" | "columns" | "paper" | "verse" | "references" | "page" | "strip"
                )
            ) {
                self.depth += 1;
            }
        }
        self.push(Kind::Markup, &text);
        Ok(())
    }
    pub(super) fn paragraph(&mut self, p: &Paragraph) -> Result<()> {
        let mut role = self.rules.role(p);
        if role == Role::Drop {
            return Ok(());
        }
        if role == Role::Markup {
            return self.markup(p);
        }
        let plain = visible(p, false);
        let split = self.options.chapters == ChapterMode::Split;
        let title = || if plain.is_empty() { self.options.untitled.clone() } else { plain.clone() };
        if role == Role::Chapter {
            if split {
                self.flush(Some(title()));
            }
            return Ok(());
        }
        let keep = self.rules.options["pageBreaks"] == "keep";
        if p.page_before && keep && !matches!(role, Role::Heading(1, _)) {
            self.close();
            self.push(Kind::Block, ":::pagebreak");
        }
        let mut manual = false;
        if role == Role::Body
            && let Some(r) = self.rules.manual(p, &plain)
        {
            role = r;
            manual = true;
        }
        if self.depth > 0 && matches!(role, Role::Paragraphs(_) | Role::Callout(..)) {
            role = Role::Body;
        }
        if let Role::Heading(level, style) = role {
            if level == 1 && split && !self.explicit_chapters {
                self.flush(Some(title()));
            } else {
                self.close();
                self.flush_caption();
            }
            let text = self.lines(p, Mode::Heading, manual)?.text.join(" ");
            if !text.is_empty() {
                self.charge(style.len())?;
                self.push(Kind::Block, &heading(&text, level, &style));
            }
            return Ok(());
        }
        let verse = matches!(role, Role::Verse(_));
        let lines = self.lines(p, if verse { Mode::Verse } else { Mode::Body }, false)?;
        if role == Role::Caption && lines.images.is_empty() {
            let text = lines.text.join(" ");
            let caption = unlabel(&text);
            if !caption.is_empty() {
                self.caption(caption.into());
                return Ok(());
            }
        }
        match &role {
            Role::Callout(key, true) => {
                self.close();
                self.flush_caption();
                self.group(Role::Callout(key.clone(), false), (!plain.is_empty()).then_some(plain));
                for i in lines.images {
                    self.picture(i)?;
                }
                return Ok(());
            }
            Role::Paragraphs(key) | Role::Verse(key) | Role::Callout(key, false) => {
                self.charge(key.len())?;
                self.group(role.clone(), None);
            }
            _ => self.close(),
        }
        self.flush_caption();
        let list = p.list.as_ref().or_else(|| self.rules.doc.chain(&p.style).find_map(|s| s.list.as_ref()));
        if verse && let Some(g) = self.group.as_mut() {
            if !lines.text.is_empty() {
                g.verse_lines |= lines.text.iter().any(|s| s.contains("||") || s.contains(" \\\\ "));
                if g.continuing && lines.text.len() == 1 {
                    g.chunks.text.push('\n');
                    g.chunks.text.push_str(&lines.text[0]);
                } else {
                    g.chunks.push(Kind::Block, &lines.text.join("\n"));
                }
            }
            g.continuing = lines.text.len() == 1;
            if !lines.images.is_empty() || !lines.equations.is_empty() {
                self.close();
            }
        } else if !lines.text.is_empty()
            && let Some((id, level)) = list
        {
            let marker = self.marker(id, *level, false);
            while self.indent.last().is_some_and(|(l, _)| l >= level) {
                self.indent.pop();
            }
            let width = self.indent.last().map_or(0, |(_, w)| *w);
            self.indent.push((*level, width + marker.len()));
            self.push(
                Kind::List,
                &format!("{}{marker}{}", " ".repeat(width), lines.text.join(" ").replace("\\\n", " \\\\ ")),
            );
        } else {
            for text in lines.text {
                let s = if role == Role::Quote { format!("> {}", text.replace('\n', "\n> ")) } else { guard(&text) };
                self.push(Kind::Block, &s);
            }
        }
        for tex in lines.equations {
            self.push(Kind::Block, &format!("$${tex}$$"));
        }
        for index in lines.images {
            self.picture(index)?;
        }
        if lines.page_break && keep {
            self.close();
            self.push(Kind::Block, ":::pagebreak");
        }
        for item in &p.items {
            if let Item::Box(blocks) = item {
                self.blocks(blocks)?;
            }
        }
        Ok(())
    }
}
