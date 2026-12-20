//! Local files are an adapter policy. Do not follow a link from IDML
//! to arbitrary paths, URIs or special files on the machine.
use crate::{Args, Failure, Result, input};
use postext::engine::{
    Limits,
    publication::idml::{
        self, Code,
        import::{FontFile, LinkSource},
    },
};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    sync::Arc,
};

pub(super) fn catalogue(args: &Args, remaining: &Cell<usize>) -> Result<Vec<FontFile>> {
    let mut supplied = Vec::new();
    for dir in args.list("font-dir") {
        let root = Path::new(dir);
        if !fs::symlink_metadata(root)?.is_dir() {
            return Err(Failure::new(format!("Not a font directory {dir}")));
        }
        for (_, path) in input::tree(root, false)? {
            if !matches!(input::ext(&path).as_str(), "ttf" | "otf" | "ttc" | "otc" | "woff2") {
                continue;
            }
            let name = path.file_name().and_then(|n| n.to_str()).ok_or_else(|| Failure::new("Invalid font name"))?;
            let bytes = input::bytes(&path, remaining.get().min(Limits::default().file_bytes))?;
            remaining.set(remaining.get() - bytes.len());
            supplied.push(FontFile { name: name.to_owned(), bytes });
        }
    }
    Ok(supplied)
}

pub(super) struct Pictures<'a> {
    roots: Vec<PathBuf>,
    remaining: &'a Cell<usize>,
    loaded: RefCell<BTreeMap<String, Arc<[u8]>>>,
}
impl<'a> Pictures<'a> {
    pub fn from_args(args: &Args, remaining: &'a Cell<usize>) -> Result<Self> {
        let mut roots = Vec::new();
        if let Some(dir) = args.get("links") {
            if !fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir()) {
                return Err(Failure::new(format!("No such folder: {dir}")));
            }
            roots.push(dir.into());
        }
        Ok(Self { roots, remaining, loaded: RefCell::default() })
    }
    pub fn beside(path: &Path, remaining: &'a Cell<usize>) -> Self {
        let mut roots = Vec::new();
        if path != Path::new("-") {
            let dir = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
            roots.push(dir.to_owned());
            let links = dir.join("Links");
            if fs::symlink_metadata(&links).is_ok_and(|m| m.is_dir()) {
                roots.push(links)
            }
        }
        Self { roots, remaining, loaded: RefCell::default() }
    }
}
impl LinkSource for Pictures<'_> {
    fn get(&self, name: &str, _uri: &str) -> idml::Result<Option<Arc<[u8]>>> {
        if self.roots.is_empty()
            || name.starts_with('.')
            || name.chars().any(|c| c.is_control() || matches!(c, '/' | '\\' | ':'))
            || !matches!(
                input::ext(Path::new(name)).as_str(),
                "png"
                    | "jpg"
                    | "jpeg"
                    | "jpe"
                    | "gif"
                    | "webp"
                    | "svg"
                    | "svgz"
                    | "bmp"
                    | "avif"
                    | "heic"
                    | "psd"
                    | "tif"
                    | "tiff"
                    | "pdf"
                    | "eps"
                    | "ai"
            )
        {
            return Ok(None);
        }
        if let Some(data) = self.loaded.borrow().get(name) {
            return Ok(Some(data.clone()));
        }
        let err = |code, message| idml::Error { code, message, part: Some(name.into()) };
        for dir in &self.roots {
            let path = dir.join(name);
            match fs::symlink_metadata(&path) {
                Ok(meta) if meta.is_file() => {}
                Ok(_) => return Err(err(Code::UnsafePath, "Refusing to read a symlink or special file".into())),
                Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                Err(e) => return Err(err(Code::Malformed, e.to_string())),
            }
            let data = input::bytes(&path, self.remaining.get().min(Limits::default().file_bytes))
                .map_err(|e| err(Code::Malformed, e.message))?;
            self.remaining.set(self.remaining.get() - data.len());
            self.loaded.borrow_mut().insert(name.into(), data.clone());
            return Ok(Some(data));
        }
        Ok(None)
    }
}
