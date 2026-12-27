//! `postext-native diagram`.
#![cfg(feature = "cli")]
use serde_json::Value;
use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Output, Stdio},
};
use tempfile::{TempDir, tempdir};

const WIDE: &str = "flowchart LR\n  A[Start] --> B{Signed in?}\n  B -- yes --> C[Dashboard]\n  B -- no --> D[Login form] --> E[Check password] --> F[Send code] --> G[Verify code] --> C\n";

fn run(dir: &Path, args: &[&str], input: &[u8]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_postext-native"))
        .current_dir(dir)
        .env_clear()
        .env("SOURCE_DATE_EPOCH", "1700000000")
        .arg("diagram")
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

fn check(dir: &Path, args: &[&str], code: i32) -> Value {
    let args: Vec<_> = args.iter().copied().chain(["--json"]).collect();
    let out = run(dir, &args, b"");
    let report: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("missing report {out:?}"));
    assert_eq!(out.status.code(), Some(code), "{report}");
    report
}

fn project() -> TempDir {
    let tmp = tempdir().unwrap();
    let write = |name: &str, text: &str| fs::write(tmp.path().join(name), text).unwrap();
    write("wide.mmd", WIDE);
    write("graph.gv", "digraph { a -> b; b -> c }\n");
    write("bad.mmd", "not a diagram\n");
    write(
        "ch.md",
        &format!(
            "# Auth\n\n```mermaid {{#fig:login caption=\"Signing in\"}}\n{WIDE}```\n\n```dot\ndigraph {{\n  a -> b [color=red]\n}}\n```\n"
        ),
    );
    tmp
}

#[test]
fn a_file_is_drawn_and_checked() {
    let tmp = project();
    let dir = tmp.path();
    let report = check(dir, &["wide.mmd", "-o", "wide.svg"], 0);
    let entry = &report["diagrams"][0];
    assert_eq!(
        (&entry["id"], &entry["kind"], &entry["output"]),
        (&"wide".into(), &"flowchart".into(), &"wide.svg".into())
    );
    assert!(entry["scale"].as_f64().unwrap() < 1.);
    assert_eq!(entry["nodes"].as_array().unwrap().len(), 7);
    let svg = fs::read_to_string(dir.join("wide.svg")).unwrap();
    assert!(svg.contains("@font-face") && svg.contains("<title>"));
    let bare = run(dir, &["graph.gv", "-o", "-", "--svg-fonts", "none"], b"");
    assert!(bare.stdout.starts_with(b"<svg") && !String::from_utf8(bare.stdout).unwrap().contains("@font-face"));
    let piped = run(dir, &["-", "--lang", "dot", "-o", "-"], b"digraph { x -> y }");
    assert!(piped.stdout.starts_with(b"<svg"));
}

#[test]
fn a_diagram_of_a_book_is_picked() {
    let tmp = project();
    let dir = tmp.path();
    for args in [["ch.md#fig:login", "--check-only"].as_slice(), &["ch.md", "--id", "login", "--check-only"]] {
        let entry = &check(dir, args, 0)["diagrams"][0];
        assert_eq!((&entry["id"], &entry["source"]), (&"fig:login".into(), &"ch.md:4".into()));
    }
    let second = check(dir, &["ch.md", "--index", "2", "--check-only"], 0);
    assert_eq!(second["diagrams"][0]["warnings"][0]["problem"], "styleIgnored");
    assert_eq!(second["diagrams"][0]["warnings"][0]["at"], "ch.md:10");
    let all = check(dir, &["ch.md", "wide.mmd", "--all", "-o", "out", "--pattern", "{n}-{id}.{ext}"], 0);
    assert_eq!(all["diagrams"].as_array().unwrap().len(), 3);
    assert!(dir.join("out/1-wide.svg").is_file() && dir.join("out/2-fig-login.svg").is_file());
    for args in [["ch.md", "--check-only"].as_slice(), &["ch.md", "--id", "nope", "--check-only"], &["ch.md", "--all"]]
    {
        assert_eq!(run(dir, args, b"").status.code(), Some(2));
    }
}

#[test]
fn problems_give_the_exit_code() {
    let tmp = project();
    let dir = tmp.path();
    let bad = check(dir, &["bad.mmd", "-o", "bad.svg"], 3);
    assert_eq!(bad["diagrams"][0]["failed"], true);
    assert_eq!(bad["warnings"][0]["severity"], "error");
    assert!(dir.join("bad.svg").is_file());
    let code = |more: &[&str]| {
        let args: Vec<_> = ["wide.mmd", "--check-only"].iter().chain(more).copied().collect();
        run(dir, &args, b"").status.code().unwrap()
    };
    assert_eq!([code(&[]), code(&["--strict"]), code(&["--fail-on", "staleHint"])], [0, 3, 0]);
    assert_eq!([code(&["--fail-on", "scaled"]), code(&["--fail-on", "nonsense"])], [3, 2]);
    assert_eq!([code(&["--nudge", "B:0,2;Gone:1,1", "--fail-on", "staleHint"]), code(&["--nudge", "B"])], [3, 2]);
    assert_eq!([code(&["--width", "2 miles"]), code(&["--width", "0%"]), code(&["--lang", "klingon"])], [2; 3]);
}

#[test]
fn pages_and_pictures_have_the_size_of_the_drawing() {
    let tmp = project();
    let dir = tmp.path();
    let args = ["graph.gv", "-o", "a.png", "--dpi", "100", "--pad", "2mm"];
    let size = check(dir, &args, 0)["diagrams"][0]["printedMm"]["width"].as_f64().unwrap();
    let png = fs::read(dir.join("a.png")).unwrap();
    let width = u32::from_be_bytes(png[16..20].try_into().unwrap());
    assert!((f64::from(width) - (size + 4.) / 25.4 * 100.).abs() <= 1.);
    for name in ["a.pdf", "b.pdf"] {
        check(dir, &["graph.gv", "-o", name, "--pad", "2mm"], 0);
    }
    let pdf = fs::read(dir.join("a.pdf")).unwrap();
    assert!(pdf.starts_with(b"%PDF") && pdf == fs::read(dir.join("b.pdf")).unwrap());
}
