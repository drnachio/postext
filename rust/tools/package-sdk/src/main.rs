//! Release-only tool. No part of this executable runs in a customer's build.
//! Stage into a new, empty directory outside the source tree.
mod manifest;
mod source;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::{env, fs, process::Command};

/// Crates of the repository that are published by themselves.
const PUBLISHED: [&str; 1] = ["postext-verovio"];

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
type Packages = BTreeMap<String, Value>;
/// The features that the crates of the repository ask of each other.
type Asked = BTreeMap<String, BTreeSet<String>>;

fn metadata(dir: &Path) -> Result<Packages> {
    let cmd = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let run = Command::new(cmd).current_dir(dir).args(["metadata", "--format-version", "1", "--no-deps"]).output()?;
    if !run.status.success() {
        return Err(String::from_utf8_lossy(&run.stderr).to_string().into());
    }
    let mut data: Value = serde_json::from_slice(&run.stdout)?;
    let mut out = Packages::new();
    for pkg in data["packages"].as_array_mut().ok_or("no packages")? {
        out.insert(pkg["name"].as_str().ok_or("package name")?.to_owned(), pkg.take());
    }
    Ok(out)
}

fn reachable(root: &Path, sdk: &Value) -> Result<(Packages, Asked)> {
    let mut workspace = metadata(&root.join("rust"))?;
    let mut out = Packages::new();
    let mut asked = Asked::new();
    let mut queue = vec![sdk.clone()];
    while let Some(p) = queue.pop() {
        for d in p["dependencies"].as_array().ok_or("dependencies")? {
            let Some(path) = d["path"].as_str() else { continue };
            let name = d["name"].as_str().ok_or("dependency name")?;
            if PUBLISHED.contains(&name) {
                continue;
            }
            if d["optional"] != false || !d["target"].is_null() || !d["rename"].is_null() || !d["kind"].is_null() {
                return Err(format!("unhandled path dependency {d}").into());
            }
            for feature in d["features"].as_array().ok_or("dependency features")? {
                let feature = feature.as_str().ok_or("feature name")?;
                asked.entry(name.to_owned()).or_default().insert(feature.to_owned());
            }
            let expected =
                root.join("rust/crates").join(name.strip_prefix("postext-").ok_or("private package prefix")?);
            if Path::new(path).canonicalize()? != expected.canonicalize()? {
                return Err(format!("unexpected path for {name}").into());
            }
            if out.contains_key(name) {
                continue;
            }
            let pkg = workspace.remove(name).ok_or_else(|| format!("missing package {name}"))?;
            if pkg["edition"] != "2024"
                || pkg["license"] != "MIT"
                || pkg["targets"].as_array().unwrap().iter().any(|t| t["kind"][0] == "custom-build")
            {
                return Err(format!("unexpected metadata for {name}").into());
            }
            queue.push(pkg.clone());
            out.insert(name.to_owned(), pkg);
        }
    }
    for (name, features) in &asked {
        // One that brings others or a dependency has to be in the manifest.
        if features.iter().any(|f| out[name]["features"][f].as_array().is_none_or(|links| !links.is_empty())) {
            return Err(format!("unhandled features of {name}: {features:?}").into());
        }
    }
    Ok((out, asked))
}

fn copy(src: &Path, dst: &Path, relocate: Option<&source::Place>) -> Result<()> {
    let meta = src.symlink_metadata()?;
    if meta.is_dir() {
        fs::create_dir_all(dst)?;
        for entry in fs::read_dir(src)? {
            let item = entry?;
            let filename = item.file_name();
            if filename.to_string_lossy().starts_with('.') {
                continue;
            }
            copy(&item.path(), &dst.join(filename), relocate)?;
        }
    } else if !meta.is_file() {
        return Err(format!("refusing nonordinary file {}", src.display()).into());
    } else if let Some(place) = relocate
        && src.extension().is_some_and(|s| s == "rs")
    {
        let text = fs::read_to_string(src)?;
        fs::write(dst, place.relocate(&text)?)?;
    } else {
        fs::copy(src, dst)?;
    }
    Ok(())
}

