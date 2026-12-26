//! Materialise one existing VDTResourceVideo only when a consumer asks for it.
use super::{PlayShape, Video, VideoPlayer};
use serde_json::{Value, json};

fn rect(r: crate::Rect) -> Value {
    json!({"x":r.x,"y":r.y,"width":r.width,"height":r.height})
}

fn player(p: &VideoPlayer) -> Value {
    json!({"controls":p.controls,"download":p.download,"fullscreen":p.fullscreen,"playbackRate":p.playback_rate,
        "pictureInPicture":p.picture_in_picture,"remotePlayback":p.remote_playback,"autoplay":p.autoplay,
        "muted":p.muted,"loop":p.looping,"exclusive":p.exclusive,"preload":&*p.preload,"privacy":p.privacy})
}

impl Video {
    /// Project this single video to the existing exchange representation.
    /// This allocates one string per QR row. Native callers can use
    /// [super::VideoQr::runs] directly and avoid this conversion.
    pub fn exchange(&self) -> Value {
        let mut out = json!({"source":&*self.source,"player":player(&self.player),"linkPoster":self.link_poster,
            "html":&*self.html});
        for (k, v) in [
            ("link", self.link.as_deref()),
            ("embedUrl", self.embed_url.as_deref()),
            ("fileId", self.file_id.as_deref()),
            ("mimeType", self.mime_type),
        ] {
            if let Some(value) = v {
                out[k] = value.into();
            }
        }
        if let Some(start) = self.start {
            out["start"] = start.into();
        }
        if let Some(end) = self.end {
            out["end"] = end.into();
        }
        if let Some(p) = &self.play_mark {
            let shape = match p.shape {
                PlayShape::Circle => "circle",
                PlayShape::Rounded => "rounded",
                PlayShape::Triangle => "triangle",
            };
            out["playMark"] = json!({"rect":rect(p.rect),"shape":shape,"color":&*p.color.hex,"background":&*p.background.hex,"backgroundOpacity":p.background_opacity});
        }
        if let Some(q) = &self.qr {
            let n = q.symbol.size();
            let rows = (0..n)
                .map(|y| (0..n).map(|x| if q.symbol.dark(x, y) { '1' } else { '0' }).collect::<String>())
                .collect::<Vec<_>>();
            out["qr"] = json!({"rect":rect(q.rect),"text":&*q.text,"size":n,"rows":rows,"quietZone":q.quiet_zone,
                "moduleSize":q.module_size,"color":&*q.color.hex,"background":&*q.background.hex,"radius":q.radius});
        }
        out
    }
}
