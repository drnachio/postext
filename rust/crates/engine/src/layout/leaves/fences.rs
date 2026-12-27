//! The `:::diecut` and `:::paper` runs of the text. Each one starts and ends
//! on a page of its own.
use crate::{Block, BlockId, BlockKind, Color, Diagnostic, SourceRange, Styles, vdt::Paper};
use std::sync::Arc;

/// What is in force from a block on.
#[derive(Clone, Debug, Default)]
struct Under {
    die: Option<Arc<str>>,
    paper: Option<Arc<Paper>>,
}

/// Where the runs change, in the order of the text.
#[derive(Clone, Debug, Default)]
pub(in crate::layout) struct Fences {
    changes: Vec<(BlockId, Under)>,
    open: Vec<(bool, Under)>,
    /// What the fences ask for that means nothing.
    pub warnings: Vec<Diagnostic>,
}

/// Whether a block opens or closes such a run.
pub(in crate::layout) fn is_fence(kind: &BlockKind) -> bool {
    matches!(kind, BlockKind::Begin(n) | BlockKind::End(n) if matches!(&**n, "diecut" | "paper"))
}

impl Fences {
    pub fn is_fence(kind: &BlockKind) -> bool {
        is_fence(kind)
    }

    pub fn is_empty(&self) -> bool {
        self.changes.is_empty()
    }

    /// Whether some run cuts its pages.
    pub fn cuts(&self) -> bool {
        self.changes.iter().any(|(_, u)| u.die.is_some())
    }

    fn change(&mut self, id: BlockId) {
        let under = self.open.last().map(|(_, u)| u.clone()).unwrap_or_default();
        self.changes.push((id, under));
    }

    /// A run ends with its chapter.
    pub fn chapter(&mut self, chapter: usize) {
        if !self.open.is_empty() {
            self.open.clear();
            self.change(BlockId { chapter, index: 0 });
        }
    }

    pub fn read(&mut self, id: BlockId, b: &Block, source: Option<SourceRange>, styles: &Styles) {
        let (BlockKind::Begin(name) | BlockKind::End(name)) = &b.kind else { return };
        let cuts = &**name == "diecut";
        if !cuts && &**name != "paper" {
            return;
        }
        if matches!(b.kind, BlockKind::End(_)) {
            // It closes what was left open inside it.
            if let Some(n) = self.open.iter().rposition(|(c, _)| *c == cuts) {
                self.open.truncate(n);
                self.change(BlockId { index: id.index + 1, ..id });
            }
            return;
        }
        let mut under = self.open.last().map(|(_, u)| u.clone()).unwrap_or_default();
        if cuts {
            let die = b.attrs.get("die").map(|d| d.trim()).unwrap_or_default();
            if super::shape(styles, die).is_none() {
                let known: Vec<_> = super::shapes(styles).map(|(id, _)| id).collect();
                let message = format!("the die \"{die}\" has no shape: nothing is cut");
                let warning = Diagnostic::warning("dieCutUnknown", message).with("die", die).with("known", known);
                self.warn(warning, source);
            }
            under.die = Some(die.into());
        } else {
            let mut paper = under.paper.as_deref().cloned().unwrap_or_default();
            for (key, value) in b.attrs.iter() {
                if !field(&mut paper, key, value, styles) {
                    let message = format!("the paper takes no {key}=\"{value}\"");
                    let warning = Diagnostic::warning("paperAttributeInvalid", message);
                    self.warn(warning.with("key", key.as_str()).with("value", value.as_str()), source);
                }
            }
            under.paper = Some(Arc::new(paper));
        }
        self.open.push((cuts, under));
        self.change(id);
    }

    fn warn(&mut self, mut warning: Diagnostic, source: Option<SourceRange>) {
        warning.source = source;
        self.warnings.push(warning);
    }

    fn at(&self, id: BlockId) -> Option<&Under> {
        let n = self.changes.partition_point(|(from, _)| *from <= id);
        n.checked_sub(1).map(|n| &self.changes[n].1)
    }

    pub fn die(&self, id: BlockId) -> Option<&Arc<str>> {
        self.at(id)?.die.as_ref()
    }

    pub fn paper(&self, id: BlockId) -> Option<&Arc<Paper>> {
        self.at(id)?.paper.as_ref()
    }
}

/// Read one attribute of a `:::paper` fence. False when it means nothing.
fn field(paper: &mut Paper, key: &str, value: &str, styles: &Styles) -> bool {
    let v = value.trim();
    let known = |list: &[&str]| list.contains(&v).then(|| Some(Arc::from(v)));
    let positive = || v.parse::<f64>().ok().filter(|n| n.is_finite() && *n > 0.).map(Some);
    fn set<T>(at: &mut T, value: Option<T>) -> bool {
        value.map(|v| *at = v).is_some()
    }
    match key {
        "id" => true,
        "type" => set(
            &mut paper.stock,
            known(&[
                "uncoated",
                "bookWove",
                "coatedMatte",
                "coatedSilk",
                "coatedGloss",
                "bible",
                "newsprint",
                "cardStock",
                "board",
            ]),
        ),
        "finish" => set(&mut paper.finish, known(&["auto", "uncoated", "matte", "silk", "gloss"])),
        "texture" => set(&mut paper.texture, known(&["auto", "smooth", "vellum", "wove", "laid", "linen", "felt"])),
        "grammage" => set(&mut paper.grammage, positive()),
        "bulk" => set(&mut paper.bulk, positive()),
        "textureStrength" => {
            let strength = v.parse::<f64>().ok().filter(|n| (0. ..=2.).contains(n)).map(Some);
            set(&mut paper.texture_strength, strength)
        }
        "shade" => {
            let hex = matches!(v.len(), 4 | 7).then(|| Color::from_hex(v)).flatten();
            set(&mut paper.shade, hex.or_else(|| styles.body.palette.get(v).copied()).map(Some))
        }
        "showThrough" => {
            let shown = match v {
                "" | "true" => Some(true),
                "false" => Some(false),
                _ => None,
            };
            set(&mut paper.show_through, shown.map(Some))
        }
        _ => false,
    }
}