fn main() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(3).unwrap();
    let dest = PathBuf::from(env::args_os().nth(1).ok_or("supply an empty destination directory")?);
    fs::create_dir_all(&dest)?;
    let dest = dest.canonicalize()?;
    if dest.starts_with(root.canonicalize()?) || fs::read_dir(&dest)?.next().is_some() {
        return Err("use an empty directory outside the checkout".into());
    }
    let folder = root.join("packages/postext-rust");
    let sdk = metadata(&folder)?.remove("postext").ok_or("SDK metadata")?;
    let (packages, asked) = reachable(root, &sdk)?;
    let manifest = manifest::render(&fs::read_to_string(folder.join("Cargo.toml"))?, &sdk, &packages)?;
    for item in ["README.md", "LICENSE", "src", "examples", "tests"] {
        copy(&folder.join(item), &dest.join(item), None)?
    }
    // The tests read a face of the command from the folder beside theirs.
    for entry in fs::read_dir(dest.join("tests"))? {
        let path = entry?.path();
        if path.extension().is_some_and(|s| s == "rs") {
            let text = fs::read_to_string(&path)?;
            fs::write(&path, text.replace("\"../../postext-cli/fonts/", "\"../packages/postext-cli/fonts/"))?;
        }
    }
    for path in [
        "rust/crates/engine/data",
        "packages/postext/icc",
        "packages/postext-cli/fonts",
        "packages/postext/src/__tests__/fixtures/bidi",
        "packages/postext/src/__tests__/raster/fixtures",
        "rust/migration/config/notice-cases.json",
        "rust/migration/mathml/cases.json",
        "rust/migration/review/cases.json",
        "packages/postext/src/jats/__fixtures__/resources",
        "packages/postext/src/jats/__fixtures__/article.md",
        "packages/postext/src/jats/__fixtures__/article.publishing.xml",
    ] {
        let target = dest.join(path);
        fs::create_dir_all(target.parent().ok_or("missing asset directory")?)?;
        copy(&root.join(path), &target, None)?
    }
    // Include each shaping and measurement fixture with its license.
    // Keep the same suite runnable from the staged folder. The archive
    // leaves them out.
    for (group, file) in [
        ("arabic", "amiri-subset.ttf"),
        ("bidi", "IBMPlexSansArabic-Regular.ttf"),
        ("indic", "noto-serif-devanagari-subset.ttf"),
        ("thai", "noto-serif-thai-subset.ttf"),
        ("cjk", "noto-serif-jp-vertical.ttf"),
        ("variable", "roboto-flex-subset.ttf"),
        ("color", "noto-emoji-colrv1-subset.ttf"),
    ] {
        let dir = Path::new("packages/postext-pdf/src/__tests__/fixtures").join(group);
        fs::create_dir_all(dest.join(&dir))?;
        for entry in [file, "OFL.txt"] {
            copy(&root.join(&dir).join(entry), &dest.join(&dir).join(entry), None)?;
        }
    }
    let mut declarations = String::new();
    let names = packages.keys().map(|name| name.replace('-', "_")).collect();
    let none = BTreeSet::new();
    for key in packages.keys() {
        let short = key.strip_prefix("postext-").unwrap();
        let module = if short == "engine" { "engine".into() } else { key.replace('-', "_") };
        let path = format!("rust/crates/{short}/src");
        let place = source::Place { name: &module, internal: &names, features: asked.get(key).unwrap_or(&none) };
        copy(&root.join(&path), &dest.join(&path), Some(&place))?;
        if module != "engine" {
            writeln!(declarations, "#[allow(dead_code, unused_imports, missing_docs)]")?;
            writeln!(declarations, "#[path = \"../{path}/lib.rs\"]\nmod {module};")?;
        }
    }
    let lib = dest.join("src/lib.rs");
    let text = fs::read_to_string(&lib)?;
    let split = text.split_once("pub use postext_engine as engine;").ok_or("missing engine export")?;
    let code = format!(
        "{}#[path = \"../rust/crates/engine/src/lib.rs\"]\npub mod engine;\n{}{}",
        split.0, declarations, split.1
    );
    fs::write(lib, code)?;
    fs::write(dest.join("Cargo.toml"), manifest)?;
    println!("Staged postext {} with {} workspace libraries in {}", sdk["version"], packages.len(), dest.display());
    Ok(())
}
