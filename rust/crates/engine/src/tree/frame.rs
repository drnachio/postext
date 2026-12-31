//! The document tree as a PVDT v1 frame, for the readers of 1.x. Numbers,
//! texts and places are those of the values.
use super::{block, notices, page, value::Value};
use crate::{
    Error, Result, Snapshot,
    vdt::compact::{self, ValueRef, ValueSource},
};
use std::borrow::Cow;

impl ValueSource for Value {
    type Key = Cow<'static, str>;

    fn view(&self) -> ValueRef<'_, Self> {
        match self {
            Self::Null => ValueRef::Null,
            Self::Bool(b) => ValueRef::Bool(*b),
            Self::Number(n) => ValueRef::Number(*n),
            Self::String(s) => ValueRef::String(s.as_str()),
            Self::Array(list) => ValueRef::Array(list),
            Self::Places(list) => ValueRef::Integers(list),
            Self::Object(fields) => ValueRef::Object(fields.fields()),
        }
    }
}

fn error(e: compact::Error) -> Error {
    match e {
        compact::Error::Limit(what) => Error::Limit(what),
        other => Error::Archive(other.to_string()),
    }
}

pub(super) fn encode(tree: &Value) -> Result<Vec<u8>> {
    compact::encode_source(tree).map_err(error)
}

impl Snapshot {
    /// [Self::document_tree] as a PVDT v1 frame.
    pub fn document_frame(&self) -> Result<Vec<u8>> {
        let names = block::Names::of(self);
        // Read only designs that can contribute to the document warnings.
        // No page has to survive until the full document has been written.
        let header = self.around(notices::marked(self, &names), &names);
        let pages: Vec<_> = self.pages().collect();
        crate::parallel::ordered(
            &pages,
            crate::parallel::workers(),
            |p| page::write(self, p, &names),
            |stream| compact::encode_pages(header.0.fields(), stream),
        )
        .map_err(error)
    }

    /// One page with the document header needed by a PVDT renderer.
    /// The page keeps its original number and coordinates. Page-specific
    /// design findings cover only the requested page.
    pub fn page_document_frame(&self, index: usize) -> Result<Vec<u8>> {
        let page = self.page(index).ok_or(Error::InvalidPosition)?;
        let names = block::Names::of(self);
        let one = page::write(self, page, &names);
        let header = self.around(std::iter::once(&one), &names);
        compact::encode_pages(header.0.fields(), std::iter::once(one)).map_err(error)
    }

    /// [Self::page_tree] as a PVDT v1 frame.
    pub fn page_frame(&self, index: usize) -> Result<Vec<u8>> {
        encode(&self.sheet_tree(index).ok_or(Error::InvalidPosition)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Document, Engine, FontDescriptor, HeldTree};

    #[test]
    fn streamed_full_frames_and_forced_refreshes_keep_the_exact_order_of_the_materialized_book() {
        let mut engine = Engine::new();
        let data = include_bytes!("../../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
        engine.register_font(FontDescriptor::new("EB Garamond"), data.to_vec()).unwrap();
        let source = "# Day \n\nIn the *garden* a **bee** flew by.\n\n:::pagebreak\n\n".repeat(12);
        let book = engine.compose(&Document::markdown(source)).unwrap();
        assert!(book.page_count() >= 12);
        let expected = encode(&book.tree()).unwrap();
        let mut held = HeldTree::new(&book);
        held.replaced(&book, true);
        assert_eq!(book.document_frame().unwrap(), expected);
        assert_eq!(held.frame(&book).unwrap(), expected);
        let mut held = HeldTree::new(&book);
        let frame = held.frame(&book).unwrap();
        assert!(frame.len() < expected.len());
        let changes = compact::decode(&frame).unwrap();
        assert_eq!(changes.get("pages"), Some(&compact::Value::Integers((0..book.page_count() as i32).collect())));
    }
}
