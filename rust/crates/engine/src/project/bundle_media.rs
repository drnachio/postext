//! Compact project declarations and expanded editor resources have different
//! ownership of playback files and posters. Resolve only on explicit request.
use super::{
    Document, Resource,
    entries::{bitmap, video_format},
    files::{Files, path},
};
use crate::{CancellationToken, Diagnostic, Error, Result};
use std::sync::Arc;

impl Document {
    /// Resolve file declarations in the selected edition of a compact
    /// `preset.json` before composition. The original manifest remains
    /// available for saving. Call once after opening a bundle or folder.
    ///
    /// A missing declared bitmap or SVG is an [Error::Resource], even for
    /// an unused item. A missing file on an explicit video is a warning.
    /// Only a declared, available top-level poster supplies the still image.
    /// Indexed providers can verify presence without reading the artwork.
    /// Pixel decoding and ZIP payload checks occur on first use.
    ///
    /// Skip this step when supplying expanded editor objects or a provider
    /// which intends to resolve missing files later.
    pub fn resolve_bundle_media(self) -> Result<Self> {
        self.resolve_bundle_media_with(&CancellationToken::new())
    }

    /// Cancellable form of [Self::resolve_bundle_media]. The input can be
    /// cloned cheaply before calling to retain the deferred edition.
    pub fn resolve_bundle_media_with(mut self, cancel: &CancellationToken) -> Result<Self> {
        cancel.check()?;
        if self.project.bundle_media || self.project.resources.is_empty() {
            return Ok(self);
        }
        let project = Arc::make_mut(&mut self.project);
        for item in Arc::make_mut(&mut project.resources) {
            cancel.check()?;
            item.resolve_media(&project.files, &mut project.diagnostics)?;
        }
        project.bundle_media = true;
        project.content_review.take();
        project.type_patches.take();
        #[cfg(feature = "raster")]
        project.svg_text_files.take();
        if self.glossary.get().is_some() {
            self.glossary = Default::default();
        }
        Ok(self)
    }
}

fn available(files: &Files, file: &str) -> Result<bool> {
    match files.check_member(file) {
        Ok(()) => Ok(true),
        Err(Error::Resource(_)) => Ok(false),
        Err(other) => Err(other),
    }
}

impl Resource {
    fn resolve_media(&mut self, files: &Files, warnings: &mut Vec<Diagnostic>) -> Result<()> {
        let file = self.spec["file"].as_str().filter(|s| !s.is_empty());
        let declared = self.spec["kind"] == "video";
        let inferred = file.and_then(video_format).is_some();
        if let Some(name) = file {
            if declared {
                if !available(files, name)? {
                    warnings.push(Diagnostic::warning(
                        "bundle-video",
                        format!("{}: video \"{name}\" not found, ignored", self.id()),
                    ));
                }
            } else if inferred
                || bitmap(name).is_some()
                || name.rsplit_once('.').is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("svg"))
                || matches!(self.spec["kind"].as_str(), Some("bitmap" | "svg"))
            {
                files.check_member(name)?;
            }
        }
        if !declared && !inferred {
            return Ok(());
        }
        if declared && let Some(poster) = self.spec["poster"].as_str().filter(|s| !s.is_empty()) {
            path(poster)?;
            if bitmap(poster).is_none() || !available(files, poster)? {
                warnings.push(Diagnostic::warning(
                    "bundle-poster",
                    format!("{}: poster \"{poster}\" not found or not a picture, ignored", self.id()),
                ));
                self.spec.as_object_mut().unwrap().shift_remove("poster");
            }
        }
        // Untrusted editor-only identities cannot override the compact
        // declaration, even if an attachment happens to have that name.
        if let Some(video) = self.spec.get_mut("video").and_then(|v| v.as_object_mut()) {
            video.shift_remove("fileId");
            video.shift_remove("poster");
        }
        Ok(())
    }
}
