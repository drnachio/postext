//! Every version of a book in one run, each one in its own files.
use crate::{
    Args, Failure, Report, Result,
    args::TARGETS,
    input,
    terminal::{bold, dim, red, size},
};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

pub fn asked(args: &Args) -> bool {
    args.flag("all-variants") || args.get("variants").is_some()
}

/// The versions to write, in the order of the book or of the option.
pub fn chosen(config: &Value, args: &Args) -> Result<Vec<String>> {
    let listed = args.get("variants");
    let all = args.flag("all-variants");
    if args.get("variant").is_some() || (all && listed.is_some()) {
        return Err(Failure::usage("Say one of --variant, --variants and --all-variants"));
    }
    let known: Vec<&String> =
        config["conditions"]["variants"].as_object().into_iter().flatten().map(|(k, _)| k).collect();
    if known.is_empty() {
        return Err(Failure::usage("The book declares no variants (conditions.variants)"));
    }
    let Some(listed) = listed else { return Ok(known.into_iter().cloned().collect()) };
    let mut out: Vec<String> = Vec::new();
    for name in listed.split(',').map(str::trim).filter(|name| !name.is_empty()) {
        if !known.iter().any(|known| *known == name) {
            let known = known.iter().map(|name| name.as_str()).collect::<Vec<_>>().join(", ");
            return Err(Failure::usage(format!("--variants: the book declares no variant {name:?} (it has {known})")));
        }
        if !out.iter().any(|old| old == name) {
            out.push(name.to_owned());
        }
    }
    if out.is_empty() {
        Err(Failure::usage("--variants takes a comma-separated list of variant names"))
    } else {
        Ok(out)
    }
}

/// `out/book.pdf` for the variant `teacher` is `out/book.teacher.pdf`.
pub fn path(path: &str, variant: &str, pattern: &str) -> Result<String> {
    if path == "-" {
        return Err(Failure::usage("Several variants cannot all go to standard output: give -o a file name"));
    }
    if path.contains("{variant}") {
        return Ok(path.replace("{variant}", variant));
    }
    if !pattern.contains("{variant}") {
        return Err(Failure::usage(format!("--out-pattern needs {{variant}} (got {pattern:?})")));
    }
    let whole = path.trim_end_matches('/');
    let (dir, file) = whole.rfind('/').map_or(("", whole), |at| whole.split_at(at + 1));
    let (name, ext) = file.rfind('.').filter(|at| *at > 0).map_or((file, ""), |at| (&file[..at], &file[at + 1..]));
    let pattern = if ext.is_empty() { pattern.replace(".{ext}", "") } else { pattern.to_owned() };
    let named = pattern.replace("{name}", name).replace("{variant}", variant).replace("{ext}", ext);
    Ok(format!("{dir}{named}"))
}

struct Outcome {
    report: Report,
    error: Option<String>,
    code: u8,
    time: f64,
}

