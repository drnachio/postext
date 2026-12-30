//! The chapters of a book opened one after another, each as a project.
use super::{
    Arc, CONFIG_VERSION, Document, Files, Limits, Manifest, OnceLock, OpenOptions, ResourceProvider, Result, Value,
    locale,
};
use std::ops::Range;

/// Opens projects as [OpenOptions::from_provider] does. One whose manifest
/// says the same as that of the project before, but for the place where the
/// book starts, shares its settings and is not read again.
#[derive(Default)]
pub struct ProjectReader(Option<(OpenOptions, Document)>);

impl ProjectReader {
    /// Open a project with these options.
    pub fn open(&mut self, options: OpenOptions, provider: Arc<dyn ResourceProvider>) -> Result<Document> {
        let last = self.0.take().filter(|(old, _)| *old == options);
        let again = last.and_then(|(_, old)| options.again(&old, &provider).transpose());
        let document = again.unwrap_or_else(|| options.from_provider(provider))?;
        self.0 = Some((options, document.clone()));
        Ok(document)
    }
}

impl PartialEq for Limits {
    fn eq(&self, other: &Self) -> bool {
        let all = |l: &Self| [l.archive_bytes, l.files, l.file_bytes, l.total_bytes, l.manifest_bytes];
        all(self) == all(other)
    }
}

impl OpenOptions {
    /// The project of a provider, if only its start is not that of `old`.
    fn again(&self, old: &Document, provider: &Arc<dyn ResourceProvider>) -> Result<Option<Document>> {
        let old = &old.project;
        // The settings of an older version depend on the text, and the
        // contours of the pictures on their files.
        if old.version < CONFIG_VERSION || cfg!(feature = "raster") && !old.resources.is_empty() {
            return Ok(None);
        }
        let files = Arc::new(Files::new(provider.clone(), self.limits));
        let (now, before) = (files.read("preset.json")?, old.files.read("preset.json")?);
        let Some(start) = start(&now, &before).filter(|_| now.len() <= self.limits.manifest_bytes) else {
            return Ok(None);
        };
        let mut project = (**old).clone();
        project.meta["start"] = start.clone();
        project.manifest = Manifest { start: Some(start), whole: OnceLock::new(), ..project.manifest };
        project.files = files;
        project.type_patches = OnceLock::new();
        project.styles = OnceLock::new();
        project.content_review = OnceLock::new();
        project.project_fonts = OnceLock::new();
        let edition = locale::edition(&old.manifest.read, self.locale.as_deref());
        let chapters = self.chapters(&edition, &project.files, None, &crate::CancellationToken::new())?;
        Ok(Some(Document::assemble(project, chapters)))
    }
}

/// The start that a manifest gives, when the rest of it is that of another one.
fn start(now: &[u8], before: &[u8]) -> Option<Value> {
    let at = member(now, b"start")?;
    if now.get(..at.start) != before.get(..at.start) {
        return None;
    }
    let end = value(before, at.start)?;
    if now[at.end..] != before[end..] {
        return None;
    }
    serde_json::from_slice(&now[at]).ok().filter(Value::is_object)
}

fn blank(text: &[u8], at: usize) -> usize {
    at + text[at..].iter().take_while(|b| b.is_ascii_whitespace()).count()
}

/// Where the text in quotes that starts there ends.
fn quoted(text: &[u8], start: usize) -> Option<usize> {
    let mut at = start + 1;
    loop {
        match text.get(at)? {
            b'"' => return Some(at + 1),
            b'\\' => at += 2,
            _ => at += 1,
        }
    }
}

/// Where the value that starts there ends, in a JSON text without faults.
fn value(text: &[u8], start: usize) -> Option<usize> {
    let (mut at, mut depth) = (start, 0usize);
    loop {
        match text.get(at)? {
            b'"' => at = quoted(text, at)?,
            b'{' | b'[' => (at, depth) = (at + 1, depth + 1),
            b',' | b'}' | b']' if depth == 0 => return Some(at),
            b'}' | b']' => (at, depth) = (at + 1, depth - 1),
            _ => {
                at += 1;
                continue;
            }
        }
        if depth == 0 {
            return Some(at);
        }
    }
}

