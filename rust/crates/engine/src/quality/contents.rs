//! Contents rows that a column break parts from their head.
use crate::{BlockId, BlockKind, CancellationToken, Result, Snapshot, SourceRange, vdt::GeneratedKind};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// Rows of a contents that were to stay with their head and go on in
/// another column.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContentsNotice {
    /// Title of the head.
    pub title: Arc<str>,
    /// How many columns hold a row of the group.
    pub columns: usize,
    /// The directive of the contents.
    pub source: SourceRange,
    /// Zero-based page where the group starts.
    pub page: usize,
}

struct Row {
    rank: u8,
    title: Arc<str>,
    column: (usize, usize),
}

impl Snapshot {
    /// The groups of a contents that no column could hold, in their order.
    pub fn contents_notices(&self) -> Vec<ContentsNotice> {
        self.contents_notices_with(&CancellationToken::new()).unwrap_or_default()
    }

    /// Cancellable form of [Snapshot::contents_notices].
    pub fn contents_notices_with(&self, cancel: &CancellationToken) -> Result<Vec<ContentsNotice>> {
        let mut lists = BTreeMap::<BlockId, Vec<Row>>::new();
        let named = |id: BlockId| {
            let block = self.chapters.get(id.chapter)?.parsed.block(id.index)?;
            matches!(&block.kind, BlockKind::Directive(name) if &**name == "toc").then_some(block)
        };
        for page in self.pages() {
            cancel.check()?;
            for f in page.fragments.iter() {
                // A head printed again belongs to the rows after it.
                if let Some(GeneratedKind::Contents(entry)) = f.generated.as_deref().map(|g| &g.kind)
                    && !entry.continued
                {
                    lists.entry(f.block).or_default().push(Row {
                        rank: if entry.resource.is_some() { 7 } else { entry.level },
                        title: entry.title.clone(),
                        column: (page.index, f.column),
                    });
                }
            }
        }
        let mut out = vec![];
        for (id, rows) in lists {
            let (Some(block), Some(source)) = (named(id), self.source(id)) else { continue };
            let ranks = rows.iter().map(|row| row.rank).collect::<Vec<_>>();
            let heads = crate::layout::contents_groups(block, &ranks, &self.document().config()["toc"]);
            let mut groups = BTreeMap::<usize, Vec<&Row>>::new();
            for (row, head) in rows.iter().zip(heads) {
                if let Some(head) = head {
                    groups.entry(head).or_default().push(row);
                }
            }
            for (head, group) in groups {
                let columns = group.iter().map(|row| row.column).collect::<BTreeSet<_>>();
                if columns.len() > 1 {
                    out.push(ContentsNotice {
                        title: rows[head].title.clone(),
                        columns: columns.len(),
                        source,
                        page: group[0].column.0,
                    });
                }
            }
        }
        Ok(out)
    }
}
