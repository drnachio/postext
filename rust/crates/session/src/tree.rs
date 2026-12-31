//! The document tree of 1.x as a PVDT v1 frame, for the renderers that
//! read it.
use super::{Reply, commands::index};
use postext_engine::{HeldTree, Result, Snapshot};
use serde_json::Value;

pub fn write(view: &Snapshot, command: &Value, op: &str, held: &mut Option<HeldTree>) -> Result<Reply> {
    match op {
        "documentTree" if command.get("page").is_some() => view.page_document_frame(index(command, "page")?),
        "pageTree" => view.page_frame(index(command, "page")?),
        // Without the tree that the reader has, the whole of it.
        "treeChanges" => match held.as_mut().filter(|h| Some(h.revision()) == command["since"].as_u64()) {
            Some(held) => held.frame(view),
            None => {
                *held = Some(HeldTree::new(view));
                view.document_frame()
            }
        },
        _ => view.document_frame(),
    }
    .map(Reply::binary)
}
