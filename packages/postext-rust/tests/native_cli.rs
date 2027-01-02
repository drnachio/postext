//! Public commands, including the same trailer contract as the legacy runner.
#![cfg(feature = "cli")]

use postext::{Document, Error, Postext};
use serde_json::Value;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use tempfile::tempdir;

const BIN: &str = env!("CARGO_BIN_EXE_postext-native");

fn run(dir: &Path, args: &[&str], input: &[u8]) -> Output {
    let mut child = Command::new(BIN)
        .current_dir(dir)
        .env_clear()
        .env("PATH", "")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // A command can refuse its options and end before it reads the input.
    if let Err(e) = child.stdin.take().unwrap().write_all(input) {
        assert_eq!(e.kind(), std::io::ErrorKind::BrokenPipe, "{e}");
    }
    child.wait_with_output().unwrap()
}

fn json(out: Output, code: i32) -> Value {
    let report: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("missing report {out:?}"));
    assert_eq!(out.status.code(), Some(code), "{report}");
    assert_eq!(report["ok"], code == 0);
    assert_eq!(report["exitCode"], code);
    assert_eq!(report["engine"], "native");
    assert!(report["timings"]["total"].is_number());
    report
}

fn packages() -> std::path::PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    if root.join("packages").is_dir() { root.join("packages") } else { root.join("..") }
}

fn client(dir: &Path) -> Postext {
    Postext::with_binary(BIN).cwd(dir).env("PATH", "").offline(true)
}

#[test]
fn check_hashes_the_interchange_lines_and_numbered_contents_rows() {
    // Recorded with the released 1.149.1 command and its bundled fonts.
    // The first generated entry is a list item. Its label points past
    // the blank verso, and the paragraph is split over several lines.
    let tmp = tempdir().unwrap();
    let text = b":::toc\n\n# One\n\nThis paragraph contains enough words to reach the next line. \
        It should keep the space at a line break in its exchange tree and the printed table of contents.\n\n\
        ## Two\n\nA final sentence.\n";
    fs::write(tmp.path().join("sample.md"), text).unwrap();
    let check = json(run(tmp.path(), &["check", "sample.md", "--offline", "--json"], b""), 0);
    let layout = &check["layout"];
    assert_eq!(layout["pages"], 3);
    assert_eq!(layout["lines"], "0a056e37257a5874");
    assert_eq!(layout["places"], "3eda809790137222");
    assert_eq!(layout["pageDigests"][0]["places"], "6a7ed3ab5e1c4418");
}

