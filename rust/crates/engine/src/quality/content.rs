use crate::{BlockKind, CancellationToken, FontId, Result, Snapshot, SourceRange, vdt::LineRole};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// Details of a conversion or a potentially unintended caption.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ContentChange {
    /// A Markdown pipe table became a native table resource.
    PipeTable,
    /// A standalone Markdown image became a managed picture.
    Image,
    /// A numbered caption consists only of its label.
    EmptyCaption {
        /// Label as printed with nonbreaking spaces normalized.
        label: String,
    },
}

/// Informational content notice with the first affected source and page.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ContentNotice {
    /// Conversion or caption review.
    pub change: ContentChange,
    /// Resource id, including the stable generated id for a Markdown object.
    pub resource: Arc<str>,
    /// Original block or citing paragraph.
    pub source: SourceRange,
    /// Physical page where the object appeared.
    pub page: usize,
}

/// A named family selected a different weight or slant. These records
/// distinguish face selection from fallback for individual characters.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FaceSubstitution {
    /// Requested family.
    pub family: Arc<str>,
    /// Requested font weight.
    pub weight: u16,
    /// Requested slant.
    pub italic: bool,
    /// Selected face in this snapshot.
    pub resolved: FontId,
    /// First source block that requested this face.
    pub source: SourceRange,
    /// First page where the substitute was used.
    pub page: usize,
}
impl Snapshot {
    /// Find a substitution once per requested face, in physical reading order.
    /// The returned ids can be passed directly to [crate::FontLibrary::get].
    pub fn face_substitutions(&self) -> Vec<FaceSubstitution> {
        self.face_substitutions_with(&CancellationToken::new()).unwrap_or_default()
    }

    /// Cancellable form of [Snapshot::face_substitutions].
    pub fn face_substitutions_with(&self, cancel: &CancellationToken) -> Result<Vec<FaceSubstitution>> {
        self.replaced_faces(false, cancel)
    }

    /// Find the faces of families that no registered font has, once per
    /// requested face, in physical reading order. Another family set them.
    pub fn missing_faces(&self) -> Vec<FaceSubstitution> {
        self.replaced_faces(true, &CancellationToken::new()).unwrap_or_default()
    }

    fn replaced_faces(&self, absent: bool, cancel: &CancellationToken) -> Result<Vec<FaceSubstitution>> {
        let mut out = vec![];
        let mut seen = BTreeSet::new();
        let mut known = BTreeMap::<Arc<str>, bool>::new();
        for p in self.pages() {
            cancel.check()?;
            for f in p.fragments.iter() {
                let Some(style) = self.paragraph_style(f.block) else { continue };
                let family = &style.text.family;
                if absent {
                    let known = known
                        .entry(family.clone())
                        .or_insert_with(|| self.fonts().select(family, 400, false).is_some());
                    if *known {
                        continue;
                    }
                }
                for l in f.lines.iter().filter(|l| l.role.is_text()) {
                    for r in l.line.runs.iter().filter(|r| !r.space) {
                        let Some(face) = self.fonts().get(r.font) else { continue };
                        let d = face.descriptor();
                        let own = d.family.eq_ignore_ascii_case(family);
                        if !absent && (!own || d.italic == r.italic && d.weight == r.weight) {
                            continue;
                        }
                        let Some(source) = self.source(f.block) else { continue };
                        if !seen.insert((family.to_ascii_lowercase(), r.weight, r.italic)) {
                            continue;
                        }
                        if !absent
                            && d.italic == r.italic
                            && d.axes.get(b"wght").is_some_and(|&w| w == f32::from(r.weight))
                        {
                            continue;
                        }
                        out.push(FaceSubstitution {
                            family: family.clone(),
                            weight: r.weight,
                            italic: r.italic,
                            resolved: r.font,
                            source,
                            page: p.index,
                        });
                    }
                }
            }
        }
        Ok(out)
    }

    /// Markdown object conversions and empty numbered captions.
    pub fn content_notices(&self) -> Vec<ContentNotice> {
        self.content_notices_with(&CancellationToken::new()).unwrap_or_default()
    }

    /// Cancellable form of [Snapshot::content_notices].
    pub fn content_notices_with(&self, cancel: &CancellationToken) -> Result<Vec<ContentNotice>> {
        let mut notices = vec![];
        let mut empty = vec![];
        let mut seen = BTreeSet::new();
        let mut converted = BTreeSet::new();
        for p in self.pages() {
            cancel.check()?;
            for f in p.fragments.iter().filter(|f| f.first_line == 0 && f.object.is_some()) {
                let Some(resource) = f.anchor.as_ref() else { continue };
                let Some(b) = self.block(f.block) else { continue };
                let Some(source) = self.fragment_source(f) else { continue };
                let event = |change| ContentNotice { change, resource: resource.clone(), source, page: p.index };
                if matches!(&b.kind,BlockKind::Resource(k) if k == resource)
                    && let Some(model) = &b.model
                    && converted.insert(f.block)
                {
                    match model["kind"].as_str() {
                        Some("table") => notices.push(event(ContentChange::PipeTable)),
                        Some("image") => notices.push(event(ContentChange::Image)),
                        _ => (),
                    }
                }
                let Some(target) = self.reference_target(resource) else { continue };
                if f.caption.is_none()
                    || !target.title.trim().is_empty()
                    || target.label.trim().is_empty()
                    || target.label == target.number
                    || !seen.insert((f.block.chapter, resource.as_ref()))
                {
                    continue;
                }
                let label = f
                    .lines
                    .iter()
                    .filter(|l| l.role == LineRole::Caption)
                    .flat_map(|l| l.text().split_whitespace())
                    .collect::<Vec<_>>()
                    .join(" ");
                if !label.is_empty() {
                    empty.push(event(ContentChange::EmptyCaption { label }));
                }
            }
        }
        notices.extend(empty);
        notices.sort_by_key(|notice| notice.source.chapter);
        Ok(notices)
    }
}
