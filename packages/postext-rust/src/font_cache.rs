//! The font files that the postext commands keep on this machine, shared
//! with the 1.x command. Reading them needs no network. With the `download`
//! feature a cache can also fetch families from Google Fonts and Fontsource.
mod licence;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::engine::{Document, FontLibrary};
use serde_json::Value;

/// A weight, and whether the face is an italic.
pub type Cut = (u16, bool);

/// A folder of downloaded font families.
///
/// ```
/// use postext::{Document, FontCache, FontLibrary};
///
/// let folder = tempfile::tempdir()?;
/// let mut fonts = FontLibrary::new();
/// let book = Document::markdown("A paragraph.");
/// // Nothing has been downloaded here.
/// assert_eq!(FontCache::new(folder.path()).register(&book, &mut fonts), 0);
/// # Ok::<(), std::io::Error>(())
/// ```
#[derive(Clone, Debug)]
pub struct FontCache {
    root: PathBuf,
    #[cfg(feature = "download")]
    services: [String; 3],
}

/// What a catalogue says of a family.
#[derive(Clone, Debug)]
pub struct CachedFamily {
    name: String,
    dir: PathBuf,
    meta: Value,
}

fn slug(family: &str) -> String {
    let words = family.split(|c: char| !c.is_ascii_alphanumeric()).filter(|s| !s.is_empty());
    words.collect::<Vec<_>>().join("-").to_ascii_lowercase()
}

fn key((weight, italic): Cut) -> String {
    format!("{weight}-{}", if italic { "italic" } else { "normal" })
}

/// The place of a weight in the order in which CSS tries the others.
fn order(asked: u16, weight: u16) -> (u8, u16) {
    let far = asked.abs_diff(weight);
    match asked {
        400..=500 if (asked..=500).contains(&weight) => (0, far),
        400..=500 if weight < asked => (1, far),
        400..=500 => (2, far),
        _ if (asked < 400) == (weight <= asked) || weight == asked => (0, far),
        _ => (1, far),
    }
}

impl CachedFamily {
    /// Weights and slants that the family has, as far as the catalogue and
    /// earlier downloads can tell.
    pub fn cuts(&self) -> BTreeSet<Cut> {
        let absent = |cut| self.meta["absent"].as_array().is_some_and(|list| list.iter().any(|v| *v == key(cut)));
        let styles = self.meta["styles"].as_array().map_or(&[][..], Vec::as_slice);
        let slants = [
            (false, styles.is_empty() || styles.iter().any(|v| v == "normal")),
            (true, styles.iter().any(|v| v == "italic")),
        ];
        let weights = self.meta["weights"].as_array().into_iter().flatten().filter_map(Value::as_u64);
        let mut weights: Vec<_> = weights.filter(|w| (1..=1000).contains(w)).map(|w| w as u16).collect();
        if weights.is_empty() {
            weights.push(400);
        }
        let all = weights.iter().flat_map(|&w| slants.iter().filter(|s| s.1).map(move |s| (w, s.0)));
        all.filter(|cut| !absent(*cut)).collect()
    }

    /// The face that CSS font matching takes for a cut.
    fn matching(&self, (weight, italic): Cut) -> Option<Cut> {
        let cuts = self.cuts();
        let of = |slant| cuts.iter().copied().filter(move |c| c.1 == slant).min_by_key(|c| order(weight, c.0));
        of(italic).or_else(|| of(false)).or_else(|| of(true))
    }

    /// The faces that answer the cuts asked for, each of them once.
    pub fn faces(&self, asked: impl IntoIterator<Item = Cut>) -> BTreeSet<Cut> {
        asked.into_iter().filter_map(|cut| self.matching(cut)).collect()
    }

    /// Where the file of a face is kept, whether or not it is there.
    pub fn file(&self, cut: Cut) -> PathBuf {
        self.dir.join(format!("{}.ttf", key(cut)))
    }

    /// Whether the file of a face has been downloaded.
    pub fn has(&self, cut: Cut) -> bool {
        self.file(cut).is_file()
    }

    /// Whether Fontsource has a variable file of the family.
    pub fn is_variable(&self) -> bool {
        self.meta["variable"] == true
    }

