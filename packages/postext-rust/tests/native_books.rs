//! Commands that work on several books, versions or files at once.
#![cfg(feature = "cli")]

use serde_json::{Value, json};
use std::fs;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use tempfile::tempdir;

fn run(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_postext-native"))
        .current_dir(dir)
        .env_clear()
        .stdin(Stdio::null())
        .args(args)
        .output()
        .unwrap()
}

fn report(dir: &Path, args: &[&str], code: i32) -> Value {
    let out = run(dir, &[args, &["--json"]].concat());
    let report: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("missing report {out:?}"));
    assert_eq!(out.status.code(), Some(code), "{report}");
    report
}

fn book(root: &Path, name: &str, chapters: &[(&str, &str)]) {
    let dir = root.join(name);
    fs::create_dir(&dir).unwrap();
    let list: Vec<_> = chapters.iter().map(|(file, _)| json!({"title": file, "file": file})).collect();
    let conditions = json!({"axes": {"audience": {"values": ["student", "teacher"]}},
        "variants": {"student": {"audience": "student"}, "teacher": {"audience": "teacher"}}});
    let manifest = json!({"version": 2, "id": "river", "name": "River", "locale": "en", "configVersion": 29,
        "chapters": list, "config": {"page": {"sizePreset": "a5"}, "conditions": conditions}});
    fs::write(dir.join("preset.json"), manifest.to_string()).unwrap();
    for (file, text) in chapters {
        fs::write(dir.join(file), text).unwrap();
    }
}

const ONE: &str = "# One\n\nThe river runs past the mill.\n\n:::when{audience=teacher}\nAnswer: a mill.\n:::\n";
const TWO: &str = "# Two\n\nThe children wait for the boat.\n";

#[test]
fn two_builds_of_a_book_are_compared_by_page() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    book(dir, "base", &[("1.md", ONE), ("2.md", TWO)]);
    book(dir, "head", &[("1.md", ONE), ("2.md", &TWO.replace("boat", "ferry"))]);
    let args = ["diff", "base", "head", "--images", "pages", "--summary", "diff.md", "--title", "Changes"];
    let out = report(dir, &args, 0);
    let diff = &out["diff"];
    assert_eq!((&diff["pagesBefore"], &diff["pagesAfter"], &diff["unchanged"]), (&json!(3), &json!(3), &json!(2)));
    assert_eq!((&diff["changes"][0]["kind"], &diff["changes"][0]["after"]["chapter"]), (&json!("changed"), &json!(2)));
    assert!(fs::read(dir.join("pages/page-003-changed.png")).unwrap().starts_with(b"\x89PNG"));
    let summary = fs::read_to_string(dir.join("diff.md")).unwrap();
    assert!(summary.starts_with("### Changes\n") && summary.contains("| 3 | changed | page-003-changed.png |"));
    report(dir, &["diff", "base", "head", "--fail-on-change"], 3);
    report(dir, &["diff", "base", "base", "--fail-on-change"], 0);
    report(dir, &["diff", "base"], 2);
    let out = report(dir, &["diff", "base", "head", "--all-variants"], 0);
    assert_eq!(
        (&out["variants"][1]["variant"], &out["variants"][1]["diff"]["unchanged"]),
        (&json!("teacher"), &json!(2))
    );
}

#[test]
fn one_composition_writes_every_publication() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    book(dir, "book", &[("1.md", ONE), ("2.md", TWO)]);
    let targets = ["--pdf", "out/b.pdf", "--html", "out/site", "--epub", "out/b.epub", "--docx", "out/b.docx"];
    let more = ["--jats", "out/b.xml", "--brf", "out/b.brf", "--images", "out/pages", "--dpi", "40"];
    let out = report(dir, &[&["build", "book", "--variant", "teacher"], &targets[..], &more].concat(), 0);
    let kinds: Vec<_> = out["outputs"].as_array().unwrap().iter().map(|file| file["kind"].as_str().unwrap()).collect();
    for kind in ["pdf", "html", "epub", "docx", "jats", "brf", "image"] {
        assert!(kinds.contains(&kind), "{kind} is not in {kinds:?}");
    }
    assert_eq!(out["pages"], 3);
    // The page and the pictures say what the command of each target says.
    report(dir, &["pdf", "book", "--variant", "teacher", "-o", "alone.pdf"], 0);
    assert_eq!(fs::read(dir.join("alone.pdf")).unwrap(), fs::read(dir.join("out/b.pdf")).unwrap());
    assert!(fs::read_to_string(dir.join("out/site/index.html")).unwrap().contains("Answer"));
    assert!(fs::read_to_string(dir.join("out/b.xml")).unwrap().contains("Answer"));
    report(dir, &["build", "book"], 2);
    report(dir, &["build", "book", "--pdf", "x.pdf", "--watch"], 2);
}

