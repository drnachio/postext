//! A project with more files, or with others in place of its own.
use super::{Arc, BTreeMap, Files, Project, ResourceProvider, Result};

/// Files of a design beside those of the book. A save does not list them.
struct Layer {
    book: Arc<Files>,
    files: BTreeMap<String, Arc<[u8]>>,
}

impl ResourceProvider for Layer {
    fn read(&self, path: &str) -> Result<Arc<[u8]>> {
        self.files.get(path).map_or_else(|| self.book.read(path), |data| Ok(data.clone()))
    }

    fn file_size(&self, path: &str) -> Result<Option<usize>> {
        self.files.get(path).map_or_else(|| self.book.size(path), |data| Ok(Some(data.len())))
    }

    fn paths(&self) -> Result<Vec<String>> {
        Ok(self.book.paths()?.into_iter().collect())
    }
}

/// The files of a project with others over them.
pub(super) fn layered(project: &Project, files: impl IntoIterator<Item = (String, Arc<[u8]>)>) -> Arc<Files> {
    let files = files.into_iter().collect();
    Arc::new(Files::new(Arc::new(Layer { book: project.files.clone(), files }), project.limits))
}
