//! The font folders of the operating system and of its user, read only with
//! `--system-fonts`. A run never reads them unasked, so a book has the same
//! pages in a container and on the machine of its author.
//!
//! These folders hold hundreds of megabytes. The name table of each file is
//! read once per process, and whole files only for the families that the
//! book asks for.
use super::ext;
use postext::engine::{Document, FontDescriptor, FontLibrary};
use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

const FILE: u64 = 128 << 20;

struct Entry {
    path: PathBuf,
    /// The names of the family in lower case, or none when only the whole
    /// file can tell them (WOFF2).
    names: Option<Vec<String>>,
}

/// The folders of a platform, the user's first.
fn folders(platform: &str, home: Option<PathBuf>, env: impl Fn(&str) -> Option<OsString>) -> Vec<PathBuf> {
    let env = |key: &str| env(key).filter(|v| !v.is_empty()).map(PathBuf::from);
    let home = home.unwrap_or_default();
    match platform {
        "windows" => {
            let local = env("LOCALAPPDATA").or_else(|| Some(env("USERPROFILE")?.join("AppData").join("Local")));
            let system = env("WINDIR").or_else(|| env("SystemRoot")).unwrap_or_else(|| "C:\\Windows".into());
            local
                .map(|dir| dir.join("Microsoft").join("Windows").join("Fonts"))
                .into_iter()
                .chain([system.join("Fonts")])
                .collect()
        }
        "macos" => {
            vec![home.join("Library/Fonts"), "/Library/Fonts".into(), "/System/Library/Fonts".into()]
        }
        _ => vec![
            env("XDG_DATA_HOME").unwrap_or_else(|| home.join(".local/share")).join("fonts"),
            home.join(".fonts"),
            "/usr/local/share/fonts".into(),
            "/usr/share/fonts".into(),
        ],
    }
}

fn part(file: &mut File, at: u64, size: usize) -> Option<Vec<u8>> {
    file.seek(SeekFrom::Start(at)).ok()?;
    let mut out = vec![0; size];
    file.read_exact(&mut out).ok()?;
    Some(out)
}

fn short(data: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_be_bytes(data.get(at..at + 2)?.try_into().ok()?).into())
}

fn long(data: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_be_bytes(data.get(at..at + 4)?.try_into().ok()?) as usize)
}

/// The family names (1 and 16) of an SFNT file, from its name table alone.
fn names(path: &Path) -> Option<Vec<String>> {
    let mut file = File::open(path).ok()?;
    let head = part(&mut file, 0, 12)?;
    let list = part(&mut file, 12, short(&head, 4)?.min(512) * 16)?;
    let entry = list.as_chunks::<16>().0.iter().find(|entry| entry.starts_with(b"name"))?;
    let table = part(&mut file, long(entry, 8)? as u64, long(entry, 12)?.min(8 << 20))?;
    let strings = short(&table, 4)?;
    let mut out = Vec::new();
    for i in 0..short(&table, 2)? {
        let at = 6 + i * 12;
        let (platform, id) = (short(&table, at)?, short(&table, at + 6)?);
        if !matches!(id, 1 | 16) {
            continue;
        }
        let from = strings + short(&table, at + 10)?;
        let Some(raw) = table.get(from..from + short(&table, at + 8)?) else { continue };
        let name = if platform == 1 {
            raw.iter().map(|&b| char::from(b)).collect()
        } else {
            let units: Vec<_> = raw.as_chunks().0.iter().map(|c| u16::from_be_bytes(*c)).collect();
            String::from_utf16_lossy(&units)
        };
        let name = name.trim().to_lowercase();
        if !name.is_empty() && !out.contains(&name) {
            out.push(name);
        }
    }
    Some(out)
}

