//! I/O and argument handling for the native scholarly writers.
use super::{Args, Book, Failure, Report, Result, child, file, parent, settings};
use postext::engine::{
    CancellationToken, Document, Error, Format,
    publication::scholarly::{self, Deposit, FigureFormat, Package, Profile, Record},
};
use serde_json::json;
use std::{
    path::{Path, PathBuf},
    str::FromStr,
    time::{SystemTime, UNIX_EPOCH},
};

fn choice<T: FromStr<Err = Error>>(args: &Args, name: &str) -> Result<Option<T>> {
    args.get(name).map(|s| s.parse().map_err(|e| Failure::usage(format!("--{name} {e}")))).transpose()
}
pub(super) fn utc(seconds: u64) -> Result<String> {
    if seconds > 253_402_300_799 {
        return Err(Failure::usage("UTC time outside 1970 to 9999"));
    }
    let mut days = seconds / 86400;
    let leap = |y: u64| y.is_multiple_of(4) && (!y.is_multiple_of(100) || y.is_multiple_of(400));
    let mut year = 1970u64;
    loop {
        let n = 365 + u64::from(leap(year));
        if days < n {
            break;
        }
        year += 1;
        days -= n;
    }
    let mut month = 1;
    for n in [31, 28 + u64::from(leap(year)), 31, 30, 31, 30, 31, 31, 30, 31, 30, 31] {
        if days < n {
            break;
        }
        days -= n;
        month += 1;
    }
    Ok(format!(
        "{year:04}{month:02}{:02}{:02}{:02}{:02}",
        days + 1,
        seconds / 3600 % 24,
        seconds / 60 % 60,
        seconds % 60
    ))
}
fn timestamp(args: &Args) -> Result<String> {
    if let Some(stamp) = args.get("timestamp") {
        if stamp.len() != 14 || !stamp.bytes().all(|b| b.is_ascii_digit()) {
            return Err(Failure::usage("--timestamp takes 14 UTC digits"));
        }
        return Ok(stamp.to_owned());
    }
    let seconds = if let Ok(raw) = std::env::var("SOURCE_DATE_EPOCH") {
        raw.parse().map_err(|_| Failure::usage("Invalid SOURCE_DATE_EPOCH"))?
    } else {
        SystemTime::now().duration_since(UNIX_EPOCH).map_err(|_| Failure::new("Clock predates 1970"))?.as_secs()
    };
    utc(seconds)
}
fn deposit(args: &Args, record: &Record, limit: usize, token: &CancellationToken) -> Result<Option<(PathBuf, String)>> {
    let Some(path) = args.get("crossref") else {
        if ["depositor-name", "depositor-email", "registrant", "resource-url", "timestamp"]
            .iter()
            .any(|key| args.get(key).is_some())
        {
            return Err(Failure::usage("Deposit options require --crossref"));
        }
        return Ok(None);
    };
    let required = |name| {
        args.get(name)
            .filter(|v| !v.trim().is_empty())
            .ok_or_else(|| Failure::usage(format!("--crossref needs --{name}")))
    };
    let doi = record.metadata["doi"]
        .as_str()
        .filter(|v| !v.is_empty())
        .ok_or_else(|| Failure::usage("--crossref needs article.doi"))?;
    let batch = Deposit {
        name: required("depositor-name")?,
        email: required("depositor-email")?,
        registrant: required("registrant")?,
        timestamp: &timestamp(args)?,
        batch_id: None,
    };
    let address = format!("https://doi.org/{doi}");
    let url = args.get("resource-url").unwrap_or(&address);
    let xml = scholarly::crossref_deposit(&[(record, url)], &batch, limit, token)?;
    Ok(Some((path.into(), xml)))
}
fn targets<'a>(args: &Args, paths: impl Iterator<Item = &'a Path>) -> Result<()> {
    let mut seen = std::collections::BTreeSet::new();
    let roots = ["resources", "fonts", "font-dir"]
        .into_iter()
        .filter_map(|k| args.get(k))
        .chain(args.inputs.iter().map(String::as_str))
        .filter(|&s| s != "-")
        .filter_map(|s| Path::new(s).canonicalize().ok())
        .collect::<Vec<_>>();
    for p in paths {
        if p == Path::new("-") {
            if !seen.insert(PathBuf::from("-")) {
                return Err(Failure::usage("Only one output can use stdout"));
            }
            continue;
        }
        if std::fs::symlink_metadata(p).is_ok_and(|m| !m.is_file()) {
            return Err(Failure::new(format!("Refusing linked or non-file output {}", p.display())));
        }
        let name = p.file_name().ok_or_else(|| Failure::usage("Expected a file name"))?;
        let dir = parent(p);
        let full = dir.canonicalize().or_else(|_| std::path::absolute(dir))?.join(name);
        if roots.iter().any(|r| full.starts_with(r)) || !seen.insert(full) {
            return Err(Failure::new(format!("Output conflicts with another file or project at {}", p.display())));
        }
    }
    Ok(())
}
pub fn publish(
    book: &Book,
    doc: &Document,
    view: Option<&postext::engine::Snapshot>,
    args: &Args,
    report: &mut Report,
) -> Result<()> {
    let jats = args.command == "jats";
    let format = if jats { Format::Jats } else { Format::Bits };
    let pkg = choice::<Package>(args, "package")?;
    if !jats && pkg.is_some_and(|p| p != Package::Zip) {
        return Err(Failure::usage("BITS accepts --package zip"));
    }
    let mut options = settings(args)?;
    let v = &mut options.scholarly;
    v.tag_set = choice(args, "tag-set")?.unwrap_or_default();
    v.jats_version = choice(args, "jats-version")?.unwrap_or_default();
    v.bits_version = choice(args, "bits-version")?.unwrap_or_default();
    v.profile = choice(args, "profile")?.unwrap_or_default();
    v.references = choice(args, "references")?.unwrap_or_default();
    v.reference_style = choice(args, "citation-style")?.unwrap_or(scholarly::ReferenceStyle::Configured);
    v.math = choice(args, "math")?.unwrap_or_default();
    v.figure_format = choice(args, "figures")?.unwrap_or(if v.profile == Profile::Pmc {
        FigureFormat::Png
    } else {
        FigureFormat::Original
    });
    v.asset_dir = args.get("asset-dir").unwrap_or("").into();
    let name = format!("{}.{}", book.base, if pkg.is_some() { "zip" } else { "xml" });
    let out = Path::new(args.get("out").unwrap_or(&name));
    let base = out.file_stem().and_then(|s| s.to_str()).filter(|v| !v.is_empty() && *v != "-").unwrap_or(if jats {
        "article"
    } else {
        "book"
    });
    let token = CancellationToken::new();
    let record = doc.manuscript()?.scholarly(format, &options)?;
    let crossref = deposit(args, &record, options.max_bytes, &token)?;
    report.diagnostics(doc.diagnostics());
    report.data["book"] = json!({"name":doc.name(),"locale":doc.locale(),"chapters":doc.chapter_count()});
    for w in &record.findings {
        let mut d = json!({"kind":format!("{}.{}",args.command,w.code),"severity":if w.code=="xmlInvalid"{"error"}else{"warning"},"message":w.message});
        if let Some(path) = &w.path {
            d["at"] = json!(path);
        }
        report.warn(d);
    }
    let pdf = if let Some(view) = view {
        super::pdf::configure(&mut options, args, doc.config())?;
        let start = std::time::Instant::now();
        let published = view.export_with(Format::Pdf, &options, &token, |_| {})?;
        report.time("pdf", start);
        report.diagnostics(&published.diagnostics);
        Some(published.bytes)
    } else {
        None
    };
    let sidecar = if pkg.is_none() && out != Path::new("-") {
        pdf.as_ref().map(|bytes| (parent(out).join(format!("{base}.pdf")), bytes))
    } else {
        None
    };
    let mut assets = Vec::new();
    let (kind, bytes) = if let Some(mode) = pkg {
        (
            format!("{}-{}", args.command, mode.key()),
            record.package(mode, base, pdf.as_deref(), options.max_bytes, &token)?,
        )
    } else {
        for f in &record.assets {
            assets.push((child(parent(out), &f.name)?, &f.bytes));
        }
        (args.command.clone(), record.xml.into_bytes())
    };
    targets(
        args,
        std::iter::once(out)
            .chain(sidecar.iter().map(|(p, _)| p.as_path()))
            .chain(assets.iter().map(|(p, _)| p.as_path()))
            .chain(crossref.iter().map(|(p, _)| p.as_path())),
    )?;
    for (p, data) in assets {
        super::write(&p, data)?;
    }
    if let Some((path, data)) = sidecar {
        file(args, report, &path, "pdf", data, None)?;
    }
    file(args, report, out, &kind, &bytes, None)?;
    if let Some((path, xml)) = crossref {
        file(args, report, &path, "crossref", xml.as_bytes(), None)?;
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    #[test]
    fn registry_clock_handles_leap_years() {
        assert_eq!(super::utc(0).ok().as_deref(), Some("19700101000000"));
        assert_eq!(super::utc(951782400).ok().as_deref(), Some("20000229000000"));
        assert_eq!(super::utc(253402300799).ok().as_deref(), Some("99991231235959"));
        assert!(super::utc(u64::MAX).is_err());
    }
}