/// Run a command for each version, `--jobs` of them at once.
pub fn run(args: &Args, report: &mut Report, one: fn(&Args, &mut Report) -> Result<()>) -> Result<()> {
    if args.flag("watch") {
        return Err(Failure::usage("--watch rebuilds one version: pick it with --variant"));
    }
    if args.inputs.iter().any(|input| input == "-") {
        return Err(Failure::usage("Several variants read the book from files, not from standard input"));
    }
    let jobs = args.number("jobs", 1usize, 256, 1)?;
    let book = input::open(args)?;
    let doc = crate::design::apply(book.doc.clone(), args)?;
    let variants = chosen(doc.config(), args)?;
    report.data["book"] =
        json!({"name":doc.name(),"id":doc.manifest()["id"],"locale":doc.locale(),"chapters":doc.chapter_count()});
    let pattern = args.get("out-pattern").unwrap_or("{name}.{variant}.{ext}");
    let mut plans = Vec::new();
    let mut owners = BTreeMap::new();
    for variant in &variants {
        let mut own = args.clone();
        for key in ["all-variants", "variants", "out-pattern", "jobs"] {
            own.remove(key);
        }
        own.set("variant", variant);
        let extension = match args.command.as_str() {
            "jats" | "bits" if args.get("package").is_some() => "zip",
            "jats" | "bits" => "xml",
            command => command,
        };
        let default = format!("{}.{extension}", book.base);
        let mut keys: Vec<&str> = if args.command == "build" { TARGETS.to_vec() } else { vec!["out", "crossref"] };
        keys.push("answer-key");
        for key in keys {
            let Some(target) = args.get(key).or_else(|| (key == "out").then_some(default.as_str())) else { continue };
            let target = path(target, variant, pattern)?;
            if let Some(other) = owners.insert(target.clone(), variant) {
                return Err(Failure::usage(format!("The variants {other} and {variant} would both write {target}")));
            }
            own.set(key, &target);
        }
        plans.push(own);
    }
    let next = AtomicUsize::new(0);
    let outcomes: Vec<Mutex<Option<Outcome>>> = plans.iter().map(|_| Mutex::new(None)).collect();
    std::thread::scope(|scope| {
        for _ in 0..jobs.min(plans.len()) {
            scope.spawn(|| {
                while let Some(plan) = plans.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let start = Instant::now();
                    let mut own = Report::new(&plan.command);
                    let result = one(plan, &mut own);
                    let index = plans.iter().position(|other| std::ptr::eq(other, plan)).unwrap_or(0);
                    let (error, code) = result.map_or_else(|f| (Some(f.message), f.code), |()| (None, 0));
                    let time = start.elapsed().as_secs_f64() * 1000.;
                    if let Ok(mut slot) = outcomes[index].lock() {
                        *slot = Some(Outcome { report: own, error, code, time });
                    }
                }
            });
        }
    });
    let mut rows = Vec::new();
    let mut failed = Vec::new();
    for (variant, outcome) in variants.iter().zip(outcomes) {
        let Some(outcome) = outcome.into_inner().ok().flatten() else {
            failed.push(variant.as_str());
            continue;
        };
        let data = &outcome.report.data;
        let list = |key: &str| data[key].as_array().cloned().unwrap_or_default();
        let (outputs, warnings) = (list("outputs"), list("warnings"));
        let errors = warnings.iter().filter(|warning| warning["severity"] == "error").count();
        rows.push(json!({"variant":variant, "ok":outcome.error.is_none(), "pages":data["pages"], "outputs":outputs,
            "warnings":warnings.len(), "errors":errors, "ms":outcome.time.round(), "error":outcome.error}));
        report.data["timings"][format!("variant.{variant}")] = outcome.time.into();
        for mut output in outputs {
            output["bookVariant"] = variant.as_str().into();
            report.output(output);
        }
        for mut warning in warnings {
            warning["message"] = format!("[{variant}] {}", warning["message"].as_str().unwrap_or_default()).into();
            warning["data"]["variant"] = variant.as_str().into();
            report.warn(warning);
        }
        if let Some(error) = &outcome.error {
            report.warn(json!({"kind":"variantFailed","severity":"error","message":format!("[{variant}] {error}"),
                "data":{"variant":variant}}));
        }
        if outcome.code != 0 {
            failed.push(variant);
        }
    }
    for row in rows.iter_mut().filter_map(Value::as_object_mut) {
        row.retain(|_, value| !value.is_null());
    }
    summary(&rows).iter().for_each(|line| report.info(line));
    report.data["variants"] = rows.into();
    if failed.is_empty() {
        return Ok(());
    }
    Err(Failure::new(format!("{} of {} variants failed: {}", failed.len(), variants.len(), failed.join(", "))))
}

/// One row for each variant, for a reader.
fn summary(rows: &[Value]) -> Vec<String> {
    let name = |row: &Value| row["variant"].as_str().unwrap_or_default().to_owned();
    let width = rows.iter().map(|row| name(row).chars().count()).max().unwrap_or(0).max(7);
    let titles = [format!("{:<width$}", "variant"), "pages".into(), "warnings".into(), format!("{:>8}", "time")];
    let titles = titles.iter().map(|title| bold(title)).collect::<Vec<_>>();
    let mut out = vec![format!("{}  {}", titles.join("  "), bold("files"))];
    for row in rows {
        let file = |o: &Value| {
            let path = o["path"].as_str().filter(|path| *path != "-")?;
            let size = o["bytes"].as_u64().map(|n| format!(" {}", dim(&format!("({})", size(n)))));
            Some(format!("{path}{}", size.unwrap_or_default()))
        };
        let files = match row["error"].as_str() {
            Some(error) => red(&format!("failed: {error}")),
            None => row["outputs"].as_array().into_iter().flatten().filter_map(file).collect::<Vec<_>>().join(", "),
        };
        let pages = row["pages"].as_u64().map_or("-".into(), |n| n.to_string());
        let time = format!("{} ms", row["ms"].as_f64().unwrap_or(0.));
        let warnings = row["warnings"].as_u64().unwrap_or(0);
        out.push(format!("{:<width$}  {pages:>5}  {warnings:>8}  {time:>8}  {files}", name(row)));
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn each_variant_has_its_own_path() {
        let path = |path, pattern| super::path(path, "teacher", pattern).map_err(|f| f.message);
        let default = "{name}.{variant}.{ext}";
        assert_eq!(path("out/book.pdf", default), Ok("out/book.teacher.pdf".into()));
        assert_eq!(path("site/", default), Ok("site.teacher".into()));
        assert_eq!(path("{variant}/book.pdf", ""), Ok("teacher/book.pdf".into()));
        assert_eq!(path("book.pdf", "{variant}-{name}.{ext}"), Ok("teacher-book.pdf".into()));
        assert!(path("-", default).is_err() && path("book.pdf", "{name}").is_err());
    }
}
