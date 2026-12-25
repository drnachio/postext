//! `--report-format`: the findings of a run in the forms that CI systems
//! read, so that each one shows on the line of Markdown that causes it.
use crate::{Args, Failure, Result};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::io::{self, Write};

const FORMATS: [&str; 5] = ["json", "github", "sarif", "gitlab", "junit"];

/// Each format and the file it goes to, or standard output.
pub fn targets(args: &Args) -> Result<Vec<(&str, Option<&str>)>> {
    let Some(formats) = args.get("report-format") else { return Ok(Vec::new()) };
    let formats: Vec<&str> = formats.split(',').map(str::trim).collect();
    if let Some(bad) = formats.iter().find(|name| !FORMATS.contains(name)) {
        return Err(Failure::usage(format!(
            "--report-format must be {}, or several comma separated (got {bad:?})",
            FORMATS.join(", ")
        )));
    }
    if formats.iter().collect::<BTreeSet<_>>().len() != formats.len() {
        return Err(Failure::usage("--report-format names a format twice"));
    }
    let files: Vec<&str> =
        args.get("report-file").into_iter().flat_map(|list| list.split(',').map(str::trim)).collect();
    if formats.len() > 1 && files.len() != formats.len() {
        return Err(Failure::usage(format!(
            "--report-format names {} formats: give --report-file as many files, comma separated",
            formats.len()
        )));
    }
    let file = |i: usize| files.get(i).copied().filter(|name| !name.is_empty());
    Ok(formats.into_iter().enumerate().map(|(i, format)| (format, file(i))).collect())
}

/// Write the reports of a finished run.
pub fn write(targets: &[(&str, Option<&str>)], prefix: Option<&str>, report: &Value) -> io::Result<()> {
    for &(format, file) in targets {
        let text = match format {
            // On standard output it is the report of `--json`.
            "json" if file.is_none() => continue,
            "json" => {
                let mut report = report.clone();
                report.as_object_mut().unwrap().shift_remove("timings");
                format!("{report:#}\n")
            }
            _ => text(format, prefix.unwrap_or_default(), report),
        };
        match file {
            Some(file) => std::fs::write(file, text)?,
            None => io::stdout().lock().write_all(text.as_bytes())?,
        }
    }
    Ok(())
}

struct Finding<'a> {
    kind: &'a str,
    severity: &'a str,
    /// With the page it was found on.
    text: String,
    file: Option<String>,
    line: Option<u64>,
    /// The same in every run: its kind, place and message.
    id: String,
}
impl<'a> Finding<'a> {
    fn new(warning: &'a Value, prefix: &str) -> Self {
        let field = |name: &str| warning[name].as_str().unwrap_or_default();
        let (kind, message, at) = (field("kind"), field("message"), field("at"));
        let page = match &warning["page"] {
            Value::String(label) => label.clone(),
            Value::Number(number) => number.to_string(),
            _ => String::new(),
        };
        let text = if page.is_empty() || message.contains(&format!("page {page}")) {
            message.to_owned()
        } else {
            format!("{message} (page {page})")
        };
        let numbered = at.rsplit_once(':').and_then(|(file, line)| {
            let digits = !line.is_empty() && line.bytes().all(|b| b.is_ascii_digit());
            Some((file, digits.then(|| line.parse().ok())??))
        });
        let (file, line) = numbered.map_or((at, None), |(file, line)| (file, Some(line)));
        let file = (!file.is_empty()).then(|| {
            if prefix.is_empty() {
                return file.to_owned();
            }
            let inner = file.strip_prefix("./").unwrap_or(file).trim_start_matches('/');
            format!("{}/{inner}", prefix.trim_end_matches('/'))
        });
        let digest = Sha256::digest(format!("{kind}\n{at}\n{message}"));
        let id = digest[..16].iter().map(|byte| format!("{byte:02x}")).collect();
        Self { kind, severity: field("severity"), text, file, line, id }
    }

