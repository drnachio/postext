//! Listing callouts retain line numbers and the authored escapes separately
//! from the code that is measured and printed.
use super::{Block, BlockKind, Text, text::Builder};
use crate::Offset;
use serde_json::{Value, json};

fn enabled(v: &str) -> bool {
    !matches!(v.to_ascii_lowercase().trim(), "0" | "off" | "no" | "false")
}

fn integer(s: &str) -> bool {
    (1..=4).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_digit())
}

/// `callouts="3,7,9-11"` marks lines by their number. Anything else says only
/// whether the marks are read.
fn placed(setting: &str) -> Option<Vec<(usize, usize)>> {
    let row = |s: &str| s.bytes().all(|c| c.is_ascii_digit()).then(|| s.parse::<usize>().ok()).flatten();
    let parts = setting.split(|c: char| c == ',' || c.is_whitespace()).filter(|s| !s.is_empty());
    let rows = parts.map(|s| {
        let (a, b) = s.split_once('-').unwrap_or((s, s));
        let (a, b) = (row(a)?, row(b)?);
        Some((a.min(b), a.max(b)))
    });
    rows.collect::<Option<Vec<_>>>().filter(|rows| !rows.is_empty())
}

/// The mark in `<1>`, `<.>` or, for `xml`, in `<!-- 1 -->` that ends `text`,
/// and what stands before it.
fn last(text: &str, xml: bool) -> Option<(&str, &str)> {
    let (rest, mark) = if xml {
        let (rest, mark) = text.strip_suffix("-->")?.rsplit_once("<!--")?;
        (rest, mark.trim())
    } else {
        text.strip_suffix('>')?.rsplit_once('<')?
    };
    (mark == "." || integer(mark)).then_some((rest, mark))
}

/// The row of marks that ends `text`, which follows a space or opens the
/// line, and what stands before it.
fn run(text: &str, xml: bool) -> Option<(&str, Vec<&str>)> {
    let (mut found, mut marks, mut before) = (None, vec![], text.trim_end());
    while let Some((rest, mark)) = last(before, xml) {
        marks.push(mark);
        before = rest.trim_end();
        if rest.is_empty() || rest.len() > before.len() {
            found = Some((rest, marks.len()));
        }
    }
    let (rest, n) = found?;
    marks.truncate(n);
    marks.reverse();
    Some((rest, marks))
}

/// What opens a line comment in `lang`.
fn openers(lang: &str) -> &'static [&'static str] {
    match lang {
        "js" | "javascript" | "jsx" | "ts" | "typescript" | "tsx" | "java" | "c" | "h" | "cpp" | "c++" | "cc"
        | "hpp" | "cs" | "csharp" | "go" | "golang" | "rust" | "rs" | "swift" | "kotlin" | "kt" | "scala" | "dart"
        | "groovy" | "gradle" | "objc" | "objective-c" | "fsharp" | "f#" | "zig" | "v" | "solidity" | "proto"
        | "protobuf" | "jsonc" | "json5" | "scss" | "less" => &["//"],
        "python" | "py" | "sh" | "bash" | "zsh" | "shell" | "console" | "shellsession" | "fish" | "ruby" | "rb"
        | "perl" | "pl" | "r" | "yaml" | "yml" | "toml" | "makefile" | "make" | "dockerfile" | "powershell" | "ps1"
        | "elixir" | "ex" | "exs" | "nim" | "julia" | "jl" | "crystal" | "tcl" | "nginx" | "conf" | "properties"
        | "gdscript" | "coffee" | "graphql" | "gql" => &["#"],
        "sql" | "mysql" | "postgresql" | "psql" | "plsql" | "sqlite" | "lua" | "haskell" | "hs" | "elm" | "ada"
        | "vhdl" | "purescript" => &["--"],
        "lisp" | "clojure" | "clj" | "cljs" | "edn" | "scheme" | "racket" | "elisp" | "emacs-lisp" | "asm" | "nasm"
        | "x86asm" | "wat" => &[";;", ";"],
        "tex" | "latex" | "matlab" | "octave" | "erlang" | "erl" | "prolog" | "postscript" => &["%"],
        "vb" | "vba" | "vbnet" | "vbscript" | "basic" => &["'"],
        "fortran" | "f90" | "f95" | "f03" | "f08" => &["!"],
        "vim" | "vimscript" | "viml" => &["\""],
        "j" => &["NB."],
        "forth" => &["\\"],
        "php" => &["//", "#"],
        "ini" => &[";", "#"],
        _ => &["//", "#", "--", ";;"],
    }
}

/// Whether `text` ends in a line comment, and where that comment starts if
/// there is nothing in it.
fn comment(text: &str, openers: &[&str]) -> Option<Option<usize>> {
    let mut found = None;
    for opener in openers {
        for (at, _) in text.match_indices(opener) {
            if text[..at].chars().next_back().is_none_or(char::is_whitespace) {
                let blank = text[at + opener.len()..].trim().is_empty().then_some(at);
                found = Some(found.flatten().max(blank));
            }
        }
    }
    found
}

