//! Native artwork and playback attributes for a video on a composed sheet.
//! All overlay positions are local to the visible poster, after cropping.
#[cfg(feature = "publication")]
mod exchange;
mod fit;

use crate::{Color, PathElement, Point, Rect, media::qr::Symbol};
use fit::Placement;
use std::sync::Arc;

/// Resolved player policy after resource overrides. Autoplay also requires
/// a muted player, even if the authored mute flag is false.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "publication", derive(serde::Serialize), serde(rename_all = "camelCase"))]
pub struct VideoPlayer {
    /// Show controls.
    pub controls: bool,
    /// Offer download where supported.
    pub download: bool,
    /// Allow full-screen playback.
    pub fullscreen: bool,
    /// Offer speed control.
    pub playback_rate: bool,
    /// Allow picture in picture.
    pub picture_in_picture: bool,
    /// Allow external playback.
    pub remote_playback: bool,
    /// Request automatic start.
    pub autoplay: bool,
    /// Request silent playback.
    pub muted: bool,
    /// Restart at the end.
    #[cfg_attr(feature = "publication", serde(rename = "loop"))]
    pub looping: bool,
    /// Pause other players while this one plays.
    pub exclusive: bool,
    /// File preloading preference (none, metadata or auto).
    pub preload: Arc<str>,
    /// Prefer the service's privacy-enhanced mode.
    pub privacy: bool,
}

/// Shape of a video play control.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PlayShape {
    /// Triangle inside a disc.
    Circle,
    /// Triangle inside a rounded rectangle.
    Rounded,
    /// Outlined triangle with no plate.
    Triangle,
}

/// Resolved screen ink and original spelling in the interchange tree.
#[derive(Clone, Debug, PartialEq)]
pub struct VideoInk {
    /// Screen appearance before applying the play mark's opacity.
    pub color: Color,
    /// Hexadecimal value from the resolved configuration.
    pub hex: Arc<str>,
}

/// Geometry of the play control relative to the poster.
#[derive(Clone, Debug, PartialEq)]
pub struct PlayMark {
    /// Position within the image.
    pub rect: Rect,
    /// Kind of control.
    pub shape: PlayShape,
    /// Triangle fill.
    pub color: VideoInk,
    /// Disc, rounded rectangle or outline colour.
    pub background: VideoInk,
    /// Authored opacity in 0..=1.
    pub background_opacity: f64,
    pub(crate) plate: Arc<[PathElement]>,
    pub(crate) arrow: [PathElement; 4],
    placement: Placement,
}

impl PlayMark {
    /// Triangle vertices relative to the control's top left.
    pub fn triangle(&self) -> [Point; 3] {
        let bare = self.shape == PlayShape::Triangle;
        let h = self.rect.height * if bare { 0.9 } else { 0.42 };
        let w = h * 0.866;
        let x = self.rect.width / 2. + w * if bare { 0.05 } else { 0.12 };
        let y = self.rect.height / 2.;
        [Point::new(x - w / 2., y - h / 2.), Point::new(x + w / 2., y), Point::new(x - w / 2., y + h / 2.)]
    }
    /// Background ink after applying the poster's opacity policy.
    pub fn background_ink(&self) -> Color {
        let mut c = self.background.color;
        if self.background.hex.len() == 7 && self.background_opacity < 1. {
            c.a = (self.background_opacity * 255.).round() as u8;
        }
        c
    }
}

/// A positioned code. The underlying matrix can be shared at several sizes.
#[derive(Clone, Debug, PartialEq)]
pub struct VideoQr {
    /// Plate including the quiet zone.
    pub rect: Rect,
    /// Encoded watch address.
    pub text: Arc<str>,
    /// Bit-packed modules before scaling.
    pub symbol: Arc<Symbol>,
    /// Light modules on each side.
    pub quiet_zone: u8,
    /// Module side in layout pixels.
    pub module_size: f64,
    /// Dark ink.
    pub color: VideoInk,
    /// Light ink, including the quiet zone.
    pub background: VideoInk,
    /// Resolved corner radius.
    pub radius: f64,
    pub(crate) plate: Arc<[PathElement]>,
    placement: Placement,
    requested_radius: f64,
}

impl VideoQr {
    /// Horizontal dark runs relative to the plate, including the quiet-zone offset.
    pub fn runs(&self) -> impl Iterator<Item = Rect> + '_ {
        let m = self.module_size;
        let off = f64::from(self.quiet_zone) * m;
        self.symbol
            .runs()
            .map(move |run| Rect::new(off + run.x as f64 * m, off + run.y as f64 * m, run.width as f64 * m, m))
    }
}

/// A video's publication targets, playback settings and static artwork.
/// Playback belongs to a consumer. Inspecting this value never loads the movie.
#[derive(Clone, Debug, PartialEq)]
pub struct Video {
    /// Authored source, normally file, youtube or vimeo.
    pub source: Arc<str>,
    /// Landing page or self-hosted web address encoded in the printed symbol.
    pub link: Option<Arc<str>>,
    /// Provider URL for a recognized service, separate from the landing page.
    pub embed_url: Option<Arc<str>>,
    /// Playback asset, distinct from [super::Image::file] on the poster.
    pub file_id: Option<Arc<str>>,
    /// Type of a self-hosted video or playlist.
    pub mime_type: Option<&'static str>,
    /// Explicit nonzero starting time in seconds.
    pub start: Option<f64>,
    /// Explicit nonzero ending time in seconds.
    pub end: Option<f64>,
    /// Resolved playback policy.
    pub player: VideoPlayer,
    /// Offer the landing page on activation of the poster.
    pub link_poster: bool,
    /// Requested HTML presentation (player or poster).
    pub html: Arc<str>,
    /// Position, shape and colours of the play control.
    pub play_mark: Option<PlayMark>,
    /// Printable code if enabled and the address fits.
    pub qr: Option<VideoQr>,
}

impl Video {
    /// Link attached to the visible poster, respecting the edition's policy.
    pub fn poster_link(&self) -> Option<&str> {
        self.link.as_deref().filter(|_| self.link_poster)
    }
    /// Temporal media fragment for a self-hosted file, or an empty string.
    pub fn media_fragment(&self) -> String {
        match (self.start, self.end) {
            (None, None) => String::new(),
            (Some(start), None) => format!("#t={start}"),
            (start, Some(end)) => format!("#t={},{end}", start.unwrap_or(0.)),
        }
    }
}
