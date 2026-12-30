//! Give the macOS session library a relocatable install name. Otherwise
//! a C consumer records Cargo's absolute release/deps path, which another
//! build can replace with a different feature selection. Give each library
//! also a name of the code that it is built from.
use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

/// FNV-1a. A host only compares the result.
struct Name(u64);

impl Name {
    fn add(&mut self, bytes: &[u8]) {
        // A checkout can end its lines in another way.
        for byte in bytes.iter().filter(|b| **b != b'\r') {
            self.0 = (self.0 ^ u64::from(*byte)).wrapping_mul(0x100_0000_01b3);
        }
        self.0 = (self.0 ^ 0xff).wrapping_mul(0x100_0000_01b3);
    }
}

fn entries(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut all = fs::read_dir(dir)?.map(|e| Ok(e?.path())).collect::<io::Result<Vec<_>>>()?;
    all.retain(|path| path.file_name().is_some_and(|name| !name.to_string_lossy().starts_with('.')));
    all.sort();
    Ok(all)
}

fn read(name: &mut Name, root: &Path, path: &Path) -> io::Result<()> {
    if path.is_dir() {
        return entries(path)?.iter().try_for_each(|path| read(name, root, path));
    }
    let own = path.strip_prefix(root).unwrap_or(path);
    own.iter().for_each(|part| name.add(part.to_string_lossy().as_bytes()));
    name.add(&fs::read(path)?);
    Ok(())
}

/// The sources of the workspace, its locked dependencies and the features.
fn build(crates: &Path) -> io::Result<String> {
    let mut name = Name(0xcbf2_9ce4_8422_2325);
    let mut watched = vec![crates.join("../Cargo.lock")];
    for krate in entries(crates)? {
        watched.extend(["src", "data", "Cargo.toml"].map(|own| krate.join(own)));
    }
    for path in watched.iter().filter(|path| path.exists()) {
        println!("cargo::rerun-if-changed={}", path.display());
        read(&mut name, crates, path)?;
    }
    let mut features: Vec<_> =
        env::vars().map(|(key, _)| key).filter(|key| key.starts_with("CARGO_FEATURE_")).collect();
    features.sort();
    features.iter().for_each(|key| name.add(key.as_bytes()));
    Ok(format!("{:016x}", name.0))
}

fn main() -> io::Result<()> {
    println!("cargo::rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_VENDOR").as_deref() == Ok("apple") {
        println!("cargo::rustc-link-arg-cdylib=-Wl,-install_name,@rpath/libpostext_session.dylib");
    }
    let own = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap_or_default());
    println!("cargo::rustc-env=POSTEXT_BUILD={}", build(&own.join(".."))?);
    Ok(())
}
