//! Paragraph groups, heading attributes and list numbering. Pending
//! annotations and footnote definitions belong to the chapter.
use super::super::format::ListKind;
use super::{
    inline::{Env, Pending, Place, Target},
    looks::{Role, own_text},
    marks::line_breaks,
    pictures::caption_label,
    setup::rounded,
    *,
};
use Severity::*;
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Kind {
    #[default]
    Block,
    List,
    Heading,
    Break,
}
#[derive(Clone, Debug, Default)]
pub(super) struct Chunk {
    pub kind: Kind,
    pub text: String,
    pub level: u8,
    pub title: String,
    pub chapter: Option<String>,
}
impl Chunk {
    pub fn block(text: impl Into<String>) -> Self {
        Self { text: text.into(), ..Default::default() }
    }
    pub fn br(text: &str) -> Self {
        Self { kind: Kind::Break, ..Self::block(text) }
    }
}
pub(super) fn join(chunks: &[Chunk]) -> String {
    let mut out = String::new();
    let mut prev = None;
    for c in chunks.iter().filter(|v| v.chapter.is_none()) {
        if let Some(last) = prev {
            out.push_str(if c.kind == Kind::List && last == Kind::List { "\n" } else { "\n\n" })
        }
        out.push_str(&c.text);
        prev = Some(c.kind);
    }
    out
}
pub(super) type Counters = HashMap<String, BTreeMap<usize, f64>>;
#[derive(Default)]
pub(super) struct BlockEnv<'p> {
    pub pending: Pending,
    pub target: Target,
    pub page_name: Option<&'p str>,
    pub counters: Counters,
    pub insert: BTreeMap<isize, Vec<Chunk>>,
    pub heading_attrs: Vec<String>,
    pub depth: usize,
}
struct Group {
    index: usize,
    open: String,
    separate: bool,
    items: Vec<String>,
}
#[derive(Default)]
struct Output {
    chunks: Vec<Chunk>,
    group: Option<Group>,
    empties: usize,
    started: bool,
    bullets: Vec<i64>,
}
impl Output {
    fn close(&mut self) {
        if let Some(group) = self.group.take() {
            let write = |s: &str| Chunk::block(format!("{}\n{s}\n:::", group.open));
            if group.separate {
                self.chunks.extend(group.items.iter().map(|s| write(s)))
            } else if !group.items.is_empty() {
                self.chunks.push(write(&group.items.join("\n\n")))
            }
        }
    }
    fn flush(&mut self, pending: &mut Pending) {
        self.chunks.extend(pending.notes.drain(..).map(Chunk::block))
    }
    fn push(&mut self, c: Chunk, pending: &mut Pending) {
        self.close();
        self.chunks.push(c);
        self.flush(pending)
    }
    fn placed(&mut self, env: &mut BlockEnv<'_>, at: isize) {
        if let Some(items) = env.insert.remove(&at) {
            for b in items {
                self.push(b, &mut env.pending)
            }
        }
    }
    fn space(&mut self, rep: &mut Reporter, pending: &mut Pending) {
        if self.empties != 0 && self.started {
            self.push(Chunk::block(format!(":::space{{lines={}}}", self.empties.min(20))), pending);
            rep.count(
                "emptyParagraphs",
                Info,
                "Empty paragraphs between text are set as vertical space (:::space)",
                None,
                self.empties,
            );
        }
        self.empties = 0;
    }
    fn end_break(&mut self, para: &Paragraph, env: &mut BlockEnv<'_>, empty: bool, rep: &mut Reporter) {
        let Some(name) = para.break_after.as_deref().filter(|s| !s.is_empty()) else { return };
        if let Some(mark) = break_of(name)
            && env.target != Target::Box
        {
            self.push(Chunk::br(if env.target == Target::Frame { ":::columnbreak" } else { mark }), &mut env.pending);
        } else if !empty && env.target != Target::Flow {
            rep.add(
                "breakInFrame",
                Info,
                "A column, frame or page break typed in the text of a placed frame is left to the frames",
                Some(name),
            );
        }
    }
}
fn break_of(name: &str) -> Option<&'static str> {
    Some(match name {
        "NextColumn" | "NextFrame" => ":::columnbreak",
        "NextPage" => ":::pagebreak",
        "NextOddPage" => ":::pagebreak{parity=\"odd\"}",
        "NextEvenPage" => ":::pagebreak{parity=\"even\"}",
        _ => return None,
    })
}
fn empty(p: &Paragraph) -> bool {
    p.runs.iter().flat_map(|r| &r.content).all(|i| match i {
        Inline::Text { text } => text.trim().is_empty(),
        Inline::Special { character, .. } => *character != Special::PageNumber,
        _ => false,
    })
}
fn label(text: &str) -> Option<&str> {
    text.strip_prefix("::resource{id=\"")?.strip_suffix("\"}").filter(|s| !s.contains('"'))
}

