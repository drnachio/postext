//! Inspect declared print size without reopening image data. Embedded
//! resolution can guide layout, but only an author or numeric document
//! choice expresses the intended print width for this warning.
use super::{MediaChange, MediaNotice};
use crate::{CancellationToken, Result, Snapshot, vdt::Object};
use std::collections::BTreeSet;

impl Snapshot {
    pub(super) fn print_sizes(&self, cancel: &CancellationToken, out: &mut Vec<MediaNotice>) -> Result<()> {
        let style = self.styles();
        let policy = &style.settings["layout"]["bitmapResolution"];
        let mut seen = BTreeSet::new();
        for page in self.pages() {
            cancel.check()?;
            if page.composed.is_some() {
                continue;
            }
            for f in page.fragments.iter() {
                let Some(Object::Image(img)) = f.object.as_deref() else {
                    continue;
                };
                if img.video.is_some() || f.transform.0[1] != 0. || f.parent.is_some() || f.hidden {
                    continue;
                }
                let Some(key) = &f.anchor else {
                    continue;
                };
                let slot = f.bounds.width;
                let width = img.bounds.width;
                if width < slot - 1. || page.content.width < slot * 1.25 {
                    continue;
                }
                let Some(resource) = self.document().resource(key) else {
                    continue;
                };
                let authored = &resource.metadata()["placement"]["width"];
                if authored.as_f64().is_some_and(|x| x > 0. && x < 1.)
                    || (matches!(authored["unit"].as_str(), Some("mm" | "cm" | "in" | "pt"))
                        && authored["value"].as_f64().is_some_and(|x| x > 0.))
                {
                    continue;
                }
                let Some(print) = resource.print_width(policy, style.page.dpi, img.intrinsic) else {
                    continue;
                };
                let scale = width / print;
                if scale >= 0.5 || !seen.insert((f.block.chapter, key.as_ref())) {
                    continue;
                }
                let Some(source) = self.fragment_source(f) else {
                    continue;
                };
                out.push(MediaNotice {
                    resource: key.clone(),
                    page: Some(page.index),
                    source,
                    change: MediaChange::PictureBelowPrintSize {
                        scale: (scale * 1000.).round() / 1000.,
                        print_width_px: print.round() as usize,
                        width_px: width.round() as usize,
                        page_width_px: page.content.width.round() as usize,
                    },
                });
            }
        }
        Ok(())
    }
}