#[test]
fn pages_are_painted_as_printed_and_by_several_workers() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    book(dir, "book", &[("1.md", ONE), ("2.md", TWO)]);
    let read = |name: &str| fs::read(dir.join(name)).unwrap();
    report(dir, &["images", "book", "--dpi", "50", "--jobs", "1", "-o", "one"], 0);
    let out = report(dir, &["images", "book", "--dpi", "50", "--jobs", "4", "-o", "many"], 0);
    let names: Vec<_> = out["outputs"].as_array().unwrap().iter().map(|o| o["path"].as_str().unwrap()).collect();
    assert!(names.is_sorted() && names.len() == 3, "{names:?}");
    for n in 1..=3 {
        assert!(read(&format!("one/page-00{n}.png")) == read(&format!("many/page-00{n}.png")));
    }
    report(dir, &["image", "book", "--page", "#1", "--dpi", "50", "--print-preview", "-o", "print.png"], 0);
    assert!(read("print.png") != read("one/page-001.png"));
    report(dir, &["image", "book", "--page", "#1", "--print-preview", "-o", "print.svg"], 2);
}

#[test]
fn an_epub_tells_its_weight_and_the_fee_of_its_store() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    book(dir, "book", &[("1.md", ONE)]);
    let args = ["epub", "book", "--optimize-images", "--max-image-side", "800", "--image-quality", "70"];
    let out = report(dir, &[&args[..], &["--marketplace", "co.uk", "-o", "b.epub"]].concat(), 0);
    let own = &out["outputs"][0]["report"];
    assert_eq!((&own["delivery"]["currency"], &own["totalBytes"]), (&json!("GBP"), &out["outputs"][0]["bytes"]));
    let text = run(dir, &["epub", "book", "-o", "c.epub"]).stderr;
    assert!(String::from_utf8(text).unwrap().contains("delivery on amazon.com: 0.0"));
    report(dir, &["build", "book", "--epub", "d.epub", "--convert-webp", "--marketplace", "de"], 0);
    report(dir, &["epub", "book", "--marketplace", "nowhere"], 2);
    report(dir, &["epub", "book", "--image-quality", "0"], 2);
}

#[test]
fn the_targets_of_a_run_decide_where_its_formulas_go() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    book(dir, "book", &[("1.md", "# One\n\nThe energy $E=mc^2$ is here.\n")]);
    let args = ["pdf", "book", "-o", "b.pdf", "--formula-mathml"];
    let out = report(dir, &[&args[..], &["structure", "--pdfua", "2"]].concat(), 0);
    assert!(out["warnings"].as_array().unwrap().iter().all(|w| w["kind"] != "pdfConformanceConflict"), "{out}");
    let bytes = fs::read(dir.join("b.pdf")).unwrap();
    assert!(bytes.windows(8).any(|w| w == b"/S /math"));
    let out = report(dir, &[&args[..], &["structure"]].concat(), 0);
    assert!(out["warnings"].as_array().unwrap().iter().any(|w| w["kind"] == "pdfConformanceConflict"));
    report(dir, &[&args[..], &["always"]].concat(), 2);
}

#[test]
fn a_build_takes_the_versions_of_its_schemas() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    book(dir, "book", &[("1.md", ONE)]);
    let files = ["build", "book", "--jats", "b.xml", "--bits", "c.xml"];
    report(dir, &[&files[..], &["--jats-version", "1.3", "--bits-version", "2.1"]].concat(), 0);
    assert!(fs::read_to_string(dir.join("b.xml")).unwrap().contains("dtd-version=\"1.3\""));
    assert!(fs::read_to_string(dir.join("c.xml")).unwrap().contains("dtd-version=\"2.1\""));
    report(dir, &["pdf", "book", "--die-line", "none", "-o", "d.pdf"], 0);
    report(dir, &["pdf", "book", "--die-line", "ink", "-o", "d.pdf"], 2);
}

