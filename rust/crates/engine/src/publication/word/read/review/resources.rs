//! Group by source field before interpreting any offsets. Repeated
//! occurrences of one field must compete in the same merge.
use super::super::Review;
use super::{
    Base, CancellationToken, Diagnostic, Document, Record, Result, Revision, Value, WordVariant, figures::Figures,
    fragment, invalid, merge, number, string,
};
use crate::{ResourceField, ResourceTarget, Source};
use std::collections::BTreeMap;

fn target(data: &Value) -> Result<Option<ResourceTarget>> {
    let id = string(&data["resourceId"])?;
    if id.is_empty() {
        return Err(invalid("empty resource ID"));
    }
    let field = match string(&data["field"])? {
        "caption" => ResourceField::Caption,
        "note" => ResourceField::Note,
        "alt" => ResourceField::Alt,
        "cell" => ResourceField::Cell { row: number(&data["row"])?, column: number(&data["col"])? },
        "label" => return Ok(None),
        _ => return Err(invalid("unknown Word resource field")),
    };
    Ok(Some(ResourceTarget::new(id, field)))
}

#[derive(Default)]
pub(super) struct Fields<'a> {
    indexes: BTreeMap<ResourceTarget, usize>,
    groups: Vec<(ResourceTarget, Base<'a>)>,
}
impl<'a> Fields<'a> {
    pub(super) fn collect(
        &mut self,
        map: &'a Value,
        f: &'a Value,
        record: &'a Record,
        figures: &Figures,
        result: &mut Revision,
    ) -> Result<()> {
        let field = target(&f["target"])?;
        if let Some(key) = field {
            let item = &map["snapshot"]["resources"][key.id.as_ref()];
            if item.is_object() && item["id"].as_str().is_some_and(|id| id != key.id.as_ref()) {
                return Err(invalid("inconsistent resource snapshot"));
            }
            if figures.protect(&key, f, record, result)? {
                return Ok(());
            }
            if item.is_object()
                && let Some(text) = key.field.value(item)
            {
                let i = *self.indexes.entry(key.clone()).or_insert_with(|| {
                    let i = self.groups.len();
                    self.groups.push((key, Base { id: "", text, fragments: Vec::new() }));
                    i
                });
                self.groups[i].1.fragments.push((f, record));
                return Ok(());
            }
        }
        if !fragment::unchanged(string(&f["text"])?, &record.text, result.variant == WordVariant::Facsimile) {
            result.diagnostics.push(Diagnostic::warning(
                "docxResourceReview",
                format!("Resource edit in fragment {} has no writable snapshot", string(&f["id"])?),
            ));
        }
        Ok(())
    }

    pub(super) fn apply(
        self,
        current: &Document,
        review: &Review,
        result: &mut Revision,
        cancel: &CancellationToken,
    ) -> Result<()> {
        let mut updates = vec![];
        for (key, base) in self.groups {
            cancel.check()?;
            let plans = fragment::plan(
                &base,
                result.variant,
                cancel,
                &mut result.diagnostics,
                &Default::default(),
                &Default::default(),
                review.marked_holders(),
            )?;
            if plans.edits.is_empty() && plans.comments.is_empty() {
                continue;
            }
            let live = key.text(current).map(Source::new);
            let dest = merge::Address::Resource(&key, live.as_ref());
            if let Some(source) = merge::place(dest, &base, plans, review, result, cancel)? {
                updates.push((key, source.text().into_owned()));
            }
        }
        cancel.check()?;
        if !updates.is_empty() {
            result.document =
                result.document.with_resource_texts(updates.iter().map(|(key, text)| (key, text.as_str())))?;
        }
        Ok(())
    }
}
