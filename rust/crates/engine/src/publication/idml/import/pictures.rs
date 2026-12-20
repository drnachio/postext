//! Placed content. No URI from a package is ever opened by the converter.
use super::super::{Code, spreads::Item};
use super::{editions::slug, setup::rounded, *};
use crate::{Transform, media::ImageInfo};
use Severity::*;
use std::sync::Arc;
#[derive(Default)]
pub(super) struct Picture {
    pub caption: Option<String>,
    pub note: Option<String>,
    pub placement: Option<Value>,
    pub kind: Option<&'static str>,
    pub drawn_cropped: bool,
}
fn stem(name: &str) -> String {
    let key = name
        .rsplit_once('.')
        .filter(|(_, suffix)| (2..=5).contains(&suffix.len()) && suffix.bytes().all(|b| b.is_ascii_alphanumeric()))
        .map_or(name, |s| s.0);
    slug(key, "picture", false)
}

enum Format {
    Bitmap(&'static str, &'static str),
    Svg,
    Unsupported(&'static str),
}
fn sniff(bytes: &[u8]) -> Option<Format> {
    use Format::*;
    Some(if bytes.starts_with(b"\x89PNG") {
        Bitmap("png", "png")
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        Bitmap("jpeg", "jpg")
    } else if bytes.starts_with(b"GIF8") {
        Bitmap("gif", "gif")
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Bitmap("webp", "webp")
    } else if bytes.starts_with(b"%PDF") {
        Unsupported("PDF")
    } else if bytes.starts_with(b"%!PS") || bytes.starts_with(&[0xc5, 0xd0, 0xd3, 0xc6]) {
        Unsupported("EPS")
    } else if bytes.starts_with(b"8BPS") {
        Unsupported("PSD")
    } else if bytes.starts_with(b"II*\0") || bytes.starts_with(b"MM\0*") {
        Unsupported("TIFF")
    } else if bytes[..bytes.len().min(2048)]
        .windows(5)
        .any(|s| s[..4].eq_ignore_ascii_case(b"<svg") && (s[4] == b'>' || s[4].is_ascii_whitespace()))
    {
        Svg
    } else {
        return None;
    })
}

impl Context<'_> {
    fn store(&mut self, base: &str, ext: &str, bytes: Arc<[u8]>) -> String {
        let mut i = 1usize;
        loop {
            let key = if i == 1 { format!("resources/{base}.{ext}") } else { format!("resources/{base}-{i}.{ext}") };
            if let Some(value) = self.files.get(&key) {
                if Arc::ptr_eq(value, &bytes) || *value == bytes {
                    return key;
                }
            } else {
                self.files.insert(key.clone(), bytes);
                return key;
            }
            i += 1;
        }
    }
    fn placeholder(&mut self, name: &str, width: f64, height: f64) -> Value {
        let w = rounded(width, 100.).max(1.);
        let h = rounded(height, 100.).max(1.);
        let (x, y) = (w - 0.5, h - 0.5);
        let svg = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}pt" height="{h}pt" viewBox="0 0 {w} {h}"><rect x="0.5" y="0.5" width="{}" height="{}" fill="#ececec" stroke="#9a9a9a"/><path d="M0.5 0.5L{x} {y}M{x} 0.5L0.5 {y}" stroke="#9a9a9a" fill="none"/><title>{}</title></svg>"##,
            w - 1.,
            h - 1.,
            name.replace(['<', '&', '>'], "")
        );
        let key = self.store(&stem(&format!("missing-{name}")), "svg", Arc::from(svg.into_bytes()));
        json!({"fileId":key,"width":w,"height":h})
    }
    fn bytes_of(&mut self, item: &Item) -> Result<Option<Arc<[u8]>>> {
        let Some(g) = item.graphic.as_ref() else { return Ok(None) };
        if let Some(data) = g.data.as_deref().filter(|v| !v.is_empty()) {
            return Ok(Some(Arc::from(data)));
        }
        let Some(link) = &g.link else { return Ok(None) };
        if let Some((_, data)) = self.doc.files.iter().find(|(k, _)| k.rsplit('/').next() == Some(&link.name)) {
            return Ok(Some(Arc::from(data.as_slice())));
        }
        let Some(source) = self.assets.links else { return Ok(None) };
        match source.get(&link.name, &link.uri) {
            Ok(bytes) => Ok(bytes.filter(|v| !v.is_empty())),
            Err(err) if err.code != Code::MissingPart => Err(err),
            Err(_) => {
                self.rep.add(
                    "linkBytesFailed",
                    Warning,
                    "The host could not give the bytes of a linked picture",
                    Some(&link.name),
                );
                Ok(None)
            }
        }
    }
    pub fn picture(&mut self, item: &Item, opts: Picture) -> Result<Option<String>> {
        let Some(g) = &item.graphic else { return Ok(None) };
        checkpoint(self.cancel)?;
        self.counts.pictures += 1;
        let bounds = item.extent(Transform::IDENTITY).unwrap_or(g.bounds);
        let name = g
            .link
            .as_ref()
            .map(|l| l.name.as_str())
            .filter(|s| !s.is_empty())
            .or_else(|| item.name.as_deref().filter(|s| !s.is_empty()))
            .unwrap_or("picture");
        let base = stem(name);
        let id = self.resource_ids.take(&base);
        let mut resource =
            json!({"id":id,"typeId":opts.kind.unwrap_or("picture"),"kind":"bitmap","createdAt":0,"updatedAt":0});
        if let Some(alt) = item.alt_text.as_deref().filter(|s| !s.is_empty()) {
            resource["altText"] = alt.into()
        }
        if let Some(c) = opts.caption.filter(|s| !s.is_empty()) {
            resource["caption"] = c.into()
        }
        if let Some(n) = opts.note.filter(|s| !s.is_empty()) {
            resource["note"] = n.into()
        }
        if let Some(p) = opts.placement {
            resource["placement"] = p
        }
        let crop = item.graphic_crop();
        let data = self.bytes_of(item)?;
        let kind = data.as_deref().and_then(sniff);
        let pixels = if matches!(kind, Some(Format::Bitmap(..))) {
            data.as_deref().and_then(ImageInfo::read).and_then(|v| v.pixels)
        } else {
            None
        };
        match (&data, kind, pixels) {
            (Some(b), Some(Format::Bitmap(format, ext)), Some((w, h))) => {
                let key = self.store(&base, ext, b.clone());
                let mut bitmap = json!({"fileId":key,"format":format,"width":w,"height":h});
                let scaled = g.bounds.width() * crop.as_ref().map_or(1., |c| c.scale_x);
                if scaled > 0. {
                    bitmap["resolution"] = rounded(f64::from(w) / (scaled / 72.), 100.).into()
                }
                resource["bitmap"] = bitmap;
            }
            (Some(b), Some(Format::Svg), _) => {
                resource["kind"] = "svg".into();
                resource["svg"] = json!({"fileId":self.store(&base,"svg",b.clone())});
            }
            (_, kind, _) => {
                if data.is_none() {
                    let uri = g.link.as_ref().map(|l| l.uri.as_str());
                    self.missing
                        .entry(uri.unwrap_or(name).into())
                        .or_insert_with(|| MissingLink {
                            name: name.into(),
                            uri: uri.unwrap_or_default().into(),
                            uses: 0,
                        })
                        .uses += 1;
                    self.rep.add("missingPicture",Loss,"A linked picture whose file the importer was not given is a grey placeholder of the frame's size (see missingLinks; pass linkBytes)",Some(name));
                } else {
                    let original = json!(g.kind);
                    let what = if let Some(Format::Unsupported(kind)) = kind {
                        kind
                    } else {
                        original.as_str().unwrap_or("Graphic")
                    };
                    self.rep.add("unsupportedPictureFormat",Loss,"A placed file in a format Postext does not draw (PDF, EPS, AI, PSD, TIFF) is a grey placeholder of the frame's size",Some(&format!("{name} ({what})")));
                }
                resource["kind"] = "svg".into();
                resource["svg"] = self.placeholder(name, bounds.width(), bounds.height());
            }
        }
        if let Some(c) = crop
            && data.is_some()
        {
            if (c.width < 0.995 || c.height < 0.995) && c.width > 0. && c.height > 0. {
                let r = |n| rounded(n, 10000.);
                resource["safeArea"] = json!({"x":r(c.x),"y":r(c.y),"width":r(c.width),"height":r(c.height)});
                if !opts.drawn_cropped {
                    self.rep.add("pictureCrop",Warning,"A picture its frame crops keeps the visible part as its safe area; Postext shows the whole picture unless the layout needs to crop it",Some(name))
                }
            }
            if c.rotation.abs() > 0.01 || c.flipped {
                self.rep.add(
                    "pictureTurned",
                    Loss,
                    "A picture turned or mirrored inside its frame is set upright and unmirrored, whole in its frame",
                    Some(name),
                )
            }
            if (c.scale_x - c.scale_y).abs() > 0.005 * c.scale_x.max(c.scale_y) {
                self.rep.add(
                    "pictureStretched",
                    Warning,
                    "A picture scaled unevenly keeps its own proportions",
                    Some(name),
                )
            }
        }
        if g.clipping_path.as_ref().is_some_and(|p| !p.is_empty()) {
            self.rep.add("clippingPath", Warning, "A clipping path on a picture is not carried", Some(name))
        }
        self.resources.push(resource);
        Ok(Some(id))
    }
}