#[test]
fn each_variant_goes_to_its_own_file() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    book(dir, "book", &[("1.md", ONE)]);
    let out = report(dir, &["jats", "book", "--all-variants", "--jobs", "2", "-o", "b.xml"], 0);
    let files: Vec<_> =
        out["outputs"].as_array().unwrap().iter().map(|file| (&file["path"], &file["bookVariant"])).collect();
    let expected = [("b.student.xml", "student"), ("b.teacher.xml", "teacher")].map(|(a, b)| (json!(a), json!(b)));
    assert_eq!(files, expected.iter().map(|(a, b)| (a, b)).collect::<Vec<_>>());
    let read = |name: &str| fs::read_to_string(dir.join(name)).unwrap();
    assert!(read("b.teacher.xml").contains("Answer") && !read("b.student.xml").contains("Answer"));
    let args = ["build", "book", "--variants", "teacher", "--pdf", "{variant}/b.pdf"];
    assert_eq!(report(dir, &args, 0)["variants"][0]["pages"], 1);
    assert!(dir.join("teacher/b.pdf").is_file());
    for args in [
        &["pdf", "book", "--variants", "editor"][..],
        &["pdf", "book", "--all-variants", "--variant", "teacher"],
        &["pdf", "book", "--all-variants", "-o", "-"],
        &["pdf", "book", "--all-variants", "--out-pattern", "{name}.pdf"],
    ] {
        report(dir, args, 2);
    }
}

#[test]
fn chapters_of_another_book_join_a_book() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    book(dir, "base", &[("1.md", ONE)]);
    book(dir, "part", &[("2.md", &TWO.replace("# Two", "# Two {startAt=2}"))]);
    fs::write(dir.join("03-three.md"), "# Three\n\nHome.\n").unwrap();
    let args = ["join", "base", "part", "03-three.md"];
    let plan = report(dir, &[&args[..], &["--dry-run"]].concat(), 0);
    assert_eq!(plan["join"]["choices"].as_array().unwrap().len(), 2, "{plan}");
    let out = report(dir, &[&args[..], &["-o", "whole"]].concat(), 0);
    assert_eq!(out["join"]["part"], plan["join"]["part"]);
    assert_eq!(report(dir, &["info", "whole"], 0)["chapters"].as_array().unwrap().len(), 3);
    report(dir, &[&args[..], &["--chapters", "add", "-o", "other"]].concat(), 2);
    report(dir, &["join", "base"], 2);
}

#[test]
fn the_cover_of_a_version_is_written_with_its_sheet() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    book(dir, "book", &[("1.md", ONE), ("2.md", TWO)]);
    let path = dir.join("book/preset.json");
    let mut manifest: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    manifest["config"]["production"] = json!({"versions": [
        {"id": "paper", "binding": "perfect", "isbn": "978-84-376-0494-7", "spineOverride": 12},
        {"id": "boards", "binding": "case-round", "flaps": true, "spineOverride": 20}]});
    manifest["config"]["cover"] = json!({"background": {"hex": "#224466", "model": "hex"}});
    manifest["coverMarkdown"] = "cover.md".into();
    fs::write(dir.join("book/cover.md"), ":::frame{slot=\"front\"}\nRiver\n:::\n").unwrap();
    fs::write(&path, manifest.to_string()).unwrap();
    let out = report(dir, &["cover", "book"], 0);
    assert_eq!((&out["cover"]["version"], &out["cover"]["spineMm"]), (&json!("paper"), &json!(12.0)));
    assert!(fs::read(dir.join("book-cover.pdf")).unwrap().starts_with(b"%PDF"));
    let png = |args: &[&str]| {
        report(dir, &[&["cover", "book", "--dpi", "50", "-o", "c.png"], args].concat(), 0);
        let bytes = fs::read(dir.join("c.png")).unwrap();
        u32::from_be_bytes(bytes[16..20].try_into().unwrap())
    };
    let (front, sheet) = (png(&[]), png(&["--zone", "sheet"]));
    assert!(sheet > 2 * front, "{front} {sheet}");
    assert!(png(&["--guides"]) > 2 * front);
    assert!(png(&["--print-version", "boards", "--sheet", "jacket", "--zone", "spine"]) < front);
    report(dir, &["cover", "book", "--print-version", "none"], 1);
    report(dir, &["cover", "book", "--sheet", "jacket"], 1);
    report(dir, &["cover", "book", "--sheet", "box"], 2);
    report(dir, &["cover", "book", "--zone", "flapBack", "-o", "c.png"], 2);
    // An EPUB takes the front of the print cover.
    report(dir, &["epub", "book", "-o", "b.epub"], 0);
    let epub = fs::read(dir.join("b.epub")).unwrap();
    assert!(epub.windows(9).any(|name| name == b"cover.jpg"));
}

