//! Build-local parameters. A preview or chapter export cannot silently
//! remove content from a project when the author saves their next edit.
use super::{BTreeSet, Chapter, Document, Error, OnceLock, Resource, Result, Sequence, Value};

impl Document {
    /// Validated relative paths in the complete project, in byte order.
    /// Requires a provider that can enumerate its files. Does not read assets.
    pub fn file_names(&self) -> Result<BTreeSet<String>> {
        let mut paths = self.project.files.paths()?;
        if self.project.synthetic {
            paths.insert("preset.json".into());
            paths.extend(self.chapters().chain(self.project.retained.iter()).map(|chapter| chapter.file.to_string()));
        }
        Ok(paths)
    }

    /// Build a revision using a replacement for the **resolved** settings.
    /// Start from [Document::config] to retain version pins and localization.
    /// The project manifest, resource and font declarations remain unchanged.
    /// This override is temporary and is not included in [Document::to_bundle].
    pub fn with_config(&self, config: Value) -> Result<Self> {
        if !config.is_object() {
            return Err(Error::Configuration("expected an object".into()));
        }
        if &config == self.config() {
            return Ok(self.clone());
        }
        let mut project = (*self.project).clone();
        project.config = config.into();
        project.styles = OnceLock::new();
        project.unknown_keys = OnceLock::new();
        project.settings = OnceLock::new();
        project.content_review = OnceLock::new();
        project.type_patches = OnceLock::new();
        Ok(Self {
            project: project.into(),
            chapters: self.chapters.clone(),
            revision: self.revision + 1,
            glossary: Default::default(),
        })
    }

    /// The state this book takes from a longer one that it continues, as its
    /// manifest gives it. None for a book that starts at its own beginning.
    pub fn start(&self) -> Option<crate::BookStart> {
        crate::BookStart::read(&self.metadata()["start"])
    }

    /// Build a revision that starts there. As with [Document::with_config],
    /// a save keeps the start that the manifest gives.
    pub fn with_start(&self, start: Option<&crate::BookStart>) -> Self {
        if self.start().as_ref() == start {
            return self.clone();
        }
        let mut project = (*self.project).clone();
        project.styles = OnceLock::new();
        match start {
            Some(start) => project.meta["start"] = start.to_value(),
            None => drop(project.meta.as_object_mut().and_then(|m| m.shift_remove("start"))),
        }
        Self {
            project: project.into(),
            chapters: self.chapters.clone(),
            revision: self.revision + 1,
            glossary: Default::default(),
        }
    }

    /// The settings and faces of the project with one resource and one
    /// chapter that shows it. Not a book to save.
    pub(crate) fn with_only_resource(&self, config: Value, spec: Value) -> Self {
        // A quote would end the attribute that names the resource.
        let id = spec["id"].as_str().unwrap_or_default().replace(['"', '\n', '\r', '}'], "'");
        let mut project = (*self.project).clone();
        project.config = config.into();
        project.styles = OnceLock::new();
        project.unknown_keys = OnceLock::new();
        project.settings = OnceLock::new();
        project.content_review = OnceLock::new();
        project.type_patches = OnceLock::new();
        project.overlays.clear();
        project.retained = Default::default();
        project.originals = None;
        project.resource_map = [(id.clone(), 0)].into();
        let text = format!("::resource{{id=\"{id}\"}}\n");
        let mut resource = Resource { spec, codes: None };
        resource.spec["id"] = id.into();
        project.resources = vec![resource].into();
        #[cfg(feature = "raster")]
        project.svg_text_files.take();
        Self::assemble(project, vec![Chapter::new("chapters/picture.md", "", text)])
    }

    /// Supply the drawn systems of the music scores. The layout looks
    /// them up by their source, see [crate::Snapshot::score_requests].
    /// They replace any given before and are not part of the project.
    pub fn with_engravings(&self, engravings: impl Into<std::sync::Arc<[crate::Engraving]>>) -> Self {
        let mut project = (*self.project).clone();
        project.engravings = engravings.into();
        Self {
            project: project.into(),
            chapters: self.chapters.clone(),
            revision: self.revision + 1,
            glossary: self.glossary.clone(),
        }
    }
    /// What the longer book gives, if this document is a part of one.
    pub fn context(&self) -> Option<&std::sync::Arc<crate::BookContext>> {
        self.project.context.as_ref()
    }

    /// Build a revision with what a longer book gives to this part of it. As
    /// with [Document::with_start], a save leaves it out.
    pub fn with_context(&self, context: Option<crate::BookContext>) -> Self {
        self.clone().into_context(context)
    }
    /// The same for a document that nothing else uses, without a copy of its
    /// settings.
    pub fn into_context(mut self, context: Option<crate::BookContext>) -> Self {
        let project = std::sync::Arc::make_mut(&mut self.project);
        let context = context.filter(|c| !c.is_empty());
        project.context = context.map(|new| match &project.context {
            Some(old) => new.sharing(old).into(),
            None => new.into(),
        });
        self.revision += 1;
        self.glossary = Default::default();
        self
    }
    /// Both of them in one revision, or this one if they are what it has.
    pub(crate) fn placed(&self, start: Option<&crate::BookStart>, context: Option<crate::BookContext>) -> Self {
        let same = match (self.context(), &context) {
            (Some(old), Some(new)) => new.same(old),
            (old, new) => old.is_none() && new.as_ref().is_none_or(|c| c.is_empty()),
        };
        let mut out = self.with_start(start);
        if !same {
            out = out.with_context(context);
        }
        out.revision = out.revision.min(self.revision + 1);
        out
    }
    /// Drawings supplied for the music scores.
    pub fn engravings(&self) -> &[crate::Engraving] {
        &self.project.engravings
    }