impl<'p> Context<'p> {
    fn caption(&mut self, id: &str, index: usize, plain: &str, text: &str) -> bool {
        let Some(resource) =
            self.resources.iter_mut().find(|r| r["id"] == id && r["caption"].as_str().is_none_or(str::is_empty))
        else {
            return false;
        };
        self.caption_look.get_or_insert(index);
        let plain = plain.trim();
        let mut content = text;
        if let Some(cap) = caption_label(plain)
            && let Some(rest) = text.strip_prefix(&plain[..plain.len() - cap.rest.len()])
        {
            content = rest.trim();
            resource["typeId"] = if resource["kind"] == "table" { "table" } else { "figure" }.into();
            self.labels.entry(cap.kind).or_insert_with(|| cap.word.trim_end_matches('.').into());
            self.rep.add(
                "captionLabels",
                Info,
                r#"A caption's typed label ("Figure 3.") is replaced by Postext's own numbering of the resource"#,
                Some(prefix(plain, 40)),
            );
        }
        let value = line_breaks(content.into(), true);
        if !value.is_empty() {
            resource["caption"] = value.into()
        }
        true
    }
    pub fn blocks(&mut self, paragraphs: &'p [Paragraph], env: &mut BlockEnv<'p>) -> Result<Vec<Chunk>> {
        let mut out = Output::default();
        out.placed(env, -1);
        for (i, p) in paragraphs.iter().enumerate() {
            checkpoint(self.cancel)?;
            let index = self.looks.ensure(p);
            if empty(p) {
                out.empties += 1;
                out.end_break(p, env, true, &mut self.rep);
                out.placed(env, i as isize);
                continue;
            }
            self.counts.paragraphs += 1;
            let plain = own_text(p);
            self.counts.characters += plain.encode_utf16().count();
            let look = &self.looks.all[index];
            let heading = matches!(look.role, Role::Heading(_));
            if let Some(mark) = look.pf.start_paragraph.as_deref().and_then(break_of) {
                if env.target == Target::Flow && !heading {
                    out.push(Chunk::br(mark), &mut env.pending)
                } else if env.target == Target::Frame && !out.chunks.is_empty() {
                    out.push(Chunk::br(":::columnbreak"), &mut env.pending)
                }
            }
            let carried = if heading { String::new() } else { std::mem::take(&mut env.pending.carry).concat() };
            let mut inline = Env {
                look: index,
                place: if heading { Place::Heading } else { Place::Body },
                target: env.target,
                pending: std::mem::take(&mut env.pending),
                page_name: env.page_name,
                depth: env.depth,
                lead: self.lead_in(p, index),
                ..Default::default()
            };
            let r = self.inline(p, &mut inline)?;
            env.pending = inline.pending;
            let text = r.text.trim();
            if !inline.before.is_empty() {
                out.space(&mut self.rep, &mut env.pending);
                out.started = true;
                for mark in inline.before {
                    out.push(Chunk::block(mark), &mut env.pending)
                }
            }
            if self.looks.all[index].role == Role::Caption
                && out.group.is_none()
                && !text.is_empty()
                && carried.is_empty()
                && let Some(id) = out.chunks.last().and_then(|b| label(&b.text))
                && self.caption(id, index, &plain, text)
            {
                out.started = true;
                out.placed(env, i as isize);
                continue;
            }
            if !text.is_empty() || !carried.is_empty() {
                out.space(&mut self.rep, &mut env.pending);
                out.started = true;
                let when = |block: String| match r.when.as_deref() {
                    Some(expr) => format!(":::when{{{expr}}}\n{block}\n:::"),
                    None => block,
                };
                let l = &self.looks.all[index];
                match l.role {
                    Role::Heading(level) => {
                        let mut line = flat(&line_breaks(text.into(), true));
                        if line.ends_with('}') {
                            line.push(escape::JOIN)
                        }
                        let mut attrs = Vec::new();
                        if let Some(id) = &l.id {
                            attrs.push(format!("style=\"{id}\""))
                        }
                        if let Some(id) = inline.heading_id {
                            attrs.push(format!("id=\"{id}\""))
                        }
                        if level == 1 {
                            attrs.extend_from_slice(&env.heading_attrs)
                        }
                        let attrs = if attrs.is_empty() { String::new() } else { format!(" {{{}}}", attrs.join(" ")) };
                        let title = flat(&plain);
                        let text = when(format!("{} {line}{attrs}", "#".repeat(level as usize)));
                        out.push(Chunk { kind: Kind::Heading, level, text, title, chapter: None }, &mut env.pending)
                    }
                    Role::List => {
                        let list = l.pf.list.as_ref().expect("classified list");
                        let mut depth = list.level;
                        let marker = if list.kind == ListKind::Numbered {
                            let key = list.numbering_list.as_deref().unwrap_or("default");
                            let counter = env.counters.entry(key.into()).or_default();
                            counter.retain(|d, _| *d <= depth);
                            let n = counter.entry(depth).or_insert(list.start_at - 1.);
                            if !list.continues {
                                *n = list.start_at - 1.
                            }
                            *n += 1.;
                            format!("{n}.")
                        } else {
                            let indent = rounded(l.pf.left_indent, 1.) as i64;
                            let i = out.bullets.binary_search(&indent).unwrap_or_else(|i| {
                                out.bullets.insert(i, indent);
                                i
                            });
                            depth = depth.max(i + 1);
                            "-".into()
                        };
                        out.close();
                        let text = when(format!(
                            "{}{marker} {carried}{}",
                            "    ".repeat(depth.clamp(1, 5) - 1),
                            line_breaks(text.into(), true)
                        ));
                        out.chunks.push(Chunk { kind: Kind::List, ..Chunk::block(text) })
                    }
                    Role::Quote => out.push(
                        Chunk::block(when(format!("> {carried}{}", line_breaks(text.into(), true)))),
                        &mut env.pending,
                    ),
                    _ => {
                        let text = when(guard_block_start(&line_breaks(carried + text, false)));
                        if l.role == Role::Body {
                            out.push(Chunk::block(text), &mut env.pending)
                        } else {
                            if out.group.as_ref().is_some_and(|g| g.index != index) {
                                out.close()
                            }
                            let group = out.group.get_or_insert_with(|| Group {
                                index,
                                items: Vec::new(),
                                separate: l.pf.space_before + l.pf.space_after > 0.,
                                open: l.id.as_ref().map_or_else(
                                    || ":::paragraphs".into(),
                                    |id| format!(":::paragraphs{{style=\"{id}\"}}"),
                                ),
                            });
                            group.items.push(text)
                        }
                    }
                }
            }
            if !inline.after.is_empty() {
                out.space(&mut self.rep, &mut env.pending);
                out.started = true;
                for mark in inline.after {
                    out.push(Chunk::block(mark), &mut env.pending)
                }
            }
            out.end_break(p, env, false, &mut self.rep);
            out.placed(env, i as isize);
        }
        out.close();
        out.flush(&mut env.pending);
        Ok(out.chunks)
    }
}