    /// Where the variable file of a slant is kept, whether or not it is there.
    pub fn variable_file(&self, italic: bool) -> PathBuf {
        self.dir.join(if italic { "variable-italic.ttf" } else { "variable-normal.ttf" })
    }

    /// Whether Fontsource alone has the family.
    pub fn is_fontsource(&self) -> bool {
        self.meta["files"].is_object()
    }
}

impl FontCache {
    /// The cache in a folder, such as [`cache_dir`](crate::cache_dir).
    pub fn new(folder: impl AsRef<Path>) -> Self {
        Self {
            root: folder.as_ref().join("fonts"),
            #[cfg(feature = "download")]
            services: [
                "https://api.fontsource.org/v1/fonts".into(),
                "https://fonts.googleapis.com/css2".into(),
                "https://cdn.jsdelivr.net/npm/@fontsource-variable".into(),
            ],
        }
    }

    /// The folder of the families.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The folder of a family and the record of its catalogue, if any.
    fn record(&self, name: &str) -> Option<(PathBuf, Option<Value>)> {
        let slug = slug(name);
        if slug.is_empty() {
            return None;
        }
        let dir = self.root.join(slug);
        let file = dir.join("meta.json");
        let small = std::fs::metadata(&file).is_ok_and(|m| m.is_file() && m.len() < 4 << 20);
        let meta = small.then(|| std::fs::read(&file).ok()).flatten();
        Some((dir, meta.and_then(|data| serde_json::from_slice(&data).ok())))
    }

    /// A family that the cache knows.
    pub fn family(&self, name: &str) -> Option<CachedFamily> {
        let (dir, meta) = self.record(name)?;
        let meta = meta.filter(|meta| meta["available"] == true)?;
        Some(CachedFamily { name: name.into(), dir, meta })
    }

    /// Families of a document that neither the document nor the library has,
    /// and that a catalogue may know. A family with a `fallback` in
    /// `customFonts` is the book's own typeface, which no catalogue has.
    pub fn missing(doc: &Document, library: &FontLibrary) -> Vec<String> {
        let mut known: BTreeSet<_> = doc.fonts().iter().map(|f| f.family.to_lowercase()).collect();
        known.extend(library.iter().map(|(_, face)| face.descriptor().family.to_lowercase()));
        for font in doc.config()["customFonts"].as_array().into_iter().flatten() {
            if let (Some(name), Some(_)) = (font["name"].as_str(), font["fallback"].as_str()) {
                known.insert(name.trim().to_lowercase());
            }
        }
        doc.font_families().into_iter().filter(|name| known.insert(name.to_lowercase())).collect()
    }

    /// Weights and slants to look for in each family of a document.
    pub fn cuts(doc: &Document) -> Vec<Cut> {
        doc.font_weights().into_iter().flat_map(|w| [(w, false), (w, true)]).collect()
    }

    /// Register the downloaded faces of the families that a document names,
    /// and return how many. What the document and the library already have
    /// is left as it is. An EPUB, a web page or a Word file can carry the
    /// faces with a known open licence, except those of a family that the
    /// document marks as not redistributable. The faces depend on the document
    /// and on what each family ships, not on the other files of the cache. A
    /// file that cannot be read is left out.
    pub fn register(&self, doc: &Document, library: &mut FontLibrary) -> usize {
        let cuts = Self::cuts(doc);
        let (varied, closed) = (doc.variable_families(), licence::closed(doc));
        let mut count = 0;
        for name in Self::missing(doc, library) {
            let Some(family) = self.family(&name) else { continue };
            let add = |library: &mut FontLibrary, cut: Cut, bytes: Vec<u8>| {
                let mut face = family.descriptor(cut, &bytes);
                face.redistributable &= !closed.contains(&name.to_lowercase());
                usize::from(library.register(face, Arc::<[u8]>::from(bytes)).is_ok())
            };
            // Axes and named instances need the variable files, which answer
            // for every weight.
            if varied.contains(&name.to_lowercase()) {
                let file = |italic| Some(((400, italic), std::fs::read(family.variable_file(italic)).ok()?));
                let files = [false, true].into_iter().filter_map(file);
                let faces: usize = files.map(|(cut, bytes)| add(library, cut, bytes)).sum();
                count += faces;
                if faces > 0 {
                    continue;
                }
            }
            let wanted = family.faces(cuts.iter().copied());
            #[cfg(feature = "bundled-fonts")]
            let mut wanted = wanted;
            // The faces that come with the crate go first.
            #[cfg(feature = "bundled-fonts")]
            if let Ok(bundled) = FontLibrary::bundled() {
                let own = bundled.iter().map(|(_, f)| f).filter(|f| f.descriptor().family.eq_ignore_ascii_case(&name));
                let own: Vec<_> = own.collect();
                own.iter().for_each(|f| _ = wanted.remove(&(f.descriptor().weight, f.descriptor().italic)));
                if !own.is_empty() && wanted.iter().any(|cut| family.has(*cut)) {
                    for face in own {
                        _ = library.register(face.descriptor().clone(), face.bytes().clone());
                    }
                }
            }
            for cut in wanted {
                let Ok(bytes) = std::fs::read(family.file(cut)) else { continue };
                count += add(library, cut, bytes);
            }
        }
        count
    }
}