#[test]
fn a_proof_keeps_the_text_of_every_version() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    book(dir, "book", &[("1.md", ONE), ("2.md", TWO)]);
    let text = |name: &str| fs::read_to_string(dir.join(name).join("index.html")).unwrap();
    report(dir, &["html", "book", "--variant", "student", "-o", "student"], 0);
    assert!(!text("student").contains("Answer"));
    let out = report(dir, &["html", "book", "--variant", "student", "--review-conditions", "-o", "proof"], 0);
    assert!(text("proof").contains("Answer") && text("proof").contains("audience: teacher"), "{out}");
    assert_eq!(out["warnings"], json!([]));
    let pages = report(dir, &["pdf", "book", "--review-conditions", "-o", "proof.pdf"], 0);
    assert_eq!(pages["pages"], out["pages"]);
    report(dir, &["build", "book", "--review-conditions", "--pdf", "a.pdf"], 2);
}

#[test]
fn one_page_has_every_version_and_the_answers_go_to_a_file_of_their_own() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    let choice = "\n\n:::exercise\nPick a plant.\n\n- [x] Moss\n- [ ] Wolf\n:::\n";
    book(dir, "book", &[("1.md", ONE), ("2.md", &format!("{TWO}{choice}"))]);
    let text = |name: &str| fs::read_to_string(dir.join(name)).unwrap();
    let out = report(dir, &["html", "book", "--switcher", "-o", "all.html", "--answer-key", "key.json"], 0);
    let names: Vec<_> = out["versions"].as_array().unwrap().iter().map(|v| &v["variant"]).collect();
    assert_eq!(names, ["student", "teacher"]);
    assert_eq!(out["versions"][0]["pages"], out["pages"]);
    assert_eq!(out["outputs"][1]["kind"], "answer-key");
    let page = text("all.html");
    let (first, other) = page.split_once("<template data-pt-version=\"teacher\">").unwrap();
    assert!(!first.contains("Answer") && other.contains("Answer"));
    let key: serde_json::Value = serde_json::from_str(&text("key.json")).unwrap();
    assert_eq!(key["exercises"][0]["key"], "a) Moss");
    report(dir, &["html", "book", "--switcher", "--variant", "teacher", "--variants", "teacher,student", "-o", "t"], 0);
    assert!(text("t/index.html").contains("<template data-pt-version=\"student\">"));
    let flow = ["html", "book", "--layout", "reflowable", "-o"];
    report(dir, &[&flow[..], &["one.html", "--variant", "teacher"]].concat(), 0);
    report(dir, &[&flow[..], &["both.html", "--switcher"]].concat(), 0);
    let fonts = |name: &str| text(name).matches("@font-face{").count();
    assert!(fonts("one.html") > 0 && fonts("both.html") == fonts("one.html"));
    for wrong in
        [&["--review-conditions"][..], &["--variant", "other"], &["--variants", "teacher", "--variant", "student"]]
    {
        report(dir, &[&["html", "book", "--switcher", "-o", "no.html"], wrong].concat(), 2);
    }
    report(dir, &["html", "book", "--exercise-keys", "omit", "-o", "quiet.html"], 0);
    assert!(text("all.html").contains("\"correct\":[1]") && !text("quiet.html").contains("\"correct\":["));
    report(dir, &["epub", "book", "--exercise-keys", "none", "-o", "b.epub"], 2);
    report(dir, &["epub", "book", "--all-variants", "-o", "b.epub", "--answer-key", "k.json"], 0);
    assert_eq!(text("k.student.json"), text("k.teacher.json"));
}