/// The characters of `line` that are code, and the marks that end it.
fn markers<'a>(line: &'a str, strip: bool, openers: &[&str]) -> Option<(&'a str, Vec<&'a str>)> {
    let body = line.trim_end();
    if let Some((before, marks)) = body.strip_suffix("*/").and_then(|s| {
        let (rest, marks) = s.rsplit_once("/*")?;
        let (inside, found) = run(marks, false)?;
        let opens = rest.chars().next_back().is_none_or(char::is_whitespace);
        (opens && inside.trim().is_empty()).then_some((rest, found))
    }) {
        return Some((if strip { before.trim_end() } else { body }, marks));
    }
    if let Some((before, marks)) = run(body, true) {
        return Some((before.trim_end(), marks));
    }
    if let Some((before, marks)) = run(body, false) {
        let empty = comment(before, openers).flatten().filter(|_| strip);
        return Some((before[..empty.unwrap_or(before.len())].trim_end(), marks));
    }
    // `(1)` or `(1)!` closes a line comment.
    let (before, n) = body.strip_suffix('!').unwrap_or(body).strip_suffix(')')?.rsplit_once('(')?;
    let empty = comment(before, openers).filter(|_| integer(n))?;
    let empty = empty.filter(|_| strip || body.ends_with('!'));
    Some((before[..empty.unwrap_or(before.len())].trim_end(), vec![n]))
}

/// Whether the numbered marks of a listing are read.
pub(crate) fn reads(block: &Block, cfg: &Value) -> bool {
    matches!(block.kind, BlockKind::Code(_))
        && block.attrs.get("callouts").map_or_else(|| cfg["enabled"] == true, |s| enabled(s))
}

pub(super) fn read(block: &mut Block, cfg: &Value) {
    if !reads(block, cfg) {
        return;
    }
    let BlockKind::Code(lang) = &block.kind else { return };
    let setting = block.attrs.get("callouts");
    let mut result = vec![];
    let mut problems = vec![];
    if let Some(ranges) = setting.and_then(|s| placed(s)) {
        let rows = block.text.value.split('\n').count();
        for (i, (from, to)) in ranges.into_iter().enumerate() {
            if from > 0 && to <= rows {
                result.push(json!({"line":from-1,"lastLine":to-1,"numbers":[i+1]}));
            } else {
                problems.push(json!({"problem":"lineOutOfRange","value":if to > rows { to } else { from }}));
            }
        }
    } else {
        let strip = block.attrs.get("stripComment").map_or_else(|| cfg["stripComment"] != false, |s| enabled(s));
        let own = block.attrs.get("calloutComment").map(|s| s.trim()).filter(|s| !s.is_empty());
        let own = own.map(|s| [s]);
        let openers = own.as_ref().map_or_else(|| openers(lang), |s| s.as_slice());
        let mut out = Builder::default();
        let mut start = 0;
        let mut auto = 0u32;
        let mut last_number = 0;
        let mut forms = [false; 2];
        for (index, line) in block.text.value.split('\n').enumerate() {
            if index > 0 {
                out.plain("\n", block.text.original(start - 1).unwrap());
            }
            let at = block.text.original(start).unwrap();
            // An escaped mark is code, without its backslash.
            if let Some((prefix, _)) = last(line.trim_end(), false)
                && let Some(s) = prefix.strip_suffix('\\')
            {
                out.plain(s, at);
                out.plain(&line[prefix.len()..], at + Offset::len_of(prefix).utf16);
                start += Offset::len_of(line).utf16 + 1;
                continue;
            }
            let (kept, marks) = markers(line, strip, openers).unwrap_or((line, vec![]));
            out.plain(kept, at);
            if !marks.is_empty() {
                let mut numbers = vec![];
                for n in marks {
                    forms[usize::from(n == ".")] = true;
                    let n = n.parse::<u32>().unwrap_or(auto + 1);
                    if n < last_number {
                        problems.push(json!({"problem":"outOfOrder","value":n}));
                    }
                    last_number = last_number.max(n);
                    auto = auto.max(n);
                    if !numbers.contains(&n) {
                        numbers.push(n);
                    }
                }
                result.push(json!({"line":index,"numbers":numbers}));
            }
            start += Offset::len_of(line).utf16 + 1;
        }
        let place = block.text.original(0).unwrap();
        // A line that held nothing but its mark keeps its place.
        block.text = if out.is_empty() { Text::plain("", place) } else { out.finish() };
        if forms == [true; 2] {
            problems.push(json!({"problem":"mixedNumbering"}));
        }
    }
    if !result.is_empty() || !problems.is_empty() {
        let mut model = json!({"callouts":result});
        if !problems.is_empty() {
            model["calloutProblems"] = problems.into();
        }
        block.model = Some(model.into());
    }
}