    /// The word of a format for an error, a warning and the rest.
    fn level(&self, error: &'static str, warning: &'static str, other: &'static str) -> &'static str {
        match self.severity {
            "error" => error,
            "warning" => warning,
            _ => other,
        }
    }
}

fn text(format: &str, prefix: &str, report: &Value) -> String {
    let warnings = report["warnings"].as_array().map_or(&[][..], Vec::as_slice);
    let findings: Vec<Finding> = warnings.iter().map(|warning| Finding::new(warning, prefix)).collect();
    match format {
        "github" => github(&findings),
        "sarif" => format!("{:#}\n", sarif(&findings, &report["version"])),
        "gitlab" => format!("{:#}\n", gitlab(&findings)),
        _ => junit(&findings, report["command"].as_str().unwrap_or_default()),
    }
}

/// Workflow commands of GitHub Actions.
fn github(findings: &[Finding]) -> String {
    let data = |s: &str| s.replace('%', "%25").replace('\r', "%0D").replace('\n', "%0A");
    let value = |s: &str| data(s).replace(':', "%3A").replace(',', "%2C");
    let mut out = String::new();
    for finding in findings {
        let level = finding.level("error", "warning", "notice");
        let file = finding.file.as_ref().map_or(String::new(), |file| format!("file={},", value(file)));
        let line = finding.line.map_or(String::new(), |line| format!("line={line},"));
        let title = value(&format!("postext {}", finding.kind));
        out += &format!("::{level} {file}{line}title={title}::{}\n", data(&finding.text));
    }
    out
}

/// SARIF 2.1.0, for code scanning.
fn sarif(findings: &[Finding], version: &Value) -> Value {
    let kinds: Vec<&str> = findings.iter().map(|f| f.kind).collect::<BTreeSet<_>>().into_iter().collect();
    let rules =
        kinds.iter().map(|id| json!({"id": id, "name": id, "shortDescription": {"text": format!("postext {id}")}}));
    let results = findings.iter().map(|finding| {
        let mut out = json!({"ruleId": finding.kind, "ruleIndex": kinds.binary_search(&finding.kind).unwrap_or(0),
            "level": finding.level("error", "warning", "note"), "message": {"text": finding.text}});
        if let Some(file) = &finding.file {
            let mut place = json!({"artifactLocation": {"uri": file}});
            if let Some(line) = finding.line {
                place["region"] = json!({"startLine": line});
            }
            out["locations"] = json!([{"physicalLocation": place}]);
        }
        out["partialFingerprints"] = json!({"postextFinding": finding.id});
        out
    });
    json!({"$schema": "https://json.schemastore.org/sarif-2.1.0.json", "version": "2.1.0", "runs": [{
        "tool": {"driver": {"name": "postext", "version": version,
            "informationUri": "https://postext.dev/en/docs/command-line", "rules": rules.collect::<Vec<_>>()}},
        "results": results.collect::<Vec<_>>()}]})
}

/// The Code Quality report of GitLab.
fn gitlab(findings: &[Finding]) -> Value {
    let list = findings.iter().map(|finding| {
        json!({"description": finding.text, "check_name": finding.kind, "fingerprint": finding.id,
            "severity": finding.level("major", "minor", "info"),
            "location": {"path": finding.file.as_deref().unwrap_or("postext"),
                "lines": {"begin": finding.line.unwrap_or(1)}}})
    });
    list.collect()
}

/// `JUnit` XML with a test case for each finding.
fn junit(findings: &[Finding], command: &str) -> String {
    let xml = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
    let failures = findings.iter().filter(|finding| finding.severity != "info").count();
    let mut cases = String::new();
    for finding in findings {
        let (kind, text) = (xml(finding.kind), xml(&finding.text));
        let line = finding.line.map_or(String::new(), |line| format!(":{line}"));
        let place = finding.file.as_ref().map_or(String::new(), |file| format!(" {}{line}", xml(file)));
        let file = finding.file.as_ref().map_or(String::new(), |file| format!(" file=\"{}\"", xml(file)));
        let body = if finding.severity == "info" {
            format!("<system-out>{text}</system-out>")
        } else {
            format!("<failure type=\"{kind}\" message=\"{text}\">{}: {text}</failure>", finding.severity)
        };
        cases +=
            &format!("    <testcase classname=\"postext.{kind}\" name=\"{kind}{place}\"{file}>{body}</testcase>\n");
    }
    let command = xml(command);
    if findings.is_empty() {
        // A clean run still has a case that passes.
        cases = format!("    <testcase classname=\"postext\" name=\"{command}\"/>\n");
    }
    let count = findings.len().max(1);
    let head = format!("name=\"postext {command}\" tests=\"{count}\" failures=\"{failures}\"");
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<testsuites {head}>\n  <testsuite {head}>\n{cases}  </testsuite>\n</testsuites>\n"
    )
}