#[test]
fn a_picture_beside_a_page_has_the_name_of_its_resource() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    fs::create_dir_all(dir.join("pics/sub")).unwrap();
    let art = |colour: &str| {
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="9"><path d="M0 0h20v9z" fill="{colour}"/></svg>"#
        )
    };
    fs::write(dir.join("pics/sub/Old Map.SVG"), art("red")).unwrap();
    fs::write(dir.join("pics/b.svg"), art("blue")).unwrap();
    let list = json!([{"id": "The map", "typeId": "figure", "kind": "svg", "file": "sub/Old Map.SVG"},
        {"id": "the-map", "typeId": "figure", "kind": "svg", "file": "b.svg"}]);
    fs::write(dir.join("pics/resources.json"), list.to_string()).unwrap();
    fs::write(dir.join("a.md"), "# A\n\n::resource{id=\"The map\"}\n\n::resource{id=\"the-map\"}\n").unwrap();
    report(dir, &["html", "a.md", "--resources", "pics", "-o", "out"], 0);
    let page = fs::read_to_string(dir.join("out/index.html")).unwrap();
    for (name, colour) in [("resources_the-map.svg", "red"), ("resources_the-map-2.svg", "blue")] {
        assert!(page.contains(&format!("src=\"assets/{name}\"")), "{name}");
        assert_eq!(fs::read_to_string(dir.join("out/assets").join(name)).unwrap(), art(colour));
    }
}

/// The regular Open Sans under a name that no machine has.
fn installed(root: &Path) {
    let library = postext::engine::FontLibrary::bundled().unwrap();
    let id = library.select("Open Sans", 400, false).unwrap();
    let mut data = library.iter().find(|(own, _)| *own == id).unwrap().1.bytes().to_vec();
    let wide = |text: &str| text.encode_utf16().flat_map(u16::to_be_bytes).collect::<Vec<_>>();
    let (from, to) = (wide("Open Sans"), wide("Opxn Sans"));
    while let Some(at) = data.windows(from.len()).position(|part| part == from) {
        data[at..at + to.len()].copy_from_slice(&to);
    }
    for folder in ["Library/Fonts", ".local/share/fonts/more", "Microsoft/Windows/Fonts"] {
        fs::create_dir_all(root.join(folder)).unwrap();
        fs::write(root.join(folder).join("opxn.ttf"), &data).unwrap();
        fs::write(root.join(folder).join("broken.otf"), "none").unwrap();
    }
}

#[test]
fn installed_fonts_are_read_only_when_asked() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    installed(dir);
    fs::write(dir.join("a.md"), "Text of the book.\n").unwrap();
    let info = |more: &[&str]| {
        let set = "bodyText.fontFamily=Opxn Sans";
        let out = Command::new(env!("CARGO_BIN_EXE_postext-native"))
            .current_dir(dir)
            .env_clear()
            .envs([("HOME", dir), ("LOCALAPPDATA", dir)])
            .args([&["info", "a.md", "--pages", "--json", "--set", set], more].concat())
            .output()
            .unwrap();
        let data: Value = serde_json::from_slice(&out.stdout).unwrap();
        let fonts = data["fonts"].as_array().unwrap();
        let own = fonts.iter().find(|font| font["family"] == "Opxn Sans").unwrap();
        (own["source"].clone(), data["warnings"].to_string())
    };
    let (source, warnings) = info(&[]);
    assert!(source == "fallback" && warnings.contains("missingFont"), "{source} {warnings}");
    let (source, warnings) = info(&["--system-fonts"]);
    assert!(source != "fallback" && !warnings.contains("missingFont"), "{source} {warnings}");
}

#[test]
fn the_conditions_of_every_version_are_checked() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    let text = format!("{ONE}\nSold by :var{{shop}} for the :when[class]{{audience=pupil}}.\n");
    book(dir, "book", &[("1.md", &text)]);
    let out = report(dir, &["check", "book", "--all-variants"], 0);
    assert_eq!(out["variants"], json!({"student": 2, "teacher": 2}));
    let warnings = out["warnings"].as_array().unwrap();
    let of = |kind: &str| warnings.iter().filter(|w| w["kind"] == kind).collect::<Vec<_>>();
    // What the version checked shows, and then each version with its name.
    assert_eq!(of("condition").len(), 3);
    let missing = of("condition.variableUndefined");
    assert_eq!((missing.len(), &missing[1]["data"]["variant"]), (2, &json!("teacher")));
    assert!(missing[0]["message"].as_str().unwrap().starts_with("[student] The variable \"shop\""));
    fs::write(dir.join("one.md"), "Text.").unwrap();
    let out = report(dir, &["check", "one.md", "--all-variants"], 0);
    assert_eq!((&out["warnings"][0]["severity"], out.get("variants")), (&json!("info"), None));
}

