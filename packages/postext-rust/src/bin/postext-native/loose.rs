//! Build a virtual project in memory. All source paths are chosen by the
//! caller. Markdown may only add regular images below its own directory.
use crate::{
    Args, Failure, Result,
    input::{self, Files},
    settings,
};
use postext::engine::{CONFIG_VERSION, Chapter, Document, Limits, OpenOptions, Parser, Source, media, picture_path};
use serde_json::{Value, json};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn natural(a: &str, b: &str) -> Ordering {
    let (a, b) = (a.to_lowercase(), b.to_lowercase());
    let (mut x, mut y) = (a.as_str(), b.as_str());
    while !x.is_empty() && !y.is_empty() {
        let digit_count = |s: &str| s.bytes().take_while(u8::is_ascii_digit).count();
        let (i, j) = (digit_count(x), digit_count(y));
        if i > 0 && j > 0 {
            let (n, m) = (x[..i].trim_start_matches('0'), y[..j].trim_start_matches('0'));
            let cmp = n.len().cmp(&m.len()).then(n.cmp(m));
            if cmp != Ordering::Equal {
                return cmp;
            }
            x = &x[i..];
            y = &y[j..];
        } else {
            let (left, right) = (x.chars().next().unwrap(), y.chars().next().unwrap());
            if left != right {
                return left.cmp(&right);
            }
            x = &x[left.len_utf8()..];
            y = &y[right.len_utf8()..];
        }
    }
    x.len().cmp(&y.len())
}

fn paths(inputs: &[String]) -> Result<Vec<PathBuf>> {
    let mut list = Vec::new();
    for input in inputs {
        let path = Path::new(input);
        if path.is_dir() {
            let mut files = Vec::new();
            for entry in fs::read_dir(path)? {
                let item = entry?;
                let name = item.file_name().into_string().map_err(|_| Failure::new("Invalid UTF-8 filename"))?;
                if !name.starts_with('.')
                    && matches!(input::ext(&item.path()).as_str(), "md" | "mdx" | "txt" | "markdown")
                    && item.file_type()?.is_file()
                {
                    files.push(name);
                }
            }
            files.sort_by(|a, b| natural(a, b).then(a.cmp(b)));
            list.extend(files.into_iter().map(|name| path.join(name)));
        } else {
            list.push(path.to_path_buf());
        }
        if list.len() >= Limits::default().files {
            return Err(Failure::new("Too many Markdown files"));
        }
    }
    if list.is_empty() {
        return Err(Failure::new("No Markdown files found"));
    }
    Ok(list)
}

