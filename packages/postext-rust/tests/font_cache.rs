//! Font families from a local server into a cache, and from there into a book.
#![cfg(all(feature = "download", feature = "bundled-fonts"))]

use postext::{Document, Engine, Error, FontCache, FontLibrary};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

const REGULAR: &[u8] = include_bytes!("../../postext-cli/fonts/EBGaramond-400.ttf");
const BOLD: &[u8] = include_bytes!("../../postext-cli/fonts/EBGaramond-700.ttf");

/// Answers as Fontsource, Google Fonts and their file servers do. Returns
/// its address and the paths asked for.
fn server() -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let (asked, root) = (Arc::new(Mutex::new(Vec::new())), base.clone());
    let log = asked.clone();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
            let line = lines.next().unwrap().unwrap();
            let path = line.split_whitespace().nth(1).unwrap().to_owned();
            while lines.next().is_some_and(|l| l.is_ok_and(|l| !l.is_empty())) {}
            log.lock().unwrap().push(path.clone());
            let rule = |weight: u16, file: &str| {
                format!("@font-face {{ font-style: normal; font-weight: {weight}; src: url({root}/{file}); }}\n")
            };
            let body: Option<Vec<u8>> = match path.as_str() {
                "/api/river-serif" => Some(
                    json!({"type":"google","weights":[400,700],"styles":["normal","italic"],"defSubset":"latin"})
                        .to_string()
                        .into(),
                ),
                "/api/own-mono" => Some(
                    json!({"type":"other","weights":[400],"styles":["normal"],"variants":
                        {"400":{"normal":{"latin":{"url":{"ttf":format!("{root}/regular")}}}}}})
                    .to_string()
                    .into(),
                ),
                "/api/wide-sans" => Some(
                    json!({"type":"google","weights":[400,700],"styles":["normal"],"variable":true}).to_string().into(),
                ),
                "/var/wide-sans@5/wght.css" => Some("@font-face { src: url(./files/a-latin-wght.woff2); }".into()),
                "/var/wide-sans@5/files/a-latin-wght.woff2" => Some(REGULAR.into()),
                "/api/broken" => Some(json!({"type":"google","weights":[400]}).to_string().into()),
                "/css?family=River+Serif:ital,wght@0,400;0,700;1,400;1,700" => {
                    Some((rule(400, "regular") + &rule(700, "bold")).into())
                }
                "/css?family=Broken:ital,wght@0,400" => Some(rule(400, "api/broken").into()),
                "/regular" => Some(REGULAR.into()),
                "/bold" => Some(BOLD.into()),
                _ => None,
            };
            let status = if body.is_some() { "200 OK" } else { "404 Not Found" };
            let body = body.unwrap_or_default();
            _ = write!(stream, "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
            _ = stream.write_all(&body);
        }
    });
    (base, asked)
}

#[test]
fn a_family_is_downloaded_once_and_set_offline() {
    let (base, asked) = server();
    let dir = tempfile::tempdir().unwrap();
    let cache = FontCache::new(dir.path()).services(format!("{base}/api"), format!("{base}/css"));
    let mut family = cache.look_up("River Serif").unwrap().unwrap();
    let all = family.cuts();
    assert_eq!(all.len(), 4);
    assert_eq!(cache.download(&mut family, all).unwrap(), 2);
    // The service has no italics, and the record says so.
    assert_eq!(family.cuts(), [(400, false), (700, false)].into());
    let record: Value =
        serde_json::from_slice(&std::fs::read(cache.root().join("river-serif/meta.json")).unwrap()).unwrap();
    assert_eq!((&record["absent"], &record["v"]), (&json!(["400-italic", "700-italic"]), &json!(3)));
    let count = asked.lock().unwrap().len();
    let mut again = cache.look_up("River Serif").unwrap().unwrap();
    let all = again.cuts();
    assert_eq!(cache.download(&mut again, all).unwrap(), 0);
    assert_eq!(asked.lock().unwrap().len(), count);

    let mut own = cache.look_up("Own Mono").unwrap().unwrap();
    assert!(own.is_fontsource());
    assert_eq!(cache.download(&mut own, [(400, false)]).unwrap(), 1);
    assert!(cache.look_up("Nowhere").unwrap().is_none() && cache.family("Nowhere").is_none());

    let book = Document::markdown("Water and *stone* and **iron**.")
        .with_config(json!({"bodyText": {"fontFamily": "River Serif"}}))
        .unwrap();
    let mut fonts = FontLibrary::new();
    assert_eq!(FontCache::new(dir.path()).register(&book, &mut fonts), 2);
    let faces: Vec<_> = fonts.iter().map(|(_, f)| (&*f.descriptor().family, f.descriptor().weight)).collect();
    assert_eq!(faces, [("River Serif", 400), ("River Serif", 700)]);
    fonts.add_fallbacks(&FontLibrary::bundled().unwrap());
    assert_eq!(Engine::with_fonts(fonts).compose(&book).unwrap().page_count(), 1);
}

