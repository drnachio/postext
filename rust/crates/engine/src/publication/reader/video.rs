//! Films that play in an EPUB and in the page of a course. A sheet of paper
//! and a page of HTML in one file show the still, with a link to the film.
use super::{Reader, Xml};
use crate::{
    Document, Medium, Result,
    vdt::{Image, Object},
};
use std::fmt::Write;

/// A film starts, and the others stop unless they play together.
pub(super) const SCRIPT: &str = include_str!("video.js");

/// Where a page finds the film of a picture, if it can play it. A film of
/// another service and a playlist have no address that a browser can play.
pub(super) fn address(doc: &Document, img: &Image, medium: Medium) -> Option<String> {
    let video = img.video.as_ref().filter(|_| matches!(medium, Medium::Scorm | Medium::Epub))?;
    if video.source.as_ref() != "file" || video.mime_type.is_some_and(|kind| !kind.starts_with("video/")) {
        return None;
    }
    if let Some(id) = video.file_id.as_deref().filter(|id| medium == Medium::Epub && !doc.lacks(id)) {
        return Some(format!("../{}", carried(id)));
    }
    video.link.as_deref().filter(|link| crate::publication::book::external(link)).map(str::to_owned)
}

/// The place in the book of a film that comes with the project.
fn carried(id: &str) -> String {
    let mut path = "media/".to_owned();
    for c in id.chars() {
        // Two names stay two: "a b" and "a-b".
        match c {
            c if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') => path.push(c),
            c => path.push_str(&format!("_{:x}", c as u32)),
        }
    }
    path
}

/// Whether a page has films that must not play at once.
pub(super) fn coordinated(page: &str) -> bool {
    let films = || page.match_indices("<video ").filter_map(|(at, _)| page[at..].split('>').next());
    films().count() > 1 && films().any(|tag| !tag.contains(" data-pt-alongside="))
}

/// A film that the book has or asks for.
pub(super) struct Film {
    pub href: String,
    pub mime: &'static str,
    /// The file of the project.
    pub file: Option<String>,
}

impl Reader<'_> {
    /// The films of the pages of an EPUB, each once.
    pub(super) fn films(&self) -> Vec<Film> {
        let doc = self.book.view.document();
        let mut out: Vec<Film> = vec![];
        for item in &self.book.items {
            let Some(Object::Image(img)) = item.read.first.object.as_deref() else { continue };
            let Some(url) = address(doc, img, self.medium) else { continue };
            let Some(video) = &img.video else { continue };
            let own = url.strip_prefix("../");
            let href = own.unwrap_or(&url).to_owned();
            if !out.iter().any(|film| film.href == href) {
                let file = video.file_id.as_deref().filter(|_| own.is_some()).map(str::to_owned);
                out.push(Film { href, mime: video.mime_type.unwrap_or("video/mp4"), file });
            }
        }
        out
    }

    /// The player, with the file of its still and the style of its place.
    pub(super) fn film(&self, out: &mut String, img: &Image, poster: Option<&str>, style: &str) -> Result<()> {
        let doc = self.book.view.document();
        let Some((video, link)) = img.video.as_ref().zip(address(doc, img, self.medium)) else { return Ok(()) };
        let link = link.as_str();
        let alt = Some(self.book.alternative(img)).filter(|alt| !alt.trim().is_empty()).unwrap_or("Video");
        let player = &video.player;
        write!(out, r#"<video src="{}{}""#, Xml(link), video.media_fragment())?;
        for (name, set) in [
            ("controls", player.controls),
            ("autoplay", player.autoplay),
            ("muted", player.autoplay || player.muted),
            ("loop", player.looping),
            ("playsinline", true),
            ("data-pt-alongside", !player.exclusive),
        ] {
            if set {
                write!(out, r#" {name}="{name}""#)?;
            }
        }
        write!(out, r#" preload="{}""#, player.preload)?;
        if let Some(poster) = poster {
            write!(out, r#" poster="{}""#, Xml(poster))?;
        }
        if !style.is_empty() {
            write!(out, r#" style="{style}""#)?;
        }
        write!(out, r#" aria-label="{}">"#, Xml(alt))?;
        // A link cannot leave the pages of a book for one of its files.
        if link.starts_with("../") {
            write!(out, "{}</video>", Xml(alt))?;
        } else {
            write!(out, r#"<a href="{}">{}</a></video>"#, Xml(link), Xml(alt))?;
        }
        Ok(())
    }
}