struct Project {
    files: Files,
    remaining: usize,
    resources: Vec<Value>,
    ids: BTreeSet<String>,
}
impl Project {
    fn add(&mut self, name: String, data: Arc<[u8]>) -> Result<()> {
        input::insert(&mut self.files, name, data, &mut self.remaining)
    }
    fn resource(&mut self, mut spec: Value) -> Result<()> {
        let id = spec["id"].as_str().ok_or_else(|| Failure::new("A resource needs an id"))?.to_owned();
        if !self.ids.insert(id.clone()) {
            return Err(Failure::new(format!("Duplicate resource {id}")));
        }
        if let Some(name) = spec["file"].as_str() {
            let file = format!("resources/{name}");
            let data = self.files.get(&file).ok_or_else(|| Failure::new(format!("Missing resource {file}")))?;
            let svg = input::ext(Path::new(name)) == "svg";
            let size = if svg {
                media::svg_size(data)
            } else {
                media::ImageInfo::read(data).and_then(|i| i.pixels).map(|(x, y)| (x as f64, y as f64))
            };
            if let Some((w, h)) = size {
                if spec["width"].is_null() {
                    spec["width"] = w.into();
                }
                if spec["height"].is_null() {
                    spec["height"] = h.into();
                }
            }
            if spec["kind"].is_null() {
                spec["kind"] = if svg { "svg" } else { "bitmap" }.into();
            }
            spec["file"] = file.into();
        }
        // The files that go with the picture stand in the same folder.
        for key in ["poster", "pdfFile", "printFile"] {
            if let Some(name) = spec[key].as_str() {
                let file = format!("resources/{name}");
                if self.files.contains_key(&file) {
                    spec[key] = file.into();
                }
            }
        }
        if spec["typeId"].is_null() {
            spec["typeId"] = "figure".into();
        }
        self.resources.push(spec);
        Ok(())
    }
    /// Gives each picture a file with the name of its resource, as a packed
    /// book has in 1.x. The files beside a page take their names from it.
    fn name_by_id(&mut self) {
        let mut taken = BTreeSet::new();
        for spec in &mut self.resources {
            let slug = Chapter::slug(spec["id"].as_str().unwrap_or_default());
            let slug = if slug.is_empty() { "resource".to_owned() } else { slug };
            let known = ["file", "poster"].map(|key| (key, spec[key].as_str().map(str::to_owned)));
            if known.iter().all(|(_, file)| file.is_none()) {
                continue;
            }
            let mut name = slug.clone();
            for n in 2.. {
                if taken.insert(name.clone()) {
                    break;
                }
                name = format!("{slug}-{n}");
            }
            for (key, file) in known {
                let Some((file, data)) = file.and_then(|f| self.files.get(&f).cloned().map(|data| (f, data))) else {
                    continue;
                };
                let ext = input::ext(Path::new(&file)).replace("jpeg", "jpg");
                let ending = if key == "poster" { ".poster" } else { "" };
                let named = format!("resources/{name}{ending}.{ext}");
                // Another picture can have this name.
                if file != named && !self.files.contains_key(&named) {
                    self.files.insert(named.clone(), data);
                    spec[key] = named.into();
                }
            }
        }
    }
    fn collect(&mut self, dir: &str, mut review: Option<&mut crate::Report>) -> Result<()> {
        let tree = input::tree(Path::new(dir), false)?;
        for (name, path) in &tree {
            let data = input::bytes(path, self.remaining.min(Limits::default().file_bytes))?;
            self.add(format!("resources/{name}"), data)?;
        }
        if let Some(specs) = self.files.get("resources/resources.json") {
            if specs.len() > Limits::default().manifest_bytes {
                return Err(Failure::new("Resources manifest too large"));
            }
            let specs: Vec<Value> = serde_json::from_slice(specs.strip_prefix(b"\xef\xbb\xbf").unwrap_or(specs))?;
            for spec in specs {
                if let Some(report) = review.as_deref_mut()
                    && let (Some(name), Some(id)) = (spec["file"].as_str(), spec["id"].as_str())
                    && !self.files.contains_key(&format!("resources/{name}"))
                {
                    report.warn(
                        json!({"kind":"bundle","severity":"warning","message":format!("{id}: missing file, skipped")}),
                    );
                    continue;
                }
                self.resource(spec)?;
            }
        } else {
            for (file, path) in tree {
                let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else { continue };
                if self.ids.contains(stem) {
                    continue;
                }
                match input::ext(&path).as_str() {
                    "png" | "jpeg" | "jpg" | "webp" | "gif" | "svg" => self.resource(json!({"id":stem,"file":file}))?,
                    "abc" | "mei" | "musicxml" | "ly" => {
                        let data = &self.files[&format!("resources/{file}")];
                        let source = std::str::from_utf8(data).map_err(|_| Failure::new("Invalid UTF-8 notation"))?;
                        let format = match input::ext(&path).as_str() {
                            "abc" => "abc",
                            "mei" => "mei",
                            "ly" => "lilypond",
                            _ => "musicxml",
                        };
                        self.resource(json!({"id":stem,"typeId":"example","kind":"score","score":{"format":format,"source":source}}))?;
                    }
                    _ => (),
                }
            }
        }
        Ok(())
    }
    fn local_picture(&mut self, dir: &Path, address: &str) -> Result<()> {
        let relative = picture_path(address);
        let file = Path::new(&relative);
        if !matches!(input::ext(file).as_str(), "png" | "jpg" | "jpeg" | "webp" | "gif" | "svg")
            || relative.contains([':', '\0'])
            || relative.split('/').any(|p| p.starts_with('.') || p.is_empty())
        {
            return Ok(());
        }
        let name = format!("resources/{relative}");
        if self.files.contains_key(&name) || self.ids.contains(address) {
            return Ok(());
        }
        let mut path = dir.to_path_buf();
        for part in relative.split('/') {
            path.push(part);
            let meta = match fs::symlink_metadata(&path) {
                Ok(m) => m,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
                Err(e) => return Err(e.into()),
            };
            if meta.is_symlink() {
                return Err(Failure::new(format!("Linked picture path {relative}")));
            }
        }
        let data = input::bytes(&path, self.remaining.min(Limits::default().file_bytes))?;
        let stem = file.file_stem().and_then(|s| s.to_str()).unwrap_or("image");
        let id = if self.ids.contains(stem) { address } else { stem };
        self.add(name, data)?;
        self.resource(json!({"id":id,"file":relative}))
    }
}

// Match the review IDs of the historical command before --chapters is
// applied. Remove the common parent so the archive never leaks a host path.
fn word_ids(paths: &[PathBuf]) -> Result<Vec<String>> {
    if paths == [Path::new("-")] {
        return Ok(vec!["chapter-1".into()]);
    }
    let mut names = Vec::with_capacity(paths.len());
    for path in paths {
        let absolute = std::path::absolute(path)?;
        let mut clean = PathBuf::new();
        for part in absolute.components() {
            match part {
                std::path::Component::CurDir => (),
                std::path::Component::ParentDir => {
                    clean.pop();
                }
                _ => clean.push(part.as_os_str()),
            }
        }
        names.push(clean);
    }
    let missing = || Failure::new("Markdown files in one Word review must share a parent folder");
    let mut root = names.first().and_then(|p| p.parent()).ok_or_else(missing)?;
    for file in &names {
        while !file.starts_with(root) {
            root = root.parent().ok_or_else(missing)?;
        }
    }
    names
        .iter()
        .map(|p| {
            let relative = p.strip_prefix(root).map_err(|_| missing())?;
            let text = relative.to_str().ok_or_else(|| Failure::new("Invalid UTF-8 filename"))?;
            Ok(text.replace(std::path::MAIN_SEPARATOR, "/"))
        })
        .collect()
}