#[test]
fn offline_variant_evidence_is_separate_from_css_matching() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    let cache = dir.join("cache/fonts/eb-garamond");
    fs::create_dir_all(&cache).unwrap();
    let args =
        ["check", "-", "--json", "--strict", "--offline", "--cache-dir", "cache", "--set", "bodyText.fontWeight=550"];
    for (meta, shipped) in [
        ("{}", false),
        (r#"{"available":true,"weights":[400,700]}"#, false),
        (r#"{"available":true,"weights":[550],"styles":["italic"]}"#, false),
        (r#"{"available":true,"weights":[550],"absent":["550-normal"]}"#, false),
        (r#"{"available":true,"weights":[550],"styles":[]}"#, true),
        (r#"{"available":true,"weights":[550],"styles":["normal","italic"]}"#, true),
        (r#"{"available":false,"weights":[550]}"#, false),
        ("broken", false),
    ] {
        fs::write(cache.join("meta.json"), meta).unwrap();
        let reply = json(run(dir, &args, b"Plain text."), if shipped { 3 } else { 0 });
        let font = &reply["fonts"]["fallbacks"][0];
        assert_eq!(font["requested"]["weight"], 550);
        assert_eq!(font["resolved"]["weight"], 700);
        assert_eq!(font["at"], "-:1");
        assert_eq!(font["page"], "1");
        assert_eq!(font["expected"], !shipped);
        assert_eq!(font["kind"], if shipped { "faceNotLoaded" } else { "faceSubstituted" });
        assert_eq!(reply["fonts"]["unexpected"], usize::from(shipped));
        if shipped {
            assert_eq!(reply["warnings"][0]["kind"], "fontFallback");
            assert_eq!(reply["warnings"][0]["data"]["resolved"], font["resolved"]);
        } else {
            assert!(reply["warnings"].as_array().unwrap().is_empty());
        }
    }
}

#[test]
fn loose_markdown_checks_authored_keys_once_before_applying_defaults() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    fs::write(dir.join("sample.md"), "Sample.\n").unwrap();
    let config = dir.join("style.json");
    let size = serde_json::json!({"value":19,"unit":"pt"});
    let gap = serde_json::json!({"value":7,"unit":"pt"});
    let check = |options: &[&str], code| {
        let args = ["check", "sample.md", "--offline", "--json", "--config", "style.json"];
        json(run(dir, &[&args[..], options].concat(), b""), code)["warnings"].clone()
    };
    fs::write(&config, serde_json::json!({"bodyText":{"fontSzie":size}}).to_string()).unwrap();
    let warnings = check(&[], 0);
    assert_eq!(warnings.as_array().unwrap().len(), 1);
    let warning = &warnings[0];
    assert_eq!(warning["kind"], "unknownConfigKey");
    assert_eq!(warning["severity"], "warning");
    let message = warning["message"].as_str().unwrap();
    assert!(message.contains("bodyText.fontSzie") && message.contains("did you mean \"fontSize\""));
    assert_eq!(check(&["--strict"], 3), warnings);
    assert_eq!(check(&["--fail-on", "unknownConfigKey"], 3), warnings);
    assert_eq!(check(&["--strict", "--set", &format!("bodyText.fontSzie={size}")], 3), warnings);

    fs::write(&config, serde_json::json!({"bodyText":{"fontSize":size},"layout":{"gutterWidth":gap}}).to_string())
        .unwrap();
    assert_eq!(check(&["--strict"], 0), serde_json::json!([]));
    let args = ["config", "--effective", "sample.md", "--config", "style.json", "--offline"];
    let result = run(dir, &args, b"");
    assert!(result.status.success());
    let settings: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(settings["bodyText"]["fontSize"], size);
    assert_eq!(settings["layout"]["gutterWidth"], gap);
}

#[test]
fn first_running_use_precedes_a_later_paragraph_request() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    let cache = dir.join("cache/fonts/eb-garamond");
    fs::create_dir_all(&cache).unwrap();
    fs::write(cache.join("meta.json"), r#"{"available":true,"weights":[550]}"#).unwrap();
    let cfg = serde_json::json!({"bodyText":{"fontFamily":"EB Garamond","fontWeight":550},
        "header":{"elements":[{"kind":"text","id":"h","content":"Head","fontFamily":"EB Garamond","fontWeight":550}]},
        "headings":{"fontFamily":"Open Sans","fontWeight":700}});
    fs::write(dir.join("style.json"), cfg.to_string()).unwrap();
    let args = ["check", "-", "--json", "--strict", "--offline", "--cache-dir", "cache", "--config", "style.json"];
    let result = json(run(dir, &args, b"# Opening\n\n:::pagebreak\n\nParagraph."), 3);
    let list = result["fonts"]["fallbacks"].as_array().unwrap();
    let hits = list.iter().filter(|f| f["requested"]["weight"] == 550).collect::<Vec<_>>();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0]["page"], "1");
    assert!(hits[0].get("at").is_none());
    assert_eq!(result["fonts"]["unexpected"], 1);
    assert_eq!(result["warnings"].as_array().unwrap().iter().filter(|w| w["kind"] == "fontFallback").count(), 1);
}

#[test]
fn the_help_says_that_a_webp_ignores_the_quality() {
    let tmp = tempdir().unwrap();
    for command in ["image", "images", "cover"] {
        let help = run(tmp.path(), &[command, "--help"], b"").stdout;
        let help = String::from_utf8(help).unwrap();
        assert!(help.contains("A WebP has no loss and ignores it"), "{help}");
    }
}

#[test]
fn command_clients_read_the_binary_payload_and_json_trailer() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    let api = client(dir);
    fs::write(dir.join("story.md"), "# Once\n\nBefore the storm.\n").unwrap();
    let packed = api.pack("story.md").auto_thumbnail(false).bytes().unwrap();
    assert_eq!(Document::from_bundle(&packed).unwrap().name(), "story");
    let report = api.info(packed.clone()).pages(true).run().unwrap();
    assert_eq!(report.pages, Some(1));
    assert_eq!(report.chapters[0].title, "Once");
    assert_eq!(report.chapters[0].words, 5);
    assert!(report.timings.contains_key("firstPage"));
    let html = api.html(packed.clone()).bytes().unwrap();
    assert!(html.starts_with(b"<!doctype html>") || html.starts_with(b"<!DOCTYPE html>"));
    let epub = api.epub(packed.clone()).layout("reflowable").bytes().unwrap();
    assert!(epub.starts_with(b"PK") && !epub.ends_with(b"}\n"));
    let png = api.image(packed.clone(), "#1").dpi(20).bytes().unwrap();
    assert!(png.starts_with(b"\x89PNG") && png.ends_with(b"IEND\xaeB\x60\x82"));
    let strict = api.check(packed).strict(true).set("bodyText.fontFamily", "Unavailable").run().unwrap_err();
    assert!(matches!(strict, Error::ProblemsFound(_)));
    assert!(strict.report().unwrap().warnings.iter().any(|w| w.kind == "missingFont"));
}

#[test]
fn pack_and_reopen_chapters_in_natural_order_with_local_artwork() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    fs::create_dir(dir.join("chapters")).unwrap();
    fs::write(dir.join("chapters/10.md"), "# Last\n\nThe end.").unwrap();
    fs::write(dir.join("chapters/2.md"), "# Début\n\n![A circle](a%20b.svg)").unwrap();
    fs::write(
        dir.join("chapters/a b.svg"),
        br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 30 20"><circle cx="10" cy="10" r="8"/></svg>"#,
    )
    .unwrap();
    let cmd = ["pack", "chapters", "--locale=fr", "--identifier", "stable", "--name", "A tale", "-o", "-"];
    let result = run(dir, &cmd, b"");
    assert!(result.status.success(), "{:?}", result.stderr);
    assert_eq!(result.stdout, run(dir, &cmd, b"").stdout);
    let doc = Document::from_bundle(&result.stdout).unwrap();
    assert_eq!(doc.locale(), "fr");
    assert_eq!(doc.metadata()["identifier"], "stable");
    assert_eq!(doc.chapter(0).unwrap().file.as_ref(), "chapters/01-debut.md");
    assert_eq!(doc.chapter(1).unwrap().title.as_ref(), "Last");
    assert_eq!(doc.picture("a%20b.svg").unwrap().metadata()["width"], 30.);
    assert!(doc.file("thumbnail.jpg").unwrap().starts_with(b"\xff\xd8"));
    json(run(dir, &["unpack", "-", "--json", "-o", "book"], &result.stdout), 0);
    json(run(dir, &["unpack", "-", "--json", "-o", "book"], &result.stdout), 1);
    fs::write(dir.join("book/report.md"), "not for publication").unwrap();
    let repacked = run(dir, &["pack", "book", "-o", "-"], b"");
    assert_eq!(repacked.stdout, result.stdout);
    let info = json(run(dir, &["info", "book", "--chapters", "2-", "--pages", "--json"], b""), 0);
    assert!(info["chapters"][0].get("pages").is_none());
    assert_eq!(info["chapters"][1]["pages"], 1);
    let check = json(run(dir, &["check", "-", "--preflight", "--json"], &result.stdout), 0);
    assert!(check["preflight"]["issues"].is_number());
    assert_eq!(check["layout"]["places"].as_str().unwrap().len(), 16);
    assert_eq!(check["layout"]["pageDigests"].as_array().unwrap().len() as u64, check["pages"].as_u64().unwrap());
}