#[test]
#[cfg(feature = "publication")]
fn a_publication_carries_the_open_families_of_the_cache() {
    use postext::engine::{ExportOptions, Format};
    let (base, _) = server();
    let dir = tempfile::tempdir().unwrap();
    let cache = FontCache::new(dir.path()).services(format!("{base}/api"), format!("{base}/css"));
    let mut family = cache.look_up("River Serif").unwrap().unwrap();
    let all = family.cuts();
    cache.download(&mut family, all).unwrap();
    for closed in [false, true] {
        let own = json!([{"name": "river serif", "variants": [], "redistributable": !closed}]);
        let config = json!({"bodyText": {"fontFamily": "River Serif"}, "customFonts": own});
        let book = Document::markdown("Water and stone.").with_config(config).unwrap();
        let mut fonts = FontLibrary::new();
        assert_eq!(cache.register(&book, &mut fonts), 2);
        assert!(fonts.iter().all(|(_, face)| face.descriptor().redistributable != closed));
        let view = Engine::with_fonts(fonts).compose(&book).unwrap();
        for format in [Format::Epub, Format::HtmlReflowable] {
            let out = view.export_with(format, &ExportOptions::default(), &Default::default(), |_| ()).unwrap();
            let withheld = out.diagnostics.iter().any(|d| d.code == "font-withheld");
            assert_eq!(withheld, closed, "{format:?}");
        }
    }
}

#[test]
fn what_is_not_a_font_is_not_kept() {
    let (base, _) = server();
    let dir = tempfile::tempdir().unwrap();
    let cache = FontCache::new(dir.path()).services(format!("{base}/api"), format!("{base}/css"));
    let mut family = cache.look_up("Broken").unwrap().unwrap();
    let error = cache.download(&mut family, [(400, false)]).unwrap_err();
    assert!(matches!(error, Error::Download(_)), "{error}");
    assert!(!family.has((400, false)));
}

#[test]
fn a_family_set_at_its_axes_takes_the_variable_file() {
    let (base, asked) = server();
    let dir = tempfile::tempdir().unwrap();
    let cache = FontCache::new(dir.path())
        .services(format!("{base}/api"), format!("{base}/css"))
        .variable_service(format!("{base}/var"));
    let family = cache.look_up("Wide Sans").unwrap().unwrap();
    assert!(family.is_variable() && cache.download_variable(&family, false).unwrap());
    // The stylesheet of all the axes comes first, and that of the weight answers.
    assert!(asked.lock().unwrap().contains(&"/var/wide-sans@5/full.css".to_owned()));
    let count = asked.lock().unwrap().len();
    assert!(cache.download_variable(&family, false).unwrap() && asked.lock().unwrap().len() == count);
    assert!(!cache.download_variable(&family, true).unwrap());
    let faces = |config: Value| {
        let book = Document::markdown("Water.").with_config(config).unwrap();
        cache.register(&book, &mut FontLibrary::new())
    };
    assert_eq!(faces(json!({"bodyText": {"fontFamily": "Wide Sans"}})), 0);
    assert_eq!(faces(json!({"bodyText": {"fontFamily": "Wide Sans@wdth=80"}})), 1);
    let alias = json!([{"name": "Narrow", "family": "Wide Sans", "axes": {"wdth": 80}}]);
    assert_eq!(faces(json!({"bodyText": {"fontFamily": "Narrow"}, "fontVariations": alias})), 1);
}

#[test]
fn an_unrelated_cached_cut_does_not_change_the_default_library() {
    let dir = tempfile::tempdir().unwrap();
    let cache = FontCache::new(dir.path());
    let family = cache.root().join("eb-garamond");
    std::fs::create_dir_all(&family).unwrap();
    let meta = json!({"available":true, "weights":[400,600,700],"styles":["normal","italic"]});
    std::fs::write(family.join("meta.json"), meta.to_string()).unwrap();
    std::fs::write(family.join("600-normal.ttf"), REGULAR).unwrap();

    let mut library = FontLibrary::new();
    let plain = Document::markdown("An ordinary page.");
    assert_eq!(cache.register(&plain, &mut library), 0);
    assert_eq!(library.iter().count(), 0);

    let semi = plain.with_config(json!({"bodyText":{"fontWeight":600}})).unwrap();
    assert_eq!(cache.register(&semi, &mut library), 1);
    assert!(library.iter().any(|(_, face)| {
        let d = face.descriptor();
        d.family.as_ref() == "EB Garamond" && d.weight == 600 && !d.italic
    }));
}