pub fn build(
    args: &Args,
    options: &OpenOptions,
    cached: Option<Arc<[u8]>>,
    sources: &mut Vec<String>,
    review: Option<&mut crate::Report>,
) -> Result<Document> {
    let config = settings::read(args)?;
    let locale = args.get("locale").or_else(|| config["locale"].as_str()).unwrap_or("en");
    let paths = paths(&args.inputs)?;
    let ids = (args.command == "docx").then(|| word_ids(&paths)).transpose()?;
    let digits = paths.len().to_string().len().max(2);
    let mut project =
        Project { files: Files::new(), remaining: options.limits.total_bytes, resources: vec![], ids: BTreeSet::new() };
    if let Some(path) = args.get("resources") {
        project.collect(path, review)?;
    }
    let mut chapters = Vec::new();
    let mut parser = Parser::new();
    for (i, path) in paths.iter().enumerate() {
        let bytes = match &cached {
            Some(data) => data.clone(),
            None => input::bytes(path, project.remaining.min(options.limits.file_bytes))?,
        };
        let text =
            std::str::from_utf8(&bytes).map_err(|_| Failure::new(format!("Invalid UTF-8 in {}", path.display())))?;
        let title = Chapter::title_from(text, i + 1);
        let slug = Chapter::slug(&title);
        let slug = if slug.is_empty() { "chapter" } else { &slug };
        let file = ids.as_ref().map_or_else(|| format!("chapters/{:0digits$}-{slug}.md", i + 1), |ids| ids[i].clone());
        if text.contains("![") && path != Path::new("-") {
            let chapter = parser.read(i, &Source::new(text), &config)?;
            for block in chapter.blocks() {
                if let Some(model) = &block.model
                    && model["kind"] == "image"
                    && let Some(src) = model["file"].as_str()
                {
                    project.local_picture(path.parent().unwrap_or_else(|| Path::new(".")), src)?;
                }
            }
        }
        chapters.push(json!({"title":title,"file":file}));
        project.add(file, bytes)?;
        sources.push(path.to_string_lossy().into_owned());
    }
    let stem = if args.inputs.len() == 1 && args.inputs[0] != "-" {
        Path::new(&args.inputs[0]).file_stem().and_then(|s| s.to_str())
    } else {
        None
    };
    let name = args.get("name").or(stem).or_else(|| chapters[0]["title"].as_str()).unwrap_or("Book");
    let slug = Chapter::slug(name);
    let id = args.get("id").unwrap_or(if slug.is_empty() { "bundle" } else { &slug });
    let mut preset = json!({"name":name,"id":id,"locale":locale,"version":2,"configVersion":CONFIG_VERSION,"chapters":chapters,"config":config});
    for key in ["identifier", "description"] {
        if let Some(value) = args.get(key) {
            preset[key] = value.into();
        }
    }
    if let Some(file) = args.get("thumbnail") {
        let path = Path::new(file);
        let name = format!("thumbnail.{}", input::ext(path));
        let data = input::bytes(path, options.limits.file_bytes)?;
        if media::ImageInfo::read(&data).is_none() && media::svg_size(&data).is_none() {
            return Err(Failure::new("Unsupported thumbnail type"));
        }
        project.add(name.clone(), data)?;
        preset["thumbnail"] = name.into();
    }
    if let Some(dir) = args.get("fonts").filter(|_| args.command != "idml") {
        let mut families = BTreeMap::<String, Vec<Value>>::new();
        input::fonts(dir, |file, desc, data| {
            let path = format!("fonts/{file}");
            let style = if desc.italic { "italic" } else { "normal" };
            families
                .entry(desc.family.to_string())
                .or_default()
                .push(json!({"file":path,"weight":desc.weight,"style":style}));
            project.add(path, data)
        })?;
        preset["fonts"] = Value::Array(
            families.into_iter().map(|(name, variants)| json!({"name":name,"variants":variants})).collect(),
        );
    }
    if args.command == "html" {
        project.name_by_id();
    }
    if !project.resources.is_empty() {
        preset["resources"] = Value::Array(std::mem::take(&mut project.resources));
    }
    project.add("preset.json".into(), serde_json::to_vec_pretty(&preset)?.into())?;
    Ok(options.from_provider(Arc::new(project.files))?)
}