#[test]
fn stdin_without_files_or_path_and_explicit_option_failures() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    let text = b"# Hello\n\nA small document.";
    let svg = run(dir, &["image", "-", "--page", "#1", "--format", "svg", "-o", "-"], text);
    assert!(svg.status.success() && String::from_utf8(svg.stdout).unwrap().contains("<svg"));
    let course = run(dir, &["scorm", "-", "--scorm-version", "1.2", "--layout", "fixed", "-o", "-"], text);
    assert!(course.status.success() && course.stdout.starts_with(b"PK"));
    assert!(fs::read_dir(dir).unwrap().next().is_none());
    for tail in [
        vec!["check", "-", "--chapters", "0"],
        vec!["check", "-", "--set", "x.999999999.y=4"],
        vec!["check", "-", "--set", "conditions=12", "--when", "lang=en"],
        vec!["check", "-", "--variant", "missing"],
        vec!["check", "-", "--not-a-real-flag"],
        vec!["check", "-", "--fail-on", "!"],
        vec!["image", "-", "--page", "#0"],
        vec!["image", "-", "--page", "1", "--dpi", "NaN"],
        vec!["image", "-", "--page", "1", "--format", "pdf"],
        vec!["html", "-", "--layout", "unknown"],
        vec!["unpack", "-", "--out", "-"],
        vec!["images", "-", "--pattern", "{n:1000000000}"],
    ] {
        let mut args = tail;
        args.push("--json");
        let report = json(run(dir, &args, text), 2);
        assert!(report["error"].is_string());
    }
    let version = run(dir, &["import-idml", "--version"], b"");
    assert!(version.status.success() && version.stdout.starts_with(b"postext "));
    let missing = json(run(dir, &["info", "missing.md", "--json"], b""), 1);
    assert!(missing["error"].as_str().unwrap().contains("missing.md"));
    assert!(fs::read_dir(dir).unwrap().next().is_none());
}

#[test]
fn writes_selected_images_and_preserves_input_on_a_policy_failure() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    fs::write(dir.join("a.md"), "# First\n\nBefore").unwrap();
    fs::write(dir.join("b.md"), "# Second\n\nAfter").unwrap();
    let report = json(
        run(
            dir,
            &[
                "images",
                "a.md",
                "b.md",
                "--pages",
                "#1,#3-",
                "--format",
                "png",
                "--dpi",
                "20",
                "--pattern",
                "p-{n:03}-{chapter}",
                "--json",
            ],
            b"",
        ),
        0,
    );
    assert_eq!(report["outputs"].as_array().unwrap().len(), 2);
    assert!(dir.join("pages/p-001-1.png").is_file());
    assert!(dir.join("pages/p-003-2.png").is_file());
    let report = json(
        run(dir, &["html", "a.md", "--set", "bodyText.fontFamily=Missing", "--fail-on", "missingFont", "--json"], b""),
        3,
    );
    assert_eq!(report["failPolicy"]["passed"], false);
    assert!(dir.join("a.html").is_file());
    json(run(dir, &["html", "a.md", "--json", "-o", "a.md"], b""), 1);
    assert_eq!(fs::read_to_string(dir.join("a.md")).unwrap(), "# First\n\nBefore");
}

#[cfg(unix)]
#[test]
fn extraction_and_discovered_pictures_refuse_links() {
    use std::os::unix::fs::symlink;
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    fs::create_dir(dir.join("target")).unwrap();
    fs::create_dir(dir.join("sink")).unwrap();
    symlink(dir.join("sink"), dir.join("target/chapters")).unwrap();
    let bundle = run(dir, &["pack", "-", "--no-auto-thumbnail", "-o", "-"], b"Hello").stdout;
    json(run(dir, &["unpack", "-", "--json", "--force", "-o", "target"], &bundle), 1);
    assert!(fs::read_dir(dir.join("sink")).unwrap().next().is_none());
    fs::write(dir.join("private"), "private").unwrap();
    symlink(dir.join("private"), dir.join("danger.svg")).unwrap();
    fs::write(dir.join("story.md"), "![secret](danger.svg)").unwrap();
    json(run(dir, &["pack", "story.md", "--json"], b""), 1);
    assert!(!dir.join("story.postext").exists());
}

#[test]
fn the_command_reports_accessibility_checks_in_the_original_files() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    let chapter = "# Book {#root}\n\n### Gap\n\nRead [Chapter 99](#root).";
    fs::write(dir.join("story.md"), chapter).unwrap();
    fs::write(
        dir.join("style.json"),
        serde_json::json!({
            "headings":{"levels":[{"level":1,"numberingTemplate":"{1}"}]},
            "bodyText":{"fontWeight":600,"color":{"model":"hex","hex":"#777777"}},
            "header":{"elements":[]},"footer":{"elements":[]},
            "contrast":{"mode":"screen"}
        })
        .to_string(),
    )
    .unwrap();
    let report = json(run(dir, &["check", "story.md", "--config", "style.json", "--json", "--strict"], b""), 3);
    assert_eq!(report["crossRefs"]["issues"], 1);
    assert_eq!(report["readingOrder"]["issues"], 1);
    assert_eq!(report["contrast"]["issues"], 1);
    let warnings = report["warnings"].as_array().unwrap();
    for (kind, at) in [
        ("readingOrder.headingSkip", "story.md:3"),
        ("crossRef.numberMismatch", "story.md:5"),
        ("contrast.lowContrast", "story.md:5"),
    ] {
        let w = warnings.iter().find(|w| w["kind"] == kind).unwrap();
        assert_eq!(w["at"], at);
    }
    let faces = report["fonts"]["fallbacks"].as_array().unwrap();
    assert!(
        faces
            .iter()
            .any(|f| f["requested"]["weight"] == 600 && f["resolved"]["weight"] == 700 && f["expected"] == true)
    );
}