#[test]
fn downloaded_families_are_read_from_the_cache() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    let family = dir.join("cache/fonts/river-serif");
    fs::create_dir_all(&family).unwrap();
    let meta = json!({"available": true, "weights": [400, 700], "styles": ["normal"], "v": 3});
    fs::write(family.join("meta.json"), meta.to_string()).unwrap();
    fs::write(family.join("400-normal.ttf"), include_bytes!("../../postext-cli/fonts/EBGaramond-400.ttf")).unwrap();
    fs::write(dir.join("one.md"), "Water and **iron**.").unwrap();
    let book = ["one.md", "--cache-dir", "cache", "--set", "bodyText.fontFamily=River Serif"];
    let out = report(dir, &[&["info", "--offline"], &book[..]].concat(), 0);
    let fonts = out["fonts"].as_array().unwrap();
    let river = fonts.iter().find(|f| f["family"] == "River Serif").unwrap();
    assert_eq!(*river, json!({"family": "River Serif", "source": "cache", "variants": ["400"]}));
    // Only what the cache has is counted without the network.
    let out = report(dir, &[&["fonts", "--offline"], &book[..]].concat(), 0);
    assert_eq!(out["fonts"]["families"], json!([{"family": "River Serif", "files": 1, "source": "google"}]));
    let args = ["fonts", "River Serif", "Nowhere", "--offline", "--cache-dir", "cache", "--weights", "400"];
    let out = report(dir, &args, 1);
    assert_eq!(
        (&out["fonts"]["families"][0]["files"], &out["warnings"][0]["kind"]),
        (&json!(1), &json!("fontUnavailable"))
    );
    report(dir, &["fonts", "River Serif", "--offline", "--cache-dir", "cache", "--weights", "bold"], 2);
}

#[test]
fn idml_fonts_are_output_files_for_packed_and_unpacked_books() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    book(dir, "book", &[("1.md", ONE)]);
    report(dir, &["pack", "book", "-o", "river.postext"], 0);
    for (input, dest) in [("book", "folder"), ("river.postext", "archive")] {
        fs::create_dir(dir.join(dest)).unwrap();
        let target = format!("{dest}/river.idml");
        let out = report(dir, &["idml", input, "--fonts", "-o", &target], 0);
        let faces = dir.join(dest).join("Document fonts");
        assert!(dir.join(target).is_file());
        assert!(faces.read_dir().unwrap().any(|entry| entry.unwrap().metadata().unwrap().len() > 0), "{out}");
        report(dir, &["idml", input, "--fonts", "-o", "-"], 2);
        report(dir, &["pdf", input, "--fonts", dest, "-o", "unused.pdf"], 2);
    }
    assert_eq!(fs::read(dir.join("folder/river.idml")).unwrap(), fs::read(dir.join("archive/river.idml")).unwrap());
}

#[test]
fn an_indesign_document_holds_every_version() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    book(dir, "book", &[("1.md", ONE)]);
    // The names of the conditions of a document, and whether it has the answer.
    let read = |name: &str| {
        report(dir, &["import-idml", name, "-o", "back", "--force"], 0);
        let preset: Value = serde_json::from_slice(&fs::read(dir.join("back/preset.json")).unwrap()).unwrap();
        let text = preset["chapters"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| fs::read_to_string(dir.join("back").join(c["file"].as_str().unwrap())));
        let text = text.map(Result::unwrap).collect::<String>();
        fs::remove_dir_all(dir.join("back")).unwrap();
        (preset["config"]["conditions"]["axes"].is_object(), text)
    };
    report(dir, &["idml", "book", "--variant", "student", "-o", "all.idml"], 0);
    let (axes, text) = read("all.idml");
    assert!(axes && text.contains(":::when{audience=teacher}") && text.contains("Answer: a mill."), "{text}");
    report(dir, &["idml", "book", "--conditions", "active", "-o", "one.idml"], 0);
    let (axes, text) = read("one.idml");
    assert!(!axes && !text.contains("Answer"), "{text}");
    report(dir, &["idml", "book", "--conditions", "both", "-o", "two.idml"], 2);
    // The other files of a build show the active version alone.
    report(dir, &["build", "book", "--idml", "b.idml", "--html", "b.html"], 0);
    assert!(read("b.idml").1.contains("Answer"));
    assert!(!fs::read_to_string(dir.join("b.html")).unwrap().contains("Answer"));
    report(dir, &["build", "book", "--idml", "c.idml", "--idml-conditions", "active"], 0);
    assert!(!read("c.idml").1.contains("Answer"));
}

