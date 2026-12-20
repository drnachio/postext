//! Stage each update beside its original, then validate the original
//! content again before persistence. A single rename publishes one file.
use super::Update;
use crate::{
    Failure, Report, Result,
    input::{self, Book, Files},
    output,
};
use postext::engine::{Limits, OpenOptions};
use serde_json::json;
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::Arc,
};
use tempfile::NamedTempFile;

struct Pending<'a> {
    path: PathBuf,
    expected: &'a [u8],
    file: NamedTempFile,
}
impl<'a> Pending<'a> {
    fn stage(path: PathBuf, expected: &'a [u8], bytes: &[u8]) -> Result<Self> {
        let meta = fs::symlink_metadata(&path)?;
        if !meta.is_file() || meta.permissions().readonly() {
            return Err(Failure::new(format!("Cannot safely replace {}", path.display())));
        }
        let dir = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
        let mut file = tempfile::Builder::new().prefix(".postext-review-").tempfile_in(dir)?;
        file.write_all(bytes)?;
        file.flush()?;
        file.as_file().set_permissions(meta.permissions())?;
        Ok(Self { path, expected, file })
    }

    fn check(&self) -> Result<()> {
        if !fs::symlink_metadata(&self.path)?.is_file()
            || !input::bytes(&self.path, self.expected.len()).is_ok_and(|v| v.as_ref() == self.expected)
        {
            return Err(Failure::new(format!(
                "{} changed during the review. The file was left alone",
                self.path.display()
            )));
        }
        Ok(())
    }
    fn publish(self, report: &mut Report, kind: &str) -> Result<()> {
        self.check()?;
        self.file
            .persist(&self.path)
            .map_err(|e| Failure::new(format!("Cannot write {} ({})", self.path.display(), e.error)))?;
        report.output(json!({"kind":kind,"path":self.path}));
        Ok(())
    }
}

pub(super) fn write(
    project: &str,
    book: &Book,
    archive: Option<Arc<[u8]>>,
    updates: &[Update],
    report: &mut Report,
) -> Result<()> {
    if let Some(original) = archive {
        let mut files = Files::new();
        for change in updates {
            if book.doc.file(&change.name)?.as_ref() != change.before.as_bytes() {
                return Err(Failure::new("The archive chapter no longer matches the review source"));
            }
            files.insert(change.name.clone(), Arc::from(change.after.as_bytes()));
        }
        let bytes = OpenOptions::default().replace_bundle_files(original.clone(), &files)?;
        return Pending::stage(project.into(), &original, &bytes)?.publish(report, "postext");
    }
    let mut files = Vec::new();
    for change in updates {
        let path = if book.kind == "folder" {
            output::child(Path::new(project), &change.name)?
        } else {
            PathBuf::from(&change.name)
        };
        if change.after.len() > Limits::default().file_bytes {
            return Err(Failure::new("Edited chapter exceeds input limit"));
        }
        files.push(Pending::stage(path, change.before.as_bytes(), change.after.as_bytes())?);
    }
    for file in &files {
        file.check()?;
    }
    for file in files {
        file.publish(report, "file")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn concurrent_changes_are_not_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("story.md");
        fs::write(&path, b"old").unwrap();
        let pending = Pending::stage(path.clone(), b"old", b"new").ok().unwrap();
        assert!(pending.check().is_ok());
        fs::write(&path, b"abc").unwrap();
        let mut report = Report::new("import-docx");
        assert!(pending.publish(&mut report, "file").is_err());
        assert_eq!(fs::read(&path).unwrap(), b"abc");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
        assert!(report.data["outputs"].as_array().unwrap().is_empty());
    }
}