#[test]
fn logical_braille_uses_no_print_fonts_and_dates_pef() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    let source = br"An equation $x^2+1$ and $\unknown{x}$.";
    let args = ["brf", "-", "-o", "out.brf", "--offline", "--font-dir", "absent", "--name", "A & B", "--json"];
    let result = json(run(dir, &args, source), 0);
    assert!(result["timings"].get("fonts").is_none());
    assert!(result["timings"].get("layout").is_none());
    assert_eq!(result["warnings"][0]["kind"], "braille.mathFallback");
    assert_eq!(result["outputs"][0]["kind"], "brf");
    let bytes = fs::read(dir.join("out.brf")).unwrap();
    assert!(bytes.ends_with(b"\r\n\x0c"));
    assert_eq!(bytes.iter().filter(|&&b| b == 12).count() as u64, result["outputs"][0]["pages"]);
    let report = json(
        run(
            dir,
            &[
                "brf",
                "-",
                "-o",
                "out.pef",
                "--json",
                "--code",
                "es",
                "--grade",
                "2",
                "--cells",
                "23",
                "--lines",
                "8",
                "--duplex",
                "--date",
                "2026-03-01",
                "--fail-on",
                "braille.gradeUnavailable",
            ],
            source,
        ),
        3,
    );
    assert_eq!(report["braille"]["grade"], 1);
    assert_eq!(report["outputs"][0]["kind"], "pef");
    let xml = fs::read_to_string(dir.join("out.pef")).unwrap();
    assert!(xml.contains(r#"<volume cols="23" rows="8" rowgap="0" duplex="true">"#));
    assert!(xml.contains("<dc:date>2026-03-01</dc:date>"));
    let pef = run(dir, &["pef", "-", "-o", "-"], b"Book");
    assert!(pef.status.success());
    // Without a date of its own the file has that of the day it is made.
    assert!(std::str::from_utf8(&pef.stdout).unwrap().contains("<dc:date>20"));
    assert_eq!(pef.stdout, run(dir, &["brf", "-", "-o", "-", "--format", "pef"], b"Book").stdout);
    for (flag, value) in
        [("--code", "en"), ("--grade", "3"), ("--format", "png"), ("--cells", "NaN"), ("--math-code", "other")]
    {
        json(run(dir, &["brf", "-", "--json", flag, value], source), 2);
    }
}

#[test]
fn scholarly_article_uses_offline_resources_and_generates_a_local_deposit() {
    let dir = tempdir().unwrap();
    let d = dir.path();
    let base = packages().join("postext/src/jats/__fixtures__");
    let resources = base.join("resources");
    let input = base.join("article.md");
    let args = [
        "jats",
        input.to_str().unwrap(),
        "--resources",
        resources.to_str().unwrap(),
        "--out",
        "print/paper.xml",
        "--crossref",
        "print/deposit.xml",
        "--depositor-name",
        "Test",
        "--depositor-email",
        "test@example.org",
        "--registrant",
        "Example",
        "--timestamp",
        "20261201090000",
        "--citation-style",
        "numbered",
        "--json",
    ];
    let result = json(run(d, &args, b""), 0);
    assert_eq!(result["outputs"][1]["kind"], "crossref");
    assert!(result["timings"]["layout"].is_null());
    assert_eq!(fs::read(d.join("print/paper.xml")).unwrap(), fs::read(base.join("article.publishing.xml")).unwrap());
    assert_eq!(fs::read(d.join("print/fig-sensors.svg")).unwrap(), fs::read(resources.join("sensors.svg")).unwrap());
    let deposit = fs::read(d.join("print/deposit.xml")).unwrap();
    assert!(std::str::from_utf8(&deposit).unwrap().contains("<timestamp>20261201090000</timestamp>"));
    json(run(d, &args, b""), 0);
    assert_eq!(deposit, fs::read(d.join("print/deposit.xml")).unwrap());
    let mut conflicting = args;
    conflicting[7] = "print/paper.xml";
    json(run(d, &conflicting, b""), 1);
    assert_eq!(fs::read(d.join("print/paper.xml")).unwrap(), fs::read(base.join("article.publishing.xml")).unwrap());
    json(
        run(
            d,
            &[
                "jats",
                input.to_str().unwrap(),
                "--resources",
                resources.to_str().unwrap(),
                "-o",
                "print/formatted.xml",
                "--json",
            ],
            b"",
        ),
        0,
    );
    let xml = fs::read_to_string(d.join("print/formatted.xml")).unwrap();
    assert!(xml.contains(r#"rid="obanor2008 viruega2011">(Obanor et al., 2008; Viruega &amp; Moral, 2011)</xref>"#));
    assert!(xml.contains("Spores per cubic metre by terrace and season <xref ref-type=\"bibr\" rid=\"obanor2008\">(Obanor et al., 2008)</xref>"));
    assert!(xml.contains("<italic>Epidemiology of olive leaf spot</italic>. Example Agrarian Press."));
    assert_eq!(
        json(run(d, &["jats", "-", "--package", "meca", "-o", "paper.zip", "--json"], b"# Manuscript"), 0)["outputs"]
            [0]["kind"],
        "jats-meca"
    );
    assert!(fs::read(d.join("paper.zip")).unwrap().starts_with(b"PK\x03\x04"));
}

#[test]
fn scholarly_commands_reject_bad_inputs_before_publishing() {
    let dir = tempdir().unwrap();
    let d = dir.path();
    for (command, key, value, code) in [
        ("bits", "--package", "pmc", 2),
        ("bits", "--bits-version", "1.4", 2),
        ("jats", "--jats-version", "2.2", 2),
        ("jats", "--crossref", "deposit.xml", 2),
        ("jats", "--references", "invalid", 2),
        ("jats", "--citation-style", "invalid", 2),
        ("jats", "--asset-dir", "../bad", 1),
    ] {
        json(run(d, &[command, "-", key, value, "-o", "test.xml", "--json"], b"# No journal"), code);
        assert!(!d.join("test.xml").exists());
    }
    let out = run(
        d,
        &["bits", "-", "--bits-version", "2.1", "--math", "tex", "-o", "-"],
        b"---\ntitle: Test\n---\n# Chapter\n\nHello.",
    );
    assert!(out.status.success());
    let xml = std::str::from_utf8(&out.stdout).unwrap();
    assert!(xml.contains("dtd-version=\"2.1\""));
    assert!(xml.contains("<book-title>Test</book-title>"));
    assert!(xml.ends_with("</book>\n"));
}

#[test]
fn optional_pdf_validation_keeps_the_pdf_without_a_target_or_a_validator() {
    let tmp = tempdir().unwrap();
    for (flag, expected) in [("none", "verapdf.noTarget"), ("2u", "verapdf.unavailable")] {
        let args = ["pdf", "-", "--offline", "--pdfa", flag, "--validate", "-o", "book.pdf", "--json"];
        let report = json(run(tmp.path(), &args, b"A whole book."), 0);
        assert!(report["warnings"].as_array().unwrap().iter().any(|w| w["kind"] == expected), "{report}");
        assert!(fs::read(tmp.path().join("book.pdf")).unwrap().starts_with(b"%PDF-"));
    }
}

#[test]
fn offline_pdf_uses_the_same_command_trailer_and_respects_output_overrides() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    let text = b"# Page\n\nA complete native PDF.";
    fs::write(dir.join("story.md"), text).unwrap();
    let api = client(dir);
    let bytes = api.pdf("story.md").accessible(true).outlines(false).color_space("grayscale").bytes().unwrap();
    assert!(bytes.starts_with(b"%PDF-1.7"));
    assert!(bytes.ends_with(b"%%EOF\n"));
    let s = String::from_utf8_lossy(&bytes);
    assert!(s.contains("/StructTreeRoot"));
    assert!(!s.contains("/Outlines"));
    let args = ["pdf", "-", "--pdfa", "4f", "--pdfua", "pdfua-2", "--no-viewer-actions", "-o", "book.pdf", "--json"];
    let result = json(run(dir, &args, text), 0);
    assert_eq!(result["outputs"][0]["kind"], "pdf");
    let a = fs::read(dir.join("book.pdf")).unwrap();
    assert!(a.starts_with(b"%PDF-2.0"));
    assert_eq!(result["outputs"][0]["bytes"], a.len());
    json(run(dir, &args, text), 0);
    assert_eq!(a, fs::read(dir.join("book.pdf")).unwrap());
    let press = api.pdf("story.md").pdfx("x4").profile("fogra39").bytes().unwrap();
    let body = String::from_utf8_lossy(&press);
    assert!(body.contains("/GTS_PDFX"));
    assert!(body.contains("/DestOutputProfile"));
    for (flag, value) in [
        ("--pdfa", "5"),
        ("--pdfua", "9"),
        ("--pdfx", "unknown"),
        ("--color-space", "lab"),
        ("--profile", "missing.icc"),
    ] {
        json(run(dir, &["pdf", "-", flag, value, "-o", "bad.pdf", "--json"], text), 2);
        assert!(!dir.join("bad.pdf").exists());
    }
}

#[test]
fn delivery_packages_and_loose_manuscripts_include_an_in_process_pdf() {
    let dir = tempdir().unwrap();
    let d = dir.path();
    let text = b"# Canopy\n\nA tree.";
    for (cmd, package) in [("jats", "meca"), ("jats", "pmc"), ("bits", "zip")] {
        let zip = format!("{package}.zip");
        let args = [cmd, "-", "--package", package, "--with-pdf", "-o", &zip, "--json"];
        let report = json(run(d, &args, text), 0);
        assert!(report["timings"]["pdf"].is_number());
        let bytes = fs::read(d.join(zip)).unwrap();
        assert!(bytes.starts_with(b"PK\x03\x04"));
        assert!(bytes.windows(4).any(|p| p == b".pdf"));
    }
    for cmd in ["jats", "bits"] {
        let file = format!("{cmd}/paper.xml");
        let args = [cmd, "-", "--with-pdf", "-o", &file, "--json"];
        let report = json(run(d, &args, text), 0);
        assert_eq!(report["outputs"][0]["kind"], "pdf");
        assert_eq!(report["outputs"][1]["kind"], cmd);
        assert!(fs::read_to_string(d.join(&file)).unwrap().contains("Canopy"));
        let data = fs::read(d.join(cmd).join("paper.pdf")).unwrap();
        assert!(data.starts_with(b"%PDF-"));
        assert!(data.ends_with(b"%%EOF\n"));
    }
    json(run(d, &["jats", "-", "--with-pdf", "-o", "same.pdf", "--json"], text), 1);
    assert!(!d.join("same.pdf").exists());
}

#[test]
fn word_designs_are_binary_exports_and_only_facsimiles_paginate() {
    use postext::engine::publication::word::WordDocument;
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    // Both files have the same date, which else is that of each export.
    let (key, moment) = ("SOURCE_DATE_EPOCH", "1772323200");
    let api = client(dir).env(key, moment);
    fs::write(dir.join("story.md"), "# Once\n\nBefore the storm.\n").unwrap();
    for variant in ["semantic", "formatted", "facsimile"] {
        let args = ["docx", "story.md", "--variant", variant, "--offline", "--no-embed-fonts", "--json"];
        let o = Command::new(BIN).current_dir(dir).env_clear().env("PATH", "").env(key, moment).args(args).output();
        let report = json(o.unwrap(), 0);
        let output = &report["outputs"][0];
        assert_eq!(output["variant"], variant);
        assert_eq!(output["kind"], "docx");
        assert_eq!(output["path"], "story.docx");
        assert_eq!(output["pages"].is_number(), variant == "facsimile");
        assert_eq!(report["timings"]["layout"].is_number(), variant == "facsimile");
        let bytes = api.docx("story.md").variant(variant).embed_fonts(false).bytes().unwrap();
        assert_eq!(bytes.len(), output["bytes"].as_u64().unwrap() as usize);
        assert_eq!(bytes, fs::read(dir.join("story.docx")).unwrap());
        assert!(!bytes.windows(6).any(|s| s == b".odttf"));
        assert!(WordDocument::open(bytes).unwrap().export_id().is_some());
        let defaults = api.docx("story.md").variant(variant).bytes().unwrap();
        assert_eq!(defaults.windows(6).any(|s| s == b".odttf"), variant != "semantic");
        assert!(WordDocument::open(defaults).unwrap().export_id().is_some());
    }
    let report = json(
        run(dir, &["docx", "-", "--no-include-source", "--no-embed-fonts", "-o", "read.docx", "--json"], b"Read me."),
        0,
    );
    assert_eq!(report["outputs"][0]["variant"], "formatted");
    assert!(WordDocument::open(fs::read(dir.join("read.docx")).unwrap()).unwrap().export_id().is_none());
    json(run(dir, &["docx", "story.md", "--variant", "book", "--json"], &[]), 2);
    json(run(dir, &["docx", "story.md", "--no-include-souce", "--json"], &[]), 2);
    json(run(dir, &["docx", "story.md", "--no-embed-fonts", "-o", "story.md", "--json"], &[]), 1);
    assert_eq!(fs::read_to_string(dir.join("story.md")).unwrap(), "# Once\n\nBefore the storm.\n");
}

#[test]
fn word_import_creates_an_editable_project_offline_and_accepts_command_clients() {
    let dir = tempdir().unwrap();
    let d = dir.path();
    let api = client(d);
    let source = "# First\n\nA whole page.\n\n# Second\n\nAnother page.\n";
    fs::write(d.join("story.md"), source).unwrap();
    api.docx("story.md").variant("semantic").out("story.docx").run().unwrap();
    let r = api.import_docx("story.docx").out("converted").run().unwrap();
    assert_eq!(r.chapters, Some(2));
    assert!(r.quality.unwrap()["paragraphs"].as_u64().unwrap() >= 4);
    let converted = postext::engine::OpenOptions::default().from_directory(d.join("converted")).unwrap();
    assert_eq!(converted.chapter_count(), 2);
    assert!(converted.chapter(1).unwrap().source.text().contains("Another page."));
    let r = json(
        run(
            d,
            &[
                "import-docx",
                "story.docx",
                "--name",
                "Été",
                "--locale",
                "fr",
                "--no-split",
                "--no-auto-thumbnail",
                "-o",
                "summer.postext",
                "--json",
            ],
            &[],
        ),
        0,
    );
    assert_eq!(r["chapters"], 1);
    let data = fs::read(d.join("summer.postext")).unwrap();
    let project = Document::from_bundle(&data).unwrap();
    assert_eq!(project.chapter_count(), 1);
    assert_eq!(project.manifest()["locale"], "fr");
    assert_eq!(project.manifest()["id"], "ete");
    assert!(project.manifest().get("thumbnail").is_none());
    let generated = json(run(d, &["import-docx", "story.docx", "-o", "pictured.postext", "--json"], &[]), 0);
    assert!(generated["timings"]["cover"].is_number());
    let project = Document::from_bundle(&fs::read(d.join("pictured.postext")).unwrap()).unwrap();
    assert!(project.file("thumbnail.jpg").unwrap().starts_with(b"\xff\xd8"));
    let dry =
        api.import_docx(fs::read(d.join("story.docx")).unwrap()).into_book("story.md").dry_run(true).run().unwrap();
    assert!(dry.ok && dry.export_id.is_some() && dry.edits.is_empty());
    assert_eq!(dry.diff.as_deref(), Some(""));
    assert_eq!(fs::read_to_string(d.join("story.md")).unwrap(), source);
}
#[test]
fn word_review_requires_a_usable_map_and_never_treats_the_book_as_an_output_folder() {
    let dir = tempdir().unwrap();
    let d = dir.path();
    fs::write(d.join("story.md"), "One\n").unwrap();
    json(
        run(
            d,
            &["docx", "story.md", "--variant", "semantic", "--no-include-source", "-o", "public.docx", "--json"],
            &[],
        ),
        0,
    );
    for (args, status) in [
        (vec!["public.docx", "story.md", "--dry-run"], 1),
        (vec!["public.docx", "story.md"], 1),
        (vec!["public.docx", "--dry-run"], 2),
        (vec!["public.docx", "story.md", "-o", "book"], 2),
        (vec!["public.docx", "story.md", "--force"], 2),
        (vec!["public.docx", "--template", "bad.json", "-o", "book"], 1),
    ] {
        let mut argv = vec!["import-docx", "--json"];
        argv.extend(args);
        let report = json(run(d, &argv, &[]), status);
        assert!(report["outputs"].as_array().unwrap().is_empty());
        assert!(!d.join("book").exists());
    }
    assert_eq!(fs::read_to_string(d.join("story.md")).unwrap(), "One\n");
    let bytes = fs::read(d.join("public.docx")).unwrap();
    let out = run(d, &["import-docx", "-", "--no-auto-thumbnail", "-o", "-"], &bytes);
    assert!(out.status.success());
    assert_eq!(Document::from_bundle(&out.stdout).unwrap().chapter_count(), 1);
}

#[test]
fn idml_bytes_files_and_named_companions_are_available_without_a_runtime() {
    use postext::engine::publication::idml::{self, Package};
    let temp = tempdir().unwrap();
    let dir = temp.path();
    let api = client(dir);
    let source = b"# First\n\nOpen the [manual](https://example.org/).\n\nSecond leaf.";
    fs::write(dir.join("story.md"), source).unwrap();
    let args = [
        "idml",
        "story.md",
        "--lines",
        "reflow",
        "--text",
        "frames",
        "--spreads",
        "single",
        "--conditions",
        "active",
        "--json",
    ];
    let result = json(run(dir, &args, &[]), 0);
    let record = &result["outputs"][0];
    assert_eq!(record["kind"], "idml");
    assert_eq!(record["path"], "story.idml");
    assert_eq!(record["pages"], 1);
    let file = fs::read(dir.join("story.idml")).unwrap();
    let command =
        api.idml("story.md").lines("reflow").text("frames").spreads("single").conditions("active").bytes().unwrap();
    assert_eq!(file, command);
    let model = idml::Document::read(&file).unwrap();
    assert_eq!(model.layout.pages().count(), 1);
    assert!(model.stories.values().any(|s| s.plain_text().contains("Second leaf.")));
    let out = run(dir, &["idml", "-", "-o", "-"], source);
    assert!(out.status.success());
    assert_eq!(Package::open(&out.stdout).unwrap().mimetype(), Some(idml::MIMETYPE));
    let target = dir.join("story.md");
    json(run(dir, &["idml", "story.md", "--out", "story.md", "--json"], &[]), 1);
    assert_eq!(fs::read(target).unwrap(), source);
    for tail in [
        vec!["--images", "external"],
        vec!["--text", "loose"],
        vec!["--spreads", "both"],
        vec!["--lines", "other"],
        vec!["--conditions", "missing"],
        vec!["--images", "link", "-o", "-"],
        vec!["--fonts", "-o", "-"],
    ] {
        let mut args = vec!["idml", "-", "--json"];
        args.extend(tail);
        json(run(dir, &args, source), 2);
    }
    let png = fs::read(packages().join("postext/src/__tests__/raster/fixtures/src.png")).unwrap();
    fs::write(dir.join("spot.png"), &png).unwrap();
    fs::write(dir.join("art.md"), "Before.\n\n![A picture](spot.png)\n\nAfter.").unwrap();
    let linked = json(run(dir, &["idml", "art.md", "--images", "link", "--json"], &[]), 0);
    let outputs = linked["outputs"].as_array().unwrap();
    assert_eq!(outputs.len(), 2, "{linked}");
    let sidecar = Path::new(outputs[0]["path"].as_str().unwrap());
    let relative = sidecar.strip_prefix(".").unwrap_or(sidecar);
    assert_eq!(relative, Path::new("Links/spot.png"));
    let archive = fs::read(dir.join("art.idml")).unwrap();
    let pkg = Package::open(&archive).unwrap();
    assert!(
        pkg.names().filter(|n| n.starts_with("Spreads/")).any(|n| pkg
            .text(n)
            .unwrap()
            .unwrap()
            .contains(r#"LinkResourceURI="file:Links/spot.png""#))
    );
    assert_eq!(fs::read(dir.join(sidecar)).unwrap(), png);
}

#[test]
fn idml_import_accepts_command_clients_and_reopens_a_native_book() {
    let temp = tempdir().unwrap();
    let dir = temp.path();
    let api = client(dir);
    fs::write(dir.join("story.md"), "# Under the moon\n\nAbove a quiet bay.").unwrap();
    let bytes = api.idml("story.md").lines("reflow").bytes().unwrap();
    let report = api
        .import_idml(bytes.clone())
        .out("book.postext")
        .layout("flow")
        .name("The tide")
        .locale("en")
        .auto_thumbnail(false)
        .quality_report(true)
        .run()
        .unwrap();
    assert_eq!(report.layout.as_deref(), Some("flow"));
    assert!(report.reason.is_some());
    assert!(report.quality.as_ref().unwrap()["counts"]["paragraphs"].as_u64().unwrap() >= 2);
    assert_eq!(report.chapters, Some(1));
    assert!(report.package.is_none());
    let saved = fs::read(dir.join("book.postext")).unwrap();
    let project = Document::from_bundle(&saved).unwrap();
    assert_eq!(project.name(), "The tide");
    assert!(project.chapters().any(|c| c.source.text().contains("quiet bay")));
    let rec = json(run(dir, &["import-idml", "-", "--json", "--layout", "pages", "-o", "editable"], &bytes), 0);
    assert_eq!(rec["outputs"][0]["kind"], "folder");
    assert_eq!(rec["layout"], "pages");
    assert!(dir.join("editable/preset.json").is_file());
    let name = dir.join("editable/new.md");
    fs::write(&name, "Existing edit").unwrap();
    json(run(dir, &["import-idml", "-", "--json", "-o", "editable"], &bytes), 1);
    assert_eq!(fs::read_to_string(name).unwrap(), "Existing edit");
    let typed = json(run(dir, &["import-idml", "-", "--json", "-o", "cover.postext"], &bytes), 0);
    assert_eq!(typed["outputs"][0]["kind"], "postext");
    let cover = Document::from_bundle(&fs::read(dir.join("cover.postext")).unwrap()).unwrap();
    let icon = cover.file(cover.manifest()["thumbnail"].as_str().unwrap()).unwrap();
    assert!(icon.starts_with(&[0xff, 0xd8]));
    for pair in [
        ["--layout", "other"],
        ["--conditions", "bad"],
        ["--changes", "drop"],
        ["--document", "absent.idml"],
        ["-o", "-"],
        ["--cache-dir", ""],
    ] {
        let rec = json(run(dir, &["import-idml", "-", "--json", pair[0], pair[1]], &bytes), 2);
        assert!(rec["outputs"].as_array().unwrap().is_empty());
    }
    json(run(dir, &["import-idml", "-", "--json", "--cache-dir", "cache", "-o", "cached.postext"], &bytes), 0);
    json(run(dir, &["import-idml", "-", "--json", "-o", "broken.postext"], b"bad"), 1);
    assert!(!dir.join("broken.postext").exists());
}

#[test]
fn importing_stdin_has_no_implicit_picture_root() {
    let temp = tempdir().unwrap();
    let dir = temp.path();
    let png = fs::read(packages().join("postext/src/__tests__/raster/fixtures/src.png")).unwrap();
    fs::write(dir.join("spot.png"), &png).unwrap();
    fs::write(dir.join("image.md"), "## Blue\n\n![A picture](spot.png)").unwrap();
    json(run(dir, &["idml", "image.md", "--images", "link", "--json"], &[]), 0);
    let bytes = fs::read(dir.join("image.idml")).unwrap();
    let bare = json(run(dir, &["import-idml", "-", "--json", "-o", "without"], &bytes), 0);
    assert_eq!(bare["missingLinks"][0]["name"], "spot.png");
    let linked = json(run(dir, &["import-idml", "-", "--links", "Links", "--json", "-o", "with"], &bytes), 0);
    assert!(linked["missingLinks"].as_array().unwrap().is_empty());
    assert_eq!(fs::read(dir.join("with/resources/spot.png")).unwrap(), png);
    #[cfg(unix)]
    {
        let folder = dir.join("alias");
        fs::create_dir(&folder).unwrap();
        std::os::unix::fs::symlink(dir.join("spot.png"), folder.join("spot.png")).unwrap();
        let err = json(run(dir, &["import-idml", "-", "--links", "alias", "--json", "-o", "denied"], &bytes), 1);
        assert!(err["error"].as_str().unwrap().contains("symlink"));
        assert!(!dir.join("denied").exists());
    }
}

#[test]
fn bundle_members_distinguish_missing_artwork_from_optional_video_files() {
    let dir = tempdir().unwrap();
    let d = dir.path();
    let input = d.join("book");
    fs::create_dir(&input).unwrap();
    fs::write(input.join("one.md"), "Luz.").unwrap();
    let mut preset = serde_json::json!({"version":1,"id":"media","name":"Media","configVersion":29,
        "locale":"es","markdown":"one.md","resources":[{"id":"art","typeId":"figure",
        "kind":"bitmap","file":"lamp.png"}]});
    let save = |doc: &Value| fs::write(input.join("preset.json"), doc.to_string()).unwrap();
    save(&preset);
    let error = json(run(d, &["check", "book", "--json"], b""), 1);
    assert_eq!(error["error"], "book: Missing file \"lamp.png\" (named in preset.json)");
    preset["resources"][0] = serde_json::json!({"id":"clip","typeId":"figure","kind":"video",
        "file":"movie.mp4","poster":"frame.png"});
    save(&preset);
    let report = json(run(d, &["check", "book", "--strict", "--json"], b""), 3);
    assert_eq!(
        report["warnings"],
        serde_json::json!([
            {"kind":"bundle","severity":"warning","message":"clip: video \"movie.mp4\" not found, ignored"},
            {"kind":"bundle","severity":"warning","message":"clip: poster \"frame.png\" not found or not a picture, ignored"}
        ])
    );
    #[cfg(unix)]
    {
        fs::write(d.join("outside"), "ignored").unwrap();
        std::os::unix::fs::symlink(d.join("outside"), input.join("frame.png")).unwrap();
        let err = json(run(d, &["check", "book", "--json"], b""), 1);
        assert!(err["error"].as_str().unwrap().contains("frame.png"));
    }
}

#[test]
fn literal_directives_are_reviewed_as_source_even_without_a_media_catalog() {
    let dir = tempdir().unwrap();
    let d = dir.path();
    fs::write(d.join("story.md"), "Mar.\n\n :::isla  \n::resource{id=uno}\n\n::figure\n").unwrap();
    let report = json(run(d, &["check", "story.md", "--json", "--strict"], b""), 3);
    let list = report["warnings"].as_array().unwrap();
    assert_eq!(list.len(), 2, "{report}");
    assert_eq!(
        list[0],
        serde_json::json!({"kind":"unknownDirective","at":"story.md:3","severity":"warning",
        "page":"1","message":"Unknown directive \":::isla\" — the line is set as text (page 1, offset 7)"})
    );
    assert_eq!(list[1]["kind"], "malformedEmbed");
    assert_eq!(list[1]["at"], "story.md:4");
    assert!(list[1]["message"].as_str().unwrap().ends_with("(page 1, offset 17)"));
}

#[test]
fn media_warnings_use_the_first_source_once_and_omit_an_unplaced_page() {
    let dir = tempdir().unwrap();
    let d = dir.path();
    let input = d.join("book");
    fs::create_dir(&input).unwrap();
    let preset = serde_json::json!({"version":1,"id":"media","name":"Media","configVersion":29,
        "locale":"es","markdown":"one.md","resources":[{"id":"clip","typeId":"figure",
        "kind":"video","caption":"Luz.","placement":{"position":"top"},
        "video":{"source":"youtube","url":"https://vimeo.com/12"}}]});
    fs::write(input.join("preset.json"), preset.to_string()).unwrap();
    for (text, at, offset, page) in [
        ("Café 🦉 :ref{id=clip}.\n\n:::pagebreak\n\n::resource{id=\"clip\"}", "one.md:1", 8, Some("1")),
        ("Isla.\n\n:::pagebreak\n\n::resource{id=\"clip\"}", "one.md:5", 21, None),
    ] {
        fs::write(input.join("one.md"), text).unwrap();
        let report = json(run(d, &["check", "book", "--json", "--offline"], b""), 0);
        let media = report["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|w| w["kind"].as_str().is_some_and(|s| s.starts_with("video")))
            .collect::<Vec<_>>();
        assert_eq!(media.len(), 2, "{report}");
        for (warning, kind) in media.iter().zip(["videoWithoutPoster", "videoUrlInvalid"]) {
            assert_eq!(warning["kind"], kind);
            assert_eq!(warning["severity"], "warning");
            assert_eq!(warning["at"], at);
            assert_eq!(warning.get("page").and_then(Value::as_str), page);
            assert!(warning["message"].as_str().unwrap().ends_with(&format!("offset {offset})")));
        }
    }
}

#[test]
fn the_settings_of_a_book_and_their_schema_need_no_host() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    let read = |args: &[&str]| -> Value {
        let out = run(dir, args, b"");
        assert!(out.status.success(), "{out:?}");
        serde_json::from_slice(&out.stdout).unwrap()
    };
    let schema = read(&["config", "--json-schema", "--section", "bodyText"]);
    assert_eq!(schema["title"], "Postext configuration: bodyText");
    assert!(schema["$defs"].as_object().unwrap().len() < 40);
    assert_eq!(read(&["config", "--json-schema"])["$schema"], schema["$schema"]);
    let settings = ["config", "--effective", "--set", "bodyText.fontFamily=Lora", "--locale", "es"];
    let whole = read(&settings);
    assert_eq!(whole["toc"]["list"]["fontFamily"], "Lora");
    assert_eq!(whole["resourceTypes"][0]["name"], "Figura");
    assert_eq!(read(&[&settings[..], &["--section", "bodyText.hyphenation.locale"]].concat()), "es");
    let report = json(run(dir, &[&settings[..], &["--json", "-o", "settings.json"]].concat(), b""), 0);
    assert_eq!((&report["locale"], &report["outputs"][0]["kind"]), (&"es".into(), &"json".into()));
    assert_eq!(serde_json::from_slice::<Value>(&fs::read(dir.join("settings.json")).unwrap()).unwrap(), whole);
    for (args, text) in [
        (&["config"][..], "--json-schema"),
        (&["config", "--effective", "--section", "text"], "is not a section"),
        (&["config", "--effective", "--section", "bodyText.size"], "The settings of bodyText"),
    ] {
        let report = json(run(dir, &[args, &["--json"]].concat(), b""), 2);
        assert!(report["error"].as_str().unwrap().contains(text), "{report}");
    }
}

#[test]
fn a_book_takes_the_design_of_another_and_lists_of_words() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    fs::create_dir(dir.join("one")).unwrap();
    let config = r##"{"version":1,"id":"one","name":"One","configVersion":29,"config":{"locale":"es","bodyText":{"fontFamily":"EB Garamond","fontSize":{"value":13,"unit":"pt"}},"page":{"sizePreset":"a5"}},"markdown":"text.md"}"##;
    fs::write(dir.join("one/preset.json"), config).unwrap();
    fs::write(dir.join("one/text.md"), "# Uno\n\nTexto.\n").unwrap();
    let report = json(run(dir, &["design", "one", "--parts", "text", "-o", "one.design.postext", "--json"], b""), 0);
    assert_eq!(report["design"]["parts"], serde_json::json!(["text"]));
    fs::write(dir.join("two.md"), "# Two\n\nText.\n").unwrap();
    fs::write(dir.join("words.txt"), "post-ext\nna-cho\n123\n").unwrap();
    let section = |args: &[&str], path: &str| -> Value {
        let out = run(dir, &[&["config", "two.md", "--effective", "--section", path], args].concat(), b"");
        assert!(out.status.success(), "{out:?}");
        serde_json::from_slice(&out.stdout).unwrap()
    };
    assert_eq!(section(&["--design", "one.design.postext"], "bodyText.fontSize.value"), 13);
    assert_ne!(section(&["--design", "one.design.postext"], "page.sizePreset"), "a5");
    assert_ne!(section(&["--composition", "es"], "bodyText"), section(&[], "bodyText"));
    let words = ["--hyphenation-exceptions", "es=words.txt"];
    assert_eq!(
        section(&words, "bodyText.hyphenation.exceptionsByLanguage.es"),
        serde_json::json!(["na-cho", "post-ext"])
    );
    let report = json(run(dir, &[&["check", "two.md", "--json"], &words[..]].concat(), b""), 0);
    assert_eq!(report["hyphenationExceptions"], serde_json::json!({"added":2, "replaced":0}));
    assert!(report["warnings"].to_string().contains("123"), "{report}");
    for args in [
        &["--hyphenation-exceptions", "xx=words.txt"][..],
        &["--design-parts", "text"],
        &["--composition", "xx"],
        &["--preset", "novel"],
    ] {
        json(run(dir, &[&["check", "two.md", "--json"], args].concat(), b""), 2);
    }
}