#[test]
fn the_pages_of_an_html_file_stand_in_rows_or_in_a_column() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    book(dir, "book", &[("1.md", ONE)]);
    for (mode, rows) in [("multi", true), ("single", false)] {
        report(dir, &["html", "book", "--mode", mode, "-o", "b.html"], 0);
        assert_eq!(fs::read_to_string(dir.join("b.html")).unwrap().contains("flex-flow:row wrap"), rows);
    }
    report(dir, &["html", "book", "--mode", "grid", "-o", "b.html"], 2);
}

/// Answer each request with the next text. Returns what was asked.
#[cfg(feature = "download")]
fn serve(answers: Vec<(&'static str, &'static str)>) -> (String, std::thread::JoinHandle<Vec<String>>) {
    use std::io::{BufRead, BufReader, Read, Write};
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", server.local_addr().unwrap());
    let run = move || {
        let mut asked = Vec::new();
        for (status, answer) in answers {
            let (stream, _) = server.accept().unwrap();
            let mut input = BufReader::new(stream);
            let (mut head, mut length) = (String::new(), 0);
            loop {
                let mut line = String::new();
                input.read_line(&mut line).unwrap();
                if line.trim().is_empty() {
                    break;
                }
                if let Some(n) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    length = n.trim().parse().unwrap();
                }
                head += &line;
            }
            let mut data = vec![0; length];
            input.read_exact(&mut data).unwrap();
            asked.push(head + &String::from_utf8(data).unwrap());
            let size = answer.len();
            let mut stream = input.into_inner();
            write!(stream, "HTTP/1.1 {status}\r\nContent-Length: {size}\r\nConnection: close\r\n\r\n{answer}").unwrap();
        }
        asked
    };
    (address, std::thread::spawn(run))
}

#[cfg(feature = "download")]
#[test]
fn a_comparison_is_told_on_the_request_of_the_job() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    book(dir, "base", &[("1.md", ONE)]);
    book(dir, "head", &[("1.md", &ONE.replace("mill", "bridge"))]);
    let compare = |address: &str, host: &str| {
        let out = Command::new(env!("CARGO_BIN_EXE_postext-native"))
            .current_dir(dir)
            .env_clear()
            .envs([("CI_API_V4_URL", address), ("CI_PROJECT_ID", "42"), ("CI_MERGE_REQUEST_IID", "7")])
            .env("POSTEXT_GITLAB_TOKEN", "secret")
            .args(["diff", "base", "head", "--json", "--artifacts-url", "https://git.example/pages", "--comment", host])
            .output()
            .unwrap();
        (out.status.code(), serde_json::from_slice::<Value>(&out.stdout).unwrap())
    };
    let (address, server) = serve(vec![("200 OK", "[]"), ("201 Created", "{}")]);
    let (code, out) = compare(&address, "gitlab");
    assert_eq!((code, &out["comment"]["action"]), (Some(0), &json!("posted")), "{out}");
    let asked = server.join().unwrap();
    assert!(asked[0].starts_with("GET /projects/42/merge_requests/7/notes?per_page=100"), "{asked:?}");
    assert!(asked.iter().all(|a| a.to_ascii_lowercase().contains("private-token: secret")));
    assert!(asked[1].starts_with("POST /projects/42/merge_requests/7/notes "), "{asked:?}");
    assert!(asked[1].contains("1 changed") && asked[1].contains("[download](https://git.example/pages)"), "{asked:?}");
    // A host that refuses the note does not undo the comparison.
    let (address, server) = serve(vec![("403 Forbidden", "no access")]);
    let (code, out) = compare(&address, "gitlab");
    server.join().unwrap();
    assert_eq!((code, &out["warnings"][0]["kind"]), (Some(0), &json!("diff.commentFailed")));
    let message = out["warnings"][0]["message"].as_str().unwrap();
    assert!(message.contains("HTTP 403 no access") && !message.contains("secret"), "{message}");
    let (code, out) = compare("", "azure");
    assert_eq!((code, &out["comment"]["action"]), (Some(0), &json!("skipped")));
    assert_eq!(compare("", "github").0, Some(2));
}