/// The fonts of a folder in the order of their paths. Links are followed. A
/// file that is not readable is left out, as it is not the book's own.
fn scan(dir: &Path, depth: usize, out: &mut Vec<Entry>) {
    let Ok(list) = fs::read_dir(dir) else { return };
    let mut paths: Vec<_> = list
        .flatten()
        .filter(|item| !item.file_name().to_string_lossy().starts_with('.'))
        .map(|item| item.path())
        .collect();
    paths.sort();
    for path in paths {
        let Ok(meta) = fs::metadata(&path) else { continue };
        if meta.is_dir() {
            if depth < 16 {
                scan(&path, depth + 1, out);
            }
        } else if meta.is_file() && meta.len() <= FILE {
            let names = match ext(&path).as_str() {
                "ttf" | "otf" => match names(&path) {
                    Some(names) => Some(names),
                    None => continue,
                },
                "woff2" => None,
                _ => continue,
            };
            out.push(Entry { path, names });
        }
    }
}

fn index() -> &'static [Entry] {
    static INDEX: OnceLock<Vec<Entry>> = OnceLock::new();
    INDEX.get_or_init(|| {
        let mut out = Vec::new();
        for dir in folders(std::env::consts::OS, std::env::home_dir(), |key| std::env::var_os(key)) {
            scan(&dir, 0, &mut out);
        }
        out
    })
}

/// Register the installed files of the families that a document names.
pub fn add(library: &mut FontLibrary, doc: &Document) {
    let wanted: BTreeSet<_> = doc.font_families().iter().map(|name| name.to_lowercase()).collect();
    for entry in index() {
        if entry.names.as_ref().is_some_and(|names| !names.iter().any(|name| wanted.contains(name))) {
            continue;
        }
        let Ok(data) = fs::read(&entry.path) else { continue };
        let data: Arc<[u8]> = data.into();
        let Ok(face) = FontDescriptor::inspect(data.clone(), 0) else { continue };
        if wanted.contains(&face.family.to_lowercase()) {
            // A damaged file of the system does not stop the book.
            let _ = library.register(super::outside(doc, face, &data), data);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_of_each_platform() {
        let env = |pairs: &'static [(&str, &str)]| {
            move |key: &str| pairs.iter().find(|(name, _)| *name == key).map(|(_, value)| OsString::from(value))
        };
        let list = folders("windows", None, env(&[("LOCALAPPDATA", "L"), ("WINDIR", "W")]));
        assert_eq!(
            list,
            [Path::new("L").join("Microsoft").join("Windows").join("Fonts"), Path::new("W").join("Fonts")]
        );
        let list = folders("windows", None, env(&[("USERPROFILE", "U")]));
        assert!(list[0].starts_with(Path::new("U").join("AppData").join("Local")), "{list:?}");
        let list = folders("macos", Some("/Users/ana".into()), env(&[]));
        assert_eq!(list, ["/Users/ana/Library/Fonts", "/Library/Fonts", "/System/Library/Fonts"].map(PathBuf::from));
        let list = folders("linux", Some("/home/ana".into()), env(&[]));
        let expected =
            ["/home/ana/.local/share/fonts", "/home/ana/.fonts", "/usr/local/share/fonts", "/usr/share/fonts"];
        assert_eq!(list, expected.map(PathBuf::from));
        let list = folders("linux", Some("/home/ana".into()), env(&[("XDG_DATA_HOME", "/data")]));
        assert_eq!(list[0], Path::new("/data/fonts"));
    }

    #[test]
    fn a_folder_gives_the_families_that_are_asked_for() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("more")).unwrap();
        let fonts = FontLibrary::bundled().unwrap();
        for (i, (_, face)) in fonts.iter().enumerate() {
            fs::write(dir.path().join(format!("more/{i}.ttf")), face.bytes()).unwrap();
        }
        fs::write(dir.path().join("broken.ttf"), b"no font").unwrap();
        let mut list = Vec::new();
        scan(dir.path(), 0, &mut list);
        assert_eq!(list.len(), fonts.len());
        let garamond = list.iter().filter(|e| e.names.as_ref().unwrap().iter().any(|n| n == "eb garamond")).count();
        assert!(garamond > 0 && garamond < list.len());
    }
}