pub(super) struct Caption<'a> {
    pub word: &'a str,
    pub kind: &'static str,
    pub rest: &'a str,
}

fn bounded_spaces(s: &str, limit: usize) -> Option<&str> {
    let rest = s.trim_start();
    (s[..s.len() - rest.len()].chars().count() <= limit).then_some(rest)
}
pub(super) fn caption_label(text: &str) -> Option<Caption<'_>> {
    let s = bounded_spaces(text.trim_end(), 8)?;
    let lower = s.chars().take(16).flat_map(char::to_lowercase).collect::<String>();
    let word = [
        "figure",
        "figura",
        "fig.",
        "fig",
        "abbildung",
        "abb.",
        "abb",
        "tableau",
        "table",
        "tabla",
        "tabelle",
        "tabella",
        "tab.",
        "tab",
        "taula",
        "illustration",
        "ilustración",
        "ilustracion",
        "plate",
        "lámina",
        "lamina",
        "chart",
        "gráfico",
        "grafico",
        "mapa",
        "map",
        "图",
        "表",
        "図",
    ]
    .into_iter()
    .find(|word| lower.starts_with(word))?;
    let kind = if word.starts_with("tab") || matches!(word, "taula" | "表") { "table" } else { "figure" };
    let word = s.get(..word.len())?;
    let mut rest = bounded_spaces(&s[word.len()..], 4)?;
    let digits = |s: &str| s.bytes().take_while(u8::is_ascii_digit).take(6).count();
    let n = digits(rest);
    let n = if n == 0 {
        rest.bytes().take_while(|b| b"IVXLC".contains(&b.to_ascii_uppercase())).take(8).count()
    } else {
        n
    };
    if n == 0 {
        return None;
    }
    rest = &rest[n..];
    for _ in 0..4 {
        let Some(after) = rest.strip_prefix(['.', '-', '–']) else { break };
        let count = digits(after);
        if count == 0 {
            break;
        }
        rest = &after[count..];
    }
    rest = bounded_spaces(rest, 4)?;
    if matches!(rest, "" | "." | ":") {
        rest = ""
    } else {
        let after = rest.strip_prefix(['.', ':', '—', '–', '|'])?;
        if !after.starts_with(char::is_whitespace) {
            return None;
        }
        rest = after.trim_start()
    }
    Some(Caption { word, kind, rest })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn caption_numbers_need_a_complete_label() {
        for (src, kind, rest) in [
            ("Figure 3. The delta", "figure", "The delta"),
            ("Fig. 12: A map", "figure", "A map"),
            ("Tabla 2.1 — Resultados", "table", "Resultados"),
            ("Table 4", "table", ""),
            ("図 IV: 京都", "figure", "京都"),
        ] {
            let c = caption_label(src).unwrap();
            assert_eq!((c.kind, c.rest), (kind, rest));
        }
        for word in [
            "Figures of speech",
            "Table 5 is empty",
            "Tablets 3. and more",
            "Mapa del tesoro",
            "Figure it out",
            "Tabular data 1.",
        ] {
            assert!(caption_label(word).is_none());
        }
    }
}