#[cfg(feature = "download")]
mod fetch {
    use super::{CachedFamily, Cut, FontCache, key, slug};
    use crate::engine::{FontDescriptor, FontLibrary};
    use crate::error::{Error, Result};
    use serde_json::{Map, Value, json};
    use std::io::{Read, Write};
    use std::path::Path;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    /// The shape of the record, as the 1.x command writes it.
    const VERSION: u64 = 3;
    /// For how long an absence is believed.
    const WEEK: u64 = 7 * 24 * 3600 * 1000;

    fn failed(url: &str, e: impl std::fmt::Display) -> Error {
        Error::Download(format!("Could not download {url}: {e}"))
    }

    fn now() -> u64 {
        SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_millis() as u64)
    }

    /// The body of a page, or its status when that is not a success.
    fn get(url: &str, limit: u64) -> Result<std::result::Result<Vec<u8>, u16>> {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_connect(Some(Duration::from_secs(30)))
            .timeout_recv_response(Some(Duration::from_secs(60)))
            .build()
            .into();
        match agent.get(url).call() {
            Ok(page) => {
                let mut out = Vec::new();
                page.into_body().into_reader().take(limit + 1).read_to_end(&mut out).map_err(|e| failed(url, e))?;
                if out.len() as u64 > limit { Err(failed(url, "the file is too large")) } else { Ok(Ok(out)) }
            }
            Err(ureq::Error::StatusCode(code)) => Ok(Err(code)),
            Err(e) => Err(failed(url, e)),
        }
    }

    /// Put a file in place whole, so that another process never reads a part.
    fn write(path: &Path, data: &[u8]) -> Result<()> {
        let dir = path.parent().unwrap_or(Path::new("."));
        std::fs::create_dir_all(dir)?;
        let mut file = tempfile::Builder::new().prefix(".download-").tempfile_in(dir)?;
        file.write_all(data)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            file.as_file().set_permissions(std::fs::Permissions::from_mode(0o644))?;
        }
        file.persist(path).map_err(|e| e.error)?;
        Ok(())
    }

    /// The TrueType file of each face in a record of Fontsource.
    fn files(data: &Value) -> Map<String, Value> {
        let subset = data["defSubset"].as_str().unwrap_or("latin");
        let mut out = Map::new();
        for (weight, styles) in data["variants"].as_object().into_iter().flatten() {
            for style in ["normal", "italic"] {
                let sets = &styles[style];
                let set = sets.get(subset).or_else(|| sets.as_object()?.values().next());
                if let Some(url) = set.and_then(|set| set["url"]["ttf"].as_str()) {
                    out.insert(format!("{weight}-{style}"), url.into());
                }
            }
        }
        out
    }

    /// The face and the address of each rule of a stylesheet.
    fn rules(css: &str) -> Vec<(Cut, &str)> {
        fn field<'a>(rule: &'a str, name: &str) -> Option<&'a str> {
            Some(rule.split_once(name)?.1.trim_start().strip_prefix(':')?.split(';').next()?.trim())
        }
        css.split("@font-face")
            .skip(1)
            .filter_map(|text| {
                let rule = text.split('}').next()?;
                let weight = field(rule, "font-weight")?.parse().ok()?;
                let italic = field(rule, "font-style")? == "italic";
                let url = rule.split_once("url(")?.1.split(')').next()?.trim_matches(['"', '\'', ' ']);
                Some(((weight, italic), url))
            })
            .collect()
    }

    /// The file of a subset in a stylesheet of variable faces, or the last
    /// one, which is the subset that Fontsource takes as the default.
    fn variable<'a>(css: &'a str, subset: &str) -> Option<&'a str> {
        let file = |rule: &'a str| {
            let source = rule.split('}').next()?.split_once("url(")?.1.split(')').next()?;
            Some(source.trim_matches(['"', '\'', ' '])).filter(|s| !s.is_empty())
        };
        let files: Vec<_> = css.split("@font-face").skip(1).filter_map(file).collect();
        let mark = format!("-{}-", subset.to_lowercase());
        let own = |url: &&&str| {
            let url = url.to_lowercase();
            url.match_indices(&mark).any(|(at, _)| !url[at + mark.len()..].starts_with("ext-"))
        };
        files.iter().find(own).or(files.last()).copied()
    }

    impl FontCache {
        /// Ask other addresses that answer as `https://api.fontsource.org/v1/fonts`
        /// and `https://fonts.googleapis.com/css2` do, such as a mirror.
        pub fn services(mut self, catalogue: impl Into<String>, stylesheet: impl Into<String>) -> Self {
            [self.services[0], self.services[1]] = [catalogue.into(), stylesheet.into()];
            self
        }

        /// Ask another address for the variable files, one that answers as
        /// `https://cdn.jsdelivr.net/npm/@fontsource-variable` does.
        pub fn variable_service(mut self, packages: impl Into<String>) -> Self {
            self.services[2] = packages.into();
            self
        }

        /// Download the variable file of a slant, with all its axes, unless
        /// it is in the cache. Returns whether the cache has it now.
        pub fn download_variable(&self, family: &CachedFamily, italic: bool) -> Result<bool> {
            let file = family.variable_file(italic);
            if file.is_file() {
                return Ok(true);
            }
            let package = format!("{}/{}@5", self.services[2], slug(&family.name));
            let slant = if italic { "-italic" } else { "" };
            for sheet in ["full", "wght"] {
                let Ok(css) = get(&format!("{package}/{sheet}{slant}.css"), 4 << 20)? else { continue };
                let css = String::from_utf8_lossy(&css);
                let subset = family.meta["defSubset"].as_str().unwrap_or("latin");
                let Some(source) = variable(&css, subset) else { continue };
                let url = if source.contains("://") {
                    source.to_owned()
                } else {
                    format!("{package}/{}", source.trim_start_matches("./"))
                };
                let Ok(bytes) = get(&url, 128 << 20)? else { continue };
                // The library unpacks a WOFF2, and the 1.x command reads the
                // cache too.
                let mut opened = FontLibrary::new();
                let id = opened.register(family.name.as_str(), bytes).map_err(|e| failed(&url, e))?;
                let face = opened.get(id).ok_or_else(|| failed(&url, "no face"))?;
                return write(&file, face.bytes()).map(|()| true);
            }
            Ok(false)
        }

        /// The record of a family, asked of the catalogue when the cache has
        /// none that can be believed. `None` for a family that neither
        /// Google Fonts nor Fontsource has.
        pub fn look_up(&self, name: &str) -> Result<Option<CachedFamily>> {
            let Some((dir, kept)) = self.record(name) else { return Ok(None) };
            let good = |meta: &Value| {
                let age = now().saturating_sub(meta["checkedAt"].as_u64().unwrap_or(0));
                meta["v"] == VERSION && (meta["available"] == true || age < WEEK)
            };
            let meta = if let Some(meta) = kept.filter(good) {
                meta
            } else {
                let url = format!("{}/{}", self.services[0], slug(name));
                let nowhere = json!({"available":false,"weights":[],"styles":[],"checkedAt":now(),"v":VERSION});
                let meta = match get(&url, 16 << 20)? {
                    Err(404) => nowhere,
                    Err(code) => return Err(failed(&url, format!("HTTP {code}"))),
                    Ok(body) => {
                        let data: Value = serde_json::from_slice(&body).map_err(|e| failed(&url, e))?;
                        let own = data["type"].as_str().is_some_and(|t| t != "google").then(|| files(&data));
                        if own.as_ref().is_some_and(Map::is_empty) { nowhere } else { described(&data, own) }
                    }
                };
                write(&dir.join("meta.json"), meta.to_string().as_bytes())?;
                meta
            };
            Ok((meta["available"] == true).then(|| CachedFamily { name: name.into(), dir, meta }))
        }

        /// Download the faces of a family that are not in the cache, and
        /// return how many. Each file is read as a font before it is kept. A
        /// face that the service does not have is noted in the record, so
        /// that the next run takes the nearest one.
        ///
        /// ```no_run
        /// use postext::{FontCache, cache_dir};
        ///
        /// let cache = FontCache::new(cache_dir());
        /// if let Some(mut family) = cache.look_up("Alegreya")? {
        ///     let every = family.cuts();
        ///     cache.download(&mut family, every)?;
        /// }
        /// # Ok::<(), postext::Error>(())
        /// ```
        pub fn download(&self, family: &mut CachedFamily, cuts: impl IntoIterator<Item = Cut>) -> Result<usize> {
            let mut wanted: Vec<Cut> = cuts.into_iter().filter(|cut| !family.has(*cut)).collect();
            // Upright faces first, as the service requires.
            wanted.sort_by_key(|(weight, italic)| (*italic, *weight));
            wanted.dedup();
            if wanted.is_empty() {
                return Ok(0);
            }
            let found: Vec<(Cut, String)> = if family.is_fontsource() {
                let url = |cut| family.meta["files"][key(cut)].as_str().map(|url| (cut, url.to_owned()));
                wanted.iter().filter_map(|cut| url(*cut)).collect()
            } else {
                let list: Vec<_> = wanted.iter().map(|(w, italic)| format!("{},{w}", u8::from(*italic))).collect();
                let name: String = family.name.bytes().map(escaped).collect();
                let url = format!("{}?family={name}:ital,wght@{}", self.services[1], list.join(";"));
                match get(&url, 4 << 20)? {
                    // None of these faces exists.
                    Err(400) => Vec::new(),
                    Err(code) => return Err(failed(&url, format!("HTTP {code}"))),
                    Ok(body) => {
                        let css = String::from_utf8_lossy(&body);
                        rules(&css).into_iter().map(|(cut, url)| (cut, url.to_owned())).collect()
                    }
                }
            };
            let mut absent: Vec<Cut> =
                wanted.iter().copied().filter(|cut| !found.iter().any(|(have, _)| have == cut)).collect();
            let found: Vec<_> =
                found.into_iter().filter(|(cut, _)| wanted.contains(cut) && !family.has(*cut)).collect();
            let secure = self.services[1].starts_with("https:");
            let one = |cut: Cut, url: &str| -> Result<bool> {
                if secure && !url.starts_with("https:") {
                    return Err(failed(url, "not a secure address"));
                }
                match get(url, 128 << 20)? {
                    Err(404) => Ok(false),
                    Err(code) => Err(failed(url, format!("HTTP {code}"))),
                    Ok(bytes) => {
                        FontDescriptor::inspect(bytes.clone(), 0).map_err(|e| failed(url, e))?;
                        write(&family.file(cut), &bytes).map(|()| true)
                    }
                }
            };
            // The time goes in waiting for the server.
            let next = AtomicUsize::new(0);
            let work = || {
                let take = || found.get(next.fetch_add(1, Ordering::Relaxed));
                std::iter::from_fn(take).map(|(cut, url)| (*cut, one(*cut, url))).collect::<Vec<_>>()
            };
            let done: Vec<_> = std::thread::scope(|scope| {
                let crew: Vec<_> = (0..found.len().min(6)).map(|_| scope.spawn(work)).collect();
                crew.into_iter().flat_map(|one| one.join().expect("a download does not panic")).collect()
            });
            let mut count = 0;
            for (cut, result) in done {
                if result? {
                    count += 1;
                } else {
                    absent.push(cut);
                }
            }
            // A catalogue that lists files which nobody serves is at fault
            // for a time. The cache does not keep that.
            if family.is_fontsource() && count == 0 && !found.is_empty() {
                return Err(failed(&found[0].1, "Fontsource lists the family and does not serve its files"));
            }
            if !absent.is_empty() {
                let kept = family.meta["absent"].as_array().into_iter().flatten();
                let mut list: Vec<String> = kept.filter_map(Value::as_str).map(str::to_owned).collect();
                list.extend(absent.into_iter().map(key));
                list.sort();
                list.dedup();
                family.meta["absent"] = list.into();
                write(&family.dir.join("meta.json"), family.meta.to_string().as_bytes())?;
            }
            Ok(count)
        }
    }

    fn escaped(b: u8) -> String {
        match b {
            b' ' => "+".into(),
            _ if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) => char::from(b).to_string(),
            _ => format!("%{b:02X}"),
        }
    }

    fn described(data: &Value, files: Option<Map<String, Value>>) -> Value {
        let list = |key: &str, keep: fn(&Value) -> bool| -> Vec<Value> {
            data[key].as_array().into_iter().flatten().filter(|v| keep(v)).cloned().collect()
        };
        let mut styles = list("styles", |v| v == "normal" || v == "italic");
        if data["styles"].is_null() {
            styles.push("normal".into());
        }
        let mut out =
            json!({"available":true,"weights":list("weights", Value::is_number),"styles":styles,"checkedAt":now()});
        if data["variable"] == true {
            out["variable"] = true.into();
        }
        if let Some(subset) = data["defSubset"].as_str() {
            out["defSubset"] = subset.into();
        }
        if let Some(files) = files {
            out["files"] = files.into();
            // Its families do not all have the same licence.
            if let Some(licence) = data["license"].as_str() {
                out["license"] = licence.into();
            }
        }
        out["v"] = VERSION.into();
        out
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn stylesheets_and_records_name_their_files() {
            let css = "@font-face {\n font-family: 'A';\n font-style: italic;\n font-weight: 700;\n font-display: swap;\n \
                src: url(https://x.test/a.ttf) format('truetype');\n}\n@font-face { font-style: normal; }";
            assert_eq!(rules(css), [((700, true), "https://x.test/a.ttf")]);
            let css = "@font-face { src: url(./files/a-latin-ext-full-normal.woff2) format('woff2'); }\n\
                @font-face { src: url(./files/a-latin-full-normal.woff2); }\n\
                @font-face { src: url('./files/a-greek-full-normal.woff2'); }";
            assert_eq!(variable(css, "latin"), Some("./files/a-latin-full-normal.woff2"));
            assert_eq!(variable(css, "thai"), Some("./files/a-greek-full-normal.woff2"));
            let data = json!({"defSubset":"latin","variants":{"400":{"normal":{"cyrillic":{"url":{"ttf":"c"}},"latin":{"url":{"ttf":"l"}}},
                "italic":{"greek":{"url":{"ttf":"g"}}}},"500":{"normal":{}}}});
            assert_eq!(Value::from(files(&data)), json!({"400-normal":"l","400-italic":"g"}));
            assert_eq!("Ä b&".bytes().map(escaped).collect::<String>(), "%C3%84+b%26");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn family(meta: Value) -> CachedFamily {
        CachedFamily { name: "Probe".into(), dir: PathBuf::new(), meta }
    }

    #[test]
    fn faces_follow_css_matching() {
        let two = family(json!({"weights":[400,700],"styles":["normal","italic"]}));
        let of = |f: &CachedFamily, w| f.matching((w, false)).unwrap().0;
        assert_eq!([510, 550, 650, 450, 500, 100].map(|w| of(&two, w)), [700, 700, 700, 400, 400, 400]);
        let four = family(json!({"weights":[300,400,500,900],"styles":["normal"]}));
        assert_eq!([350, 420, 450, 600, 950].map(|w| of(&four, w)), [300, 500, 500, 900, 900]);
        let one = family(json!({"weights":[400],"styles":["normal"]}));
        assert_eq!(one.faces([(400, false), (700, false), (400, true), (700, true)]), [(400, false)].into());
        let partial = family(json!({"weights":[400,700],"styles":["normal","italic"],"absent":["700-italic"]}));
        assert_eq!(partial.matching((700, true)), Some((400, true)));
        let upright = family(json!({"weights":[400],"styles":["normal","italic"],"absent":["400-italic"]}));
        assert_eq!(upright.matching((400, true)), Some((400, false)));
        assert_eq!(slug("  Zen Kaku-Gothic: New!"), "zen-kaku-gothic-new");
    }
}
