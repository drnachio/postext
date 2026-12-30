//! Optional verification of a finished PDF. Only an explicit command-line
//! flag can run the local validator. It never participates in layout or export.
use super::{Report, Result};
use serde_json::json;
use std::process::Command;

fn verdict(xml: &str) -> Option<Vec<String>> {
    let doc = roxmltree::Document::parse(xml).ok()?;
    let result = doc.descendants().find(|e| e.has_tag_name("validationReport"))?;
    let mut failures = Vec::new();
    for rule in result.descendants().filter(|e| e.has_tag_name("rule") && e.attribute("status") == Some("failed")) {
        let attr = |name| rule.attribute(name).unwrap_or_default();
        let clause = format!("{} {}", attr("specification"), attr("clause"));
        let checks = attr("failedChecks").parse().unwrap_or(1_u64);
        let description = rule.children().find(|e| e.has_tag_name("description")).and_then(|e| e.text())?;
        let plural = if checks == 1 { "" } else { "s" };
        failures.push(format!("{}: {description} ({checks} check{plural})", clause.trim()));
    }
    (result.attribute("isCompliant") == Some("true") || !failures.is_empty()).then_some(failures)
}

pub(super) fn pdf(bytes: &[u8], targets: &[String], report: &mut Report) -> Result<()> {
    if targets.is_empty() {
        report.warn(json!({"kind":"verapdf.noTarget","severity":"info",
            "message":"--validate: the PDF declares no PDF/A or PDF/UA target (pdfGeneration.conformance, --pdfa, --pdfua)"}));
        return Ok(());
    }
    if !Command::new("verapdf").arg("--version").output().is_ok_and(|run| run.status.success()) {
        report.warn(json!({"kind":"verapdf.unavailable","severity":"info",
            "message":"--validate: veraPDF is not installed (https://verapdf.org), so the PDF was not validated"}));
        return Ok(());
    }
    // Validate the bytes we wrote, including stdout and concurrent variants.
    let folder = tempfile::tempdir()?;
    let file = folder.path().join("book.pdf");
    std::fs::write(&file, bytes)?;
    for target in targets {
        let flavour = match target.strip_prefix("pdfa-") {
            Some(level) => level.to_owned(),
            None => format!("ua{}", target.trim_start_matches("pdfua-")),
        };
        let run = Command::new("verapdf").args(["--flavour", &flavour, "--format", "xml"]).arg(&file).output()?;
        let Some(failures) = verdict(&String::from_utf8_lossy(&run.stdout)) else {
            let stderr = String::from_utf8_lossy(&run.stderr);
            let detail = stderr.trim().lines().last().unwrap_or("no output");
            report.warn(json!({"kind":format!("verapdf.{flavour}"),"severity":"error",
                "message":format!("veraPDF {flavour}: no verdict ({detail})")}));
            continue;
        };
        if failures.is_empty() {
            report.detail(&format!("  veraPDF {flavour}: passed"));
        }
        for message in failures {
            report.warn(json!({"kind":format!("verapdf.{flavour}"),"severity":"error",
                "message":format!("veraPDF {flavour}: {message}")}));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accept_only_a_real_verdict_and_decode_failed_clauses() {
        assert_eq!(verdict("<validationReport isCompliant=\"true\"/>"), Some(vec![]));
        assert_eq!(verdict("<validationReport isCompliant=\"false\"/>"), None);
        assert_eq!(verdict("<error isCompliant=\"true\"/>"), None);
        assert_eq!(verdict("not xml"), None);
        let xml = r#"<report><validationReport isCompliant="false"><details>
            <rule status="passed"><description>OK</description></rule>
            <rule specification="ISO 14289-1" status="failed" clause="7.1" failedChecks="2">
              <description>Tags &amp; text</description>
            </rule></details></validationReport></report>"#;
        assert_eq!(verdict(xml).unwrap(), ["ISO 14289-1 7.1: Tags & text (2 checks)"]);
    }
}
