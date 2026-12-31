//! Fill the font cache before a build without network access: whole
//! families by name, or the faces that a book asks for.
use crate::{Args, Failure, Report, Result, input, settings};
use postext::{CachedFamily, Cut, FontCache, FontLibrary};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The cache of a run: `--cache-dir`, `POSTEXT_CACHE_DIR` or the folder of
/// the user, which the 1.x command shares. None where there is no user.
pub fn cache(args: &Args) -> Option<FontCache> {
    let dir = args.get("cache-dir").map(PathBuf::from).or_else(|| {
        let dir = postext::cache_dir();
        (dir.is_absolute() || std::env::var_os(postext::ENV_CACHE).is_some_and(|v| !v.is_empty())).then_some(dir)
    });
    dir.map(FontCache::new)
}

#[cfg(feature = "download")]
fn fetch(cache: &FontCache, name: &str, cuts: impl Fn(&CachedFamily) -> BTreeSet<Cut>) -> Result<Option<CachedFamily>> {
    let fail = |e: postext::Error| Failure::new(format!("{name}: {e}"));
    let Some(mut family) = cache.look_up(name).map_err(fail)? else { return Ok(None) };
    let missing = cuts(&family).into_iter().filter(|cut| !family.has(*cut)).count();
    if missing > 0 {
        let from = if family.is_fontsource() { "Fontsource" } else { "Google Fonts" };
        eprintln!("downloading {name}: {missing} face{} from {from}", if missing == 1 { "" } else { "s" });
        let wanted = cuts(&family);
        cache.download(&mut family, wanted).map_err(fail)?;
        // A face that the service lacks is answered by another one.
        let wanted = cuts(&family);
        cache.download(&mut family, wanted).map_err(fail)?;
    }
    Ok(Some(family))
}

#[cfg(not(feature = "download"))]
fn fetch(_: &FontCache, _: &str, _: impl Fn(&CachedFamily) -> BTreeSet<Cut>) -> Result<Option<CachedFamily>> {
    Err(Failure::usage(
        "This executable was built without the `download` feature: add --offline to use the cache alone",
    ))
}

/// Whether a run may ask the network for the fonts that it lacks.
pub fn online(args: &Args) -> bool {
    cfg!(feature = "download") && !args.flag("offline")
}

/// Downloads that failed. The book is set in other faces, and the report of
/// the run tells it.
static FAILED: Mutex<Vec<Value>> = Mutex::new(Vec::new());

/// The warnings of the downloads that failed since the last call.
pub fn failures() -> Vec<Value> {
    std::mem::take(&mut *FAILED.lock().unwrap_or_else(|e| e.into_inner()))
}

fn failed(name: &str, message: String) {
    let warning = json!({"kind":"fontDownload","severity":"warning","message":message,"data":{"family":name}});
    FAILED.lock().unwrap_or_else(|e| e.into_inner()).push(warning);
}

/// The variable files of a family whose axes the book sets. False when
/// Fontsource has none, and the static cuts are needed.
#[cfg(feature = "download")]
fn fetch_variable(cache: &FontCache, name: &str) -> Result<bool> {
    let fail = |e: postext::Error| Failure::new(format!("{name}: {e}"));
    let Some(family) = cache.look_up(name).map_err(fail)?.filter(CachedFamily::is_variable) else { return Ok(false) };
    let mut any = false;
    for italic in [false, true] {
        if italic && !family.cuts().iter().any(|cut| cut.1) {
            continue;
        }
        if !family.variable_file(italic).is_file() {
            let slant = if italic { "italic" } else { "normal" };
            eprintln!("downloading {name} (variable {slant}) from Fontsource");
        }
        any |= cache.download_variable(&family, italic).map_err(fail)?;
    }
    Ok(any)
}

#[cfg(not(feature = "download"))]
fn fetch_variable(_: &FontCache, _: &str) -> Result<bool> {
    Ok(false)
}