    /// Override selected top-level front matter fields for one chapter.
    /// The mapping travels with the chapter across selections and edits.
    /// Values supplied this way have no authored source range. As with
    /// [Document::with_config], saving the project retains the original
    /// chapter bytes. An empty object removes the override.
    pub fn with_chapter_metadata(&self, index: usize, fields: Value) -> Result<Self> {
        let file = &self.chapter(index).ok_or(Error::InvalidPosition)?.file;
        let values =
            fields.as_object().ok_or_else(|| Error::Configuration("chapter metadata must be a mapping".into()))?;
        if self.project.overlays.get(file).map_or_else(|| values.is_empty(), |v| v.as_ref() == &fields) {
            return Ok(self.clone());
        }
        let mut project = (*self.project).clone();
        if values.is_empty() {
            project.overlays.remove(file);
        } else {
            project.overlays.insert(file.clone(), fields.into());
        }
        Ok(Self {
            project: project.into(),
            chapters: self.chapters.clone(),
            revision: self.revision + 1,
            glossary: Default::default(),
        })
    }
    /// Build-local overrides, independent of the chapter's Markdown.
    pub fn chapter_metadata(&self, index: usize) -> Option<&Value> {
        self.project.overlays.get(&self.chapter(index)?.file).map(|v| v.as_ref())
    }

    /// Compose only the given zero-based chapters of this revision, in
    /// the specified order. Each chapter may appear once. Source positions
    /// in the new revision refer to this order. A save still preserves all
    /// the chapters in their original order, including their latest edits.
    pub fn select_chapters(&self, indices: &[usize]) -> Result<Self> {
        let keep: BTreeSet<_> = indices.iter().copied().collect();
        if indices.is_empty() || indices.len() != keep.len() || keep.last().is_some_and(|&i| i >= self.chapter_count())
        {
            return Err(Error::InvalidPosition);
        }
        if indices.iter().copied().eq(0..self.chapter_count()) {
            return Ok(self.clone());
        }
        let mut project = (*self.project).clone();
        // The book is the same one without its first chapter, whose front
        // matter names it.
        if !keep.contains(&0)
            && let Some(name) = self.named_by_front_matter()
        {
            project.meta["identifier"] = name;
        }
        // Where the book starts is where its first chapter does.
        if indices[0] != 0
            && let Some(meta) = project.meta.as_object_mut()
            && meta.shift_remove("start").is_some()
        {
            project.styles = OnceLock::new();
        }
        let omitted = self.chapters().enumerate().filter(|(i, _)| !keep.contains(i)).map(|(_, c)| c);
        project.retained = project.retained.iter().chain(omitted).cloned().collect();
        let chapters = Sequence::from_items(indices.iter().map(|&i| {
            let chapter = self.chapter(i).unwrap();
            (chapter.clone(), chapter.source.len())
        }));
        Ok(Self { project: project.into(), chapters, revision: self.revision + 1, glossary: Default::default() })
    }
}

impl Document {
    fn named_by_front_matter(&self) -> Option<Value> {
        let first = self.chapter(0)?;
        let front = crate::markup::front::read(0, &first.source.text(), &mut vec![]);
        ["isbn", "identifier"].iter().map(|key| &front.metadata[key]).find(|v| !v.is_null()).cloned()
    }
}

impl Chapter {
    /// Conventional project file identifier for a title, preserving letters
    /// and numbers of all scripts. Returns an empty string for symbols alone.
    pub fn slug(title: &str) -> String {
        use unicode_normalization::UnicodeNormalization;
        use unicode_properties::{GeneralCategoryGroup, UnicodeGeneralCategory};
        let mut slug = String::new();
        let mut gap = false;
        for c in title
            .nfkd()
            .filter(|c| c.general_category_group() != GeneralCategoryGroup::Mark)
            .collect::<String>()
            .to_lowercase()
            .chars()
        {
            if matches!(c.general_category_group(), GeneralCategoryGroup::Letter | GeneralCategoryGroup::Number) {
                if gap && !slug.is_empty() {
                    slug.push('-');
                }
                gap = false;
                slug.push(c);
            } else {
                gap = true;
            }
        }
        slug
    }
    /// The first level-one ATX heading outside a fenced code example, or
    /// a numbered placeholder. The ordinal starts at one.
    pub fn title_from(markdown: &str, ordinal: usize) -> String {
        let mut fenced = false;
        for line in markdown.lines() {
            if line.trim_start().starts_with("```") || line.trim_start().starts_with("~~~") {
                fenced = !fenced;
            }
            if fenced {
                continue;
            }
            if let Some(title) = line.strip_prefix('#').filter(|s| s.starts_with(char::is_whitespace)) {
                let title = title.trim().trim_end_matches('#').trim();
                let title = title.strip_suffix('}').and_then(|s| s.rsplit_once('{')).map_or(title, |(t, _)| t);
                let text = title.replace(['*', '_', '`', '\\'], "");
                if !text.trim().is_empty() {
                    return text.trim().to_owned();
                }
            }
        }
        format!("Chapter {ordinal}")
    }
}