/// The value of a field of the outer record that has it once.
fn member(text: &[u8], name: &[u8]) -> Option<Range<usize>> {
    let mut found = None;
    let mut at = blank(text, 0);
    if text.get(at) != Some(&b'{') {
        return None;
    }
    loop {
        at = blank(text, at + 1);
        if text.get(at) != Some(&b'"') {
            return None;
        }
        let end = quoted(text, at)?;
        let key = &text[at + 1..end - 1];
        at = blank(text, end);
        if text.get(at) != Some(&b':') || key.contains(&b'\\') {
            return None;
        }
        at = blank(text, at + 1);
        let stop = value(text, at)?;
        if key == name && found.replace(at..stop).is_some() {
            return None;
        }
        at = blank(text, stop);
        match text.get(at)? {
            b',' => (),
            b'}' => return found,
            _ => return None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::collections::BTreeMap;

    fn files(manifest: &str, text: &str) -> Arc<dyn ResourceProvider> {
        let file = |name: &str, text: &str| (name.to_owned(), Arc::from(text.as_bytes()));
        Arc::new(BTreeMap::from([file("preset.json", manifest), file("one.md", text)]))
    }

    fn manifest(start: &Value, name: &str) -> String {
        json!({"id": "book", "name": name, "version": 2, "locale": "en", "configVersion": CONFIG_VERSION,
            "start": start, "config": {"bodyText": {"fontFamily": "A \"start\": {b}"}},
            "chapters": [{"title": "One", "file": "one.md"}]})
        .to_string()
    }

    #[test]
    fn a_chapter_after_another_reads_as_one_opened_alone() {
        let mut reader = ProjectReader::default();
        let mut shared = None;
        for (start, name, again) in [
            (json!({"pages": 4}), "Book", false),
            (json!({"pages": 12, "chapters": 2}), "Book", true),
            (json!({"pages": 12}), "Other", false),
        ] {
            let project = files(&manifest(&start, name), &format!("# {start}\n"));
            let read = reader.open(OpenOptions::default(), project.clone()).unwrap();
            let alone = OpenOptions::default().from_provider(project).unwrap();
            assert_eq!(read.manifest().to_string(), alone.manifest().to_string());
            assert_eq!((read.config(), read.metadata()), (alone.config(), alone.metadata()));
            assert_eq!(read.chapter(0).unwrap().source.text(), alone.chapter(0).unwrap().source.text());
            assert_eq!((read.start(), read.revision()), (alone.start(), alone.revision()));
            let config = read.project.config.clone();
            assert_eq!(shared.replace(config.clone()).is_some_and(|old| Arc::ptr_eq(&old, &config)), again);
        }
    }

    #[test]
    fn a_manifest_that_differs_elsewhere_or_has_faults_is_read_whole() {
        let text = |s: &str| s.as_bytes().to_vec();
        let one = text(r#"{"a":[1,{"start":2}], "start" : {"p":"}\""} ,"b":3}"#);
        assert_eq!(start(&one, &one), Some(json!({"p": "}\""})));
        for other in [
            r#"{"a":[1,{"start":3}], "start" : {"p":"}\""} ,"b":3}"#,
            r#"{"a":[1,{"start":2}], "start" : {"p":1} ,"b":4}"#,
            r#"{"a":[1,{"start":2}], "start" : 7 ,"b":3}"#,
            r#"{"a":[1,{"start":2}], "start" : {"p" ,"b":3}"#,
            r#"{"a":[1,{"start":2}], "start" : {} ,"start":3}"#,
            r#"{"b":3}"#,
            "",
        ] {
            assert_eq!(start(&text(other), &one), None, "{other}");
        }
    }
}
