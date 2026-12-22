//! Playback addresses never request the service or the movie.
use super::{Address, file_url, parameter, parse, whitespace};
use crate::vdt::{Video, VideoPlayer};
use serde_json::Value;
use std::borrow::Cow;
use std::fmt::Write;
use std::sync::Arc;

impl VideoPlayer {
    fn resolve(local: &Value, base: &Value) -> Self {
        let get = |key: &str| local.get(key).filter(|v| !v.is_null()).unwrap_or(&base[key]);
        let yes = |key| get(key).as_bool().unwrap_or(true);
        Self {
            controls: yes("controls"),
            download: yes("download"),
            fullscreen: yes("fullscreen"),
            playback_rate: yes("playbackRate"),
            picture_in_picture: yes("pictureInPicture"),
            remote_playback: yes("remotePlayback"),
            autoplay: get("autoplay") == true,
            muted: get("muted") == true,
            looping: get("loop") == true,
            exclusive: yes("exclusive"),
            preload: get("preload").as_str().unwrap_or("metadata").into(),
            privacy: yes("privacy"),
        }
    }
}

fn mime_type(v: &Value, url: &str) -> &'static str {
    let explicit = v["format"].as_str().filter(|s| !s.is_empty());
    let path = url.trim_matches(whitespace).split(['?', '#']).next().unwrap_or_default();
    let path = path.split_once("://").map_or(path, |(_, rest)| rest.split_once('/').map_or("", |(_, p)| p));
    let ext = explicit.or_else(|| path.rsplit_once('.').map(|(_, e)| e)).unwrap_or("");
    if ext.eq_ignore_ascii_case("m3u8") || explicit.is_some_and(|x| x.eq_ignore_ascii_case("hls")) {
        "application/vnd.apple.mpegurl"
    } else if ext.eq_ignore_ascii_case("webm") {
        "video/webm"
    } else if ext.eq_ignore_ascii_case("ogg") || ext.eq_ignore_ascii_case("ogv") {
        "video/ogg"
    } else if ext.eq_ignore_ascii_case("mov") {
        "video/quicktime"
    } else {
        "video/mp4"
    }
}

fn seconds(mut s: &str) -> Option<f64> {
    let number = |s: &str| s.bytes().all(|c| c.is_ascii_digit()).then(|| s.parse::<f64>().ok()).flatten();
    if let Some(value) = number(s) {
        return value.is_finite().then_some(value);
    }
    let mut total = 0.;
    for (unit, factor) in [('h', 3600.), ('m', 60.), ('s', 1.)] {
        if let Some((n, rest)) = s.split_once(unit) {
            total += number(n)? * factor;
            s = rest;
        }
    }
    (s.is_empty() && total.is_finite()).then_some(total)
}

impl Address<'_> {
    fn time(&self) -> Option<f64> {
        let fragment =
            || self.fragment.split('&').find_map(|s| s.strip_prefix("t=").filter(|s| !s.is_empty())).and_then(seconds);
        let t = if self.provider == "vimeo" {
            fragment()
        } else if let Some(t) = parameter(self.query, "t").or_else(|| parameter(self.query, "start")) {
            seconds(&t)
        } else if !self.short {
            fragment()
        } else {
            None
        };
        t.filter(|n| *n != 0.)
    }

    fn share_code(&self) -> Option<Cow<'_, str>> {
        if self.provider != "vimeo" {
            return None;
        }
        parameter(self.query, "h").or_else(|| self.suffix.map(Cow::Borrowed)).filter(|s| !s.is_empty())
    }

    fn watch(&self, code: Option<&str>, time: Option<f64>) -> String {
        let mut out = if self.provider == "youtube" {
            format!("https://youtu.be/{}", self.id)
        } else {
            format!("https://vimeo.com/{}", self.id)
        };
        if let Some(code) = code {
            out.push('/');
            out.push_str(code);
        }
        if let Some(t) = time.filter(|n| *n != 0.) {
            if self.provider == "youtube" {
                write!(out, "?t={t}").unwrap();
            } else {
                write!(out, "#t={t}s").unwrap();
            }
        }
        out
    }

    fn embed(&self, p: &VideoPlayer, code: Option<&str>, start: Option<f64>, end: Option<f64>) -> String {
        let youtube = self.provider == "youtube";
        let mut out = if youtube {
            let host = if p.privacy { "www.youtube-nocookie.com" } else { "www.youtube.com" };
            format!("https://{host}/embed/{}?", self.id)
        } else {
            format!("https://player.vimeo.com/video/{}?", self.id)
        };
        if let Some(hash) = code {
            out.push_str("h=");
            for b in hash.bytes() {
                match b {
                    b' ' => out.push('+'),
                    b'*' | b'-' | b'.' | b'_' | b'0'..=b'9' | b'a'..=b'z' | b'A'..=b'Z' => out.push(b as char),
                    _ => write!(out, "%{b:02X}").unwrap(),
                }
            }
            out.push('&');
        }
        if !p.controls {
            out.push_str("controls=0&");
        }
        if p.autoplay {
            out.push_str("autoplay=1&");
        }
        if p.autoplay || p.muted {
            out.push_str(if youtube { "mute=1&" } else { "muted=1&" });
        }
        if p.looping {
            out.push_str("loop=1&");
            if youtube {
                write!(out, "playlist={}&", self.id).unwrap();
            }
        }
        if youtube {
            if !p.fullscreen {
                out.push_str("fs=0&");
            }
            out.push_str("rel=0&playsinline=1");
            if let Some(t) = start {
                write!(out, "&start={}", t.floor()).unwrap();
            }
            if let Some(t) = end {
                write!(out, "&end={}", t.floor()).unwrap();
            }
        } else {
            if p.privacy {
                out.push_str("dnt=1&");
            }
            if !p.picture_in_picture {
                out.push_str("pip=0&");
            }
            if !p.playback_rate {
                out.push_str("speed=0&");
            }
            out.push_str("playsinline=1");
            if let Some(t) = start {
                write!(out, "#t={}s", t.floor()).unwrap();
            }
        }
        out
    }
}

impl Video {
    pub(crate) fn targets(v: &Value, style: &Value) -> Self {
        let source = v["source"].as_str().unwrap_or("file");
        let file = source == "file";
        let url = v["url"].as_str().unwrap_or_default();
        let player = VideoPlayer::resolve(&v["player"], &style["player"]);
        let explicit = v["start"].as_f64();
        let start = explicit.filter(|n| *n != 0.);
        let end = v["end"].as_f64().filter(|n| *n != 0.);
        let parsed = if file { None } else { parse(url).filter(|a| a.provider == source) };
        let (link, embed_url) = if let Some(address) = parsed {
            let hash = address.share_code();
            let time = address.time();
            // The authored zero overrides a URL offset in the watch link.
            // A player only receives explicitly nonzero range entries.
            (
                Some(Arc::from(address.watch(hash.as_deref(), explicit.or(time)))),
                Some(Arc::from(address.embed(&player, hash.as_deref(), start.or(time), end))),
            )
        } else {
            (file_url(url).map(Arc::from), None)
        };
        let file_id = v["fileId"].as_str().filter(|k| file && !k.is_empty()).map(Arc::from);
        let mime_type = (file && (file_id.is_some() || link.is_some())).then(|| mime_type(v, url));
        Self {
            link_poster: style["linkPoster"] != false && link.is_some(),
            source: source.into(),
            link,
            embed_url,
            file_id,
            mime_type,
            start,
            end,
            player,
            html: style["html"].as_str().unwrap_or("player").into(),
            play_mark: None,
            qr: None,
        }
    }
}
