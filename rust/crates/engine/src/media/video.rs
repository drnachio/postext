//! Recognition of a video reference never resolves the host or loads a player.
//! Accept a conventional watch, embed or short link, with or without a scheme.
mod targets;
use std::borrow::Cow;

pub(crate) fn file_url(s: &str) -> Option<&str> {
    let url = s.trim_matches(whitespace);
    let path = web_path(url)?;
    (!path.is_empty() && !path.contains(whitespace)).then_some(url)
}

fn whitespace(c: char) -> bool {
    c == '\u{feff}' || c.is_whitespace() && c != '\u{85}'
}

fn web_path(s: &str) -> Option<&str> {
    let (scheme, rest) = s.split_once("://")?;
    (scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http")).then_some(rest)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Address<'s> {
    pub provider: &'static str,
    pub id: Cow<'s, str>,
    pub query: &'s str,
    pub short: bool,
    pub fragment: &'s str,
    pub suffix: Option<&'s str>,
}

fn unescape(s: &str) -> Option<Cow<'_, str>> {
    if !s.contains('%') {
        return Some(Cow::Borrowed(s));
    }
    crate::project::decode_url(s, true).map(Cow::Owned)
}

pub(super) fn parameter<'a>(query: &'a str, key: &str) -> Option<Cow<'a, str>> {
    let (_, v) = query
        .split('&')
        .map(|pair| pair.split_once('=').unwrap_or((pair, "")))
        .find(|(k, _)| unescape(k).as_deref() == Some(key))?;
    if v.contains('+') { Some(Cow::Owned(unescape(&v.replace('+', " "))?.into_owned())) } else { unescape(v) }
}

pub(crate) fn parse(s: &str) -> Option<Address<'_>> {
    let input = s.trim_matches(whitespace);
    let rest = web_path(input).unwrap_or(input).trim_start_matches('/');
    let (url, fragment) = rest.split_once('#').unwrap_or((rest, ""));
    let (location, query) = url.split_once('?').unwrap_or((url, ""));
    let (authority, path) = location.split_once('/').unwrap_or((location, ""));
    let host = authority.rsplit('@').next()?;
    let host = if let Some((host, port)) = host.split_once(':') {
        if !port.is_empty() && (!port.bytes().all(|c| c.is_ascii_digit()) || port.parse::<u16>().is_err()) {
            return None;
        }
        host
    } else {
        host
    };
    let decoded = unescape(host)?;
    let host = decoded.as_ref();
    let host = host
        .split_once('.')
        .filter(|(p, _)| ["www", "m", "music"].iter().any(|v| p.eq_ignore_ascii_case(v)))
        .map_or(host, |(_, base)| base);
    let mut parts = path.split('/').filter(|s| !s.is_empty());
    let is = |name| host.eq_ignore_ascii_case(name);
    let id = if is("youtu.be") {
        Cow::Borrowed(parts.next()?)
    } else if is("youtube.com") || is("youtube-nocookie.com") {
        match parts.next() {
            None | Some("watch") => parameter(query, "v")?,
            Some("embed" | "shorts" | "live" | "v" | "e") => Cow::Borrowed(parts.next()?),
            _ => return None,
        }
    } else if is("vimeo.com") || is("player.vimeo.com") {
        let id = parts.find(|s| s.bytes().all(|c| c.is_ascii_digit()))?;
        let suffix = parts.next().filter(|s| s.len() >= 6 && s.bytes().all(|c| c.is_ascii_hexdigit()));
        return Some(Address { provider: "vimeo", id: Cow::Borrowed(id), query, fragment, suffix, short: false });
    } else {
        return None;
    };
    (id.len() == 11 && id.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))).then_some(Address {
        provider: "youtube",
        short: is("youtu.be"),
        id,
        query,
        fragment,
        suffix: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recognized_hosts_and_complete_ids_only() {
        for url in [
            "https://music.YouTube.COM:443/watch?%76=%30123456789A",
            "m.youtube.com/live/0123456789A",
            "youtube-nocookie.com/embed/0123456789A",
            "  HTTP://YOUTU.BE/0123456789A?t=90  ",
            "youtube.com/?v=0123456789A&v=short",
        ] {
            let video = parse(url).unwrap();
            assert_eq!(video.provider, "youtube");
            assert_eq!(video.id, "0123456789A");
        }
        for url in [
            "youtube.example/watch?v=0123456789A",
            "youtu.be/0123456789",
            "youtu.be/0123456789AB",
            "youtu.be:65536/0123456789A",
            "youtube.com@elsewhere.test/0123456789A",
            "youtube.com/watch?v=&v=0123456789A",
            "https://example.com/vimeo.com/4",
            "vimeo.com/４",
            "vimeo.com/film",
            "vimeo.com/1a2",
            "youtu.be/012345678+0",
        ] {
            assert!(parse(url).is_none(), "{url}");
        }
        let v = parse("vimeo.com/channels/people/1234/abcdef12#t=18s").unwrap();
        assert_eq!((v.provider, v.id.as_ref(), v.suffix, v.fragment), ("vimeo", "1234", Some("abcdef12"), "t=18s"));
        assert_eq!(file_url("  https://media.test/a%20b  "), Some("https://media.test/a%20b"));
        assert!(file_url("https://media.test/a b").is_none());
        assert!(file_url("media.test/video.mp4").is_none());
    }
}