/// Add the faces of the cache that a book asks for, downloading the others
/// unless the run is offline. A download that fails does not stop the run.
pub fn add(args: &Args, doc: &postext::Document, library: &mut FontLibrary) -> Result<()> {
    let Some(cache) = cache(args) else { return Ok(()) };
    if online(args) {
        let bundled = FontLibrary::bundled()?;
        let has = |name: &str, cut: Cut| {
            let mut faces = bundled.iter().map(|(_, face)| face.descriptor());
            faces.any(|d| d.family.eq_ignore_ascii_case(name) && (d.weight, d.italic) == cut)
        };
        let varied = doc.variable_families();
        let one = |name: &str, cuts: &BTreeSet<Cut>| {
            if varied.contains(&name.to_lowercase()) {
                match fetch_variable(&cache, name) {
                    Ok(true) => return,
                    Ok(false) => (),
                    Err(failure) => failed(name, failure.message),
                }
            }
            let wanted =
                |f: &CachedFamily| f.faces(cuts.iter().copied()).into_iter().filter(|cut| !has(name, *cut)).collect();
            if let Err(failure) = fetch(&cache, name, wanted) {
                failed(name, failure.message);
            }
        };
        // The time goes in waiting for the services.
        std::thread::scope(|scope| {
            for (name, cuts) in FontCache::requests(doc, library) {
                let one = &one;
                scope.spawn(move || one(&name, &cuts));
            }
        });
    }
    cache.register(doc, library);
    Ok(())
}

pub fn run(args: &Args, report: &mut Report) -> Result<()> {
    let cache = cache(args).ok_or_else(|| Failure::usage("Give the folder of the font cache with --cache-dir"))?;
    let weights: Option<BTreeSet<u16>> = args
        .get("weights")
        .map(|list| {
            let one = |w: &str| w.trim().parse().ok().filter(|w| (1..=1000).contains(w));
            list.split(',')
                .map(one)
                .collect::<Option<_>>()
                .ok_or_else(|| Failure::usage("--weights takes weights such as 400,700"))
        })
        .transpose()?;
    let read = args.inputs.iter().all(|input| input == "-" || Path::new(input).exists());
    let (names, cuts) = if read {
        let book = input::open(args)?;
        let doc = settings::apply(&book, args, report)?;
        (FontCache::missing(&doc, &FontLibrary::new()), Some(FontCache::cuts(&doc)))
    } else {
        (args.inputs.clone(), None)
    };
    let wanted = |family: &CachedFamily| {
        let mut out = match &cuts {
            Some(cuts) => family.faces(cuts.iter().copied()),
            None => family.cuts(),
        };
        out.retain(|cut| weights.as_ref().is_none_or(|w| w.contains(&cut.0)));
        out
    };
    let mut families = Vec::new();
    let mut absent = false;
    for name in names {
        let found = if args.flag("offline") { Ok(cache.family(&name)) } else { fetch(&cache, &name, wanted) };
        let family = match found {
            // The other families do not wait for this one.
            Err(failure) if failure.code == 1 => {
                absent = true;
                let message = failure.message;
                report.warn(json!({"kind":"fontDownload","severity":"error","message":message,"data":{"family":name}}));
                continue;
            }
            found => found?,
        };
        let Some(family) = family else {
            let place = if args.flag("offline") {
                "it is not in the cache"
            } else {
                "neither Google Fonts nor Fontsource has it"
            };
            absent |= !read;
            report.warn(json!({"kind":"fontUnavailable","severity":if read { "info" } else { "error" },
                "message":format!("{name}: {place}"),"data":{"family":name}}));
            continue;
        };
        let files = wanted(&family).into_iter().filter(|cut| family.has(*cut)).count();
        let source = if family.is_fontsource() { "fontsource" } else { "google" };
        report.info(&format!("{name}: {} in {}", crate::terminal::count(files, "face"), cache.root().display()));
        families.push(json!({"family":name,"files":files,"source":source}));
    }
    report.data["fonts"] = json!({"cacheDir":cache.root(),"families":families});
    if absent { Err(Failure::new("Some families are not available")) } else { Ok(()) }
}
