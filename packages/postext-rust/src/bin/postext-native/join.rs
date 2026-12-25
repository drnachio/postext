//! Join chapters of other books and loose chapters to a book.
use crate::{
    Args, Failure, Report, Result,
    input::{self, Files},
    output,
    terminal::{bold, count, dim, yellow},
};
use postext::Document;
use postext::engine::join::{Action, Choice, Join, Part, Problem, Review, Target};
use postext::engine::{Limits, OpenOptions};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

const CHOICES: &str = "add, add:N, replace, replace:N, add@K, replace@K or skip";

/// A folder or an archive with every file in memory.
fn book(path: &Path, locale: Option<&str>) -> Result<Document> {
    let options = OpenOptions { locale: locale.map(Into::into), ..OpenOptions::default() };
    let fail = |e: String| Failure::new(format!("{}: {e}", path.display()));
    if !path.is_dir() {
        let data = input::bytes(path, Limits::default().archive_bytes)?;
        return options.open(data).map_err(|e| fail(e.to_string()));
    }
    if !path.join("preset.json").is_file() {
        return Err(fail("no preset.json: give a book folder or a .postext".into()));
    }
    let (mut files, mut budget) = (Files::new(), options.limits.total_bytes);
    for (name, path) in input::tree(path, true)? {
        input::insert(&mut files, name, input::bytes(&path, budget.min(options.limits.file_bytes))?, &mut budget)?;
    }
    options.from_provider(Arc::new(files)).map_err(|e| fail(e.to_string()))
}

fn part(path: &Path, locale: &str) -> Result<Part> {
    let name = path.file_name().and_then(|name| name.to_str()).unwrap_or_default().to_owned();
    if !path.is_dir() && matches!(input::ext(path).as_str(), "md" | "markdown") {
        let data = input::bytes(path, Limits::default().file_bytes)?;
        let markdown = String::from_utf8_lossy(&data).into_owned();
        return Ok(Part::Markdown { name, markdown });
    }
    Ok(Part::Book { name, book: book(path, Some(locale))? })
}

/// `replace,add:5,add@0,skip`: one entry for each chapter of the parts.
fn choices(spec: &str, own: &[Option<u32>], proposed: &[Choice]) -> Result<Vec<Choice>> {
    let entries: Vec<&str> = spec.split(',').map(str::trim).collect();
    if entries.len() != own.len() {
        return Err(Failure::usage(format!(
            "--chapters needs one entry per chapter of the part (it has {}): {CHOICES}",
            own.len()
        )));
    }
    let read = |(index, entry): (usize, &&str)| {
        let bad = || Failure::usage(format!("--chapters: {entry:?} is not {CHOICES}"));
        let end = entry.find([':', '@']).unwrap_or(entry.len());
        let (name, rest) = entry.split_at(end);
        let action = match name {
            "add" => Action::Add,
            "replace" => Action::Replace,
            "skip" => Action::Skip,
            _ => return Err(bad()),
        };
        let digits = rest.get(1..).filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()));
        let number = digits.map(|s| s.parse::<u32>().map_err(|_| bad())).transpose()?;
        let target = match (rest.chars().next(), number) {
            (Some(':'), Some(number)) => Target::Number(number),
            (Some('@'), Some(_)) if own[index].is_some() => {
                return Err(Failure::usage(format!(
                    "--chapters: {entry:?}: chapter {} of the part has a number; place it with {name}:N",
                    index + 1
                )));
            }
            (Some('@'), Some(place)) => Target::Chapter((place as usize).checked_sub(1)),
            (None, _) => own[index].map_or(proposed[index].target, Target::Number),
            _ => return Err(bad()),
        };
        Ok(Choice { action, target })
    };
    entries.iter().enumerate().map(read).collect()
}

fn renames(args: &Args) -> Result<BTreeMap<String, String>> {
    let pair = |item: &str| {
        let (old, new) = item.split_once('=').map(|(a, b)| (a.trim(), b.trim())).unwrap_or_default();
        if old.is_empty() || new.is_empty() {
            return Err(Failure::usage(format!("--rename: {item:?} is not OLD=NEW")));
        }
        Ok((old.to_owned(), new.to_owned()))
    };
    args.list("rename").map(pair).collect()
}

fn code(problem: Problem) -> (&'static str, &'static str) {
    match problem {
        Problem::NoSuchChapter => ("noSuchChapter", "the book has no such chapter to replace or to go after"),
        Problem::SameNumber => ("sameNumber", "the number is taken: replace that chapter, or choose another number"),
        Problem::BadNumber => ("badNumber", "the number must be 1 or more"),
        Problem::Unnumbered => (
            "unnumbered",
            "it has no numbered heading, so the chapters after the one it replaces would lose a number: add it instead",
        ),
        Problem::SamePlace => ("samePlace", "another chapter of the part takes the place of that chapter"),
        _ => ("numbered", "it has a number: place it by that"),
    }
}

/// The plan in the shape that the report of the other command has.
fn describe(join: &Join, locale: &str, choices: &[Choice], review: &Review) -> Value {
    let name = |action| match action {
        Action::Add => "add",
        Action::Replace => "replace",
        Action::Skip => "skip",
    };
    let choice = |choice: &Choice| match choice.target {
        Target::Number(number) => json!({"action": name(choice.action), "number": number}),
        Target::Chapter(at) => json!({"action": name(choice.action), "number": 1, "at": at.map_or(-1, |at| at as i64)}),
    };
    let chapters = join.chapters();
    json!({
        "locale": locale,
        "part": chapters.iter().enumerate().map(|(index, c)| {
            json!({"index": index, "title": c.title, "number": c.number, "resources": c.resources})
        }).collect::<Vec<_>>(),
        "sources": chapters.iter().map(|c| &c.file).collect::<Vec<_>>(),
        "book": join.book().iter().map(|c| json!({"title": c.title, "file": c.file, "number": c.number})).collect::<Vec<_>>(),
        "choices": choices.iter().map(choice).collect::<Vec<_>>(),
        "replaces": review.replaces.iter().map(|at| at.map_or(-1, |at| at as i64)).collect::<Vec<_>>(),
        "clashes": review.clashes.iter().map(|c| json!({"id": c.id, "rename": c.rename})).collect::<Vec<_>>(),
        "problems": review.problems.iter().map(|issue| {
            json!({"chapter": issue.chapter, "problem": code(issue.problem).0})
        }).collect::<Vec<_>>(),
        "badNames": review.bad_names,
    })
}

fn print(join: &Join, locale: &str, choices: &[Choice], review: &Review, report: &Report) {
    let number = |number: Option<u32>| number.map_or("–".into(), |number| number.to_string());
    let book = join.book();
    let several = join.chapters().windows(2).any(|pair| pair[0].file != pair[1].file);
    report.info(&format!("{}{}", bold("Book"), dim(&format!(" ({locale})"))));
    for chapter in &book {
        report.info(&format!("  {:>2}  {}  {}", number(chapter.number), chapter.title, dim(&chapter.file)));
    }
    report.info(&bold("Part"));
    for (index, chapter) in join.chapters().iter().enumerate() {
        let what = match (choices[index].action, choices[index].target, review.replaces[index]) {
            (Action::Skip, ..) => dim("left out"),
            (_, _, Some(at)) => format!("replaces {:?}", book[at].title),
            (_, Target::Number(number), _) => format!("added as chapter {number}"),
            (_, Target::Chapter(Some(at)), _) => {
                format!("added after {:?}", book.get(at).map_or("?", |chapter| &chapter.title))
            }
            _ => "added first".into(),
        };
        let file = if several { dim(&format!("  {}", chapter.file)) } else { String::new() };
        report.info(&format!("  {:>2}  {}: {what}{file}", number(chapter.number), chapter.title));
    }
    for clash in &review.clashes {
        let note = dim("(the book keeps using its own)");
        report.info(&format!("  {} {} → {} {note}", yellow("rename"), clash.id, clash.rename));
    }
}

pub fn run(args: &Args, report: &mut Report) -> Result<()> {
    let target = Path::new(&args.inputs[0]);
    let own = book(target, args.get("locale"))?;
    let locale = own.locale().to_owned();
    let parts = args.inputs[1..].iter().map(|path| part(Path::new(path), &locale)).collect::<Result<_>>()?;
    let join = Join::new(&own, parts)?;
    let names = renames(args)?;
    let proposed = join.propose();
    let numbers: Vec<_> = join.chapters().iter().map(|chapter| chapter.number).collect();
    let chosen = args.get("chapters").map(|spec| choices(spec, &numbers, &proposed)).transpose()?.unwrap_or(proposed);
    let mut review = join.review(&chosen, &names)?;
    for clash in &mut review.clashes {
        if let Some(name) = names.get(&clash.id) {
            clash.rename.clone_from(name);
        }
    }
    report.data["join"] = describe(&join, &locale, &chosen, &review);
    print(&join, &locale, &chosen, &review, report);
    if !review.problems.is_empty() {
        let chapters = join.chapters();
        let lines = review.problems.iter().map(|issue| {
            let title = &chapters[issue.chapter].title;
            format!("  chapter {} of the part ({title:?}): {}", issue.chapter + 1, code(issue.problem).1)
        });
        let lines = lines.collect::<Vec<_>>().join("\n");
        return Err(Failure::new(format!(
            "The choices do not fit the book:\n{lines}\nChoose with --chapters, e.g. --chapters \"{}\"",
            vec!["add"; chapters.len()].join(",")
        )));
    }
    if !review.bad_names.is_empty() {
        return Err(Failure::new(format!(
            "These resources cannot take the names given (an id of letters, digits, _ . : -, free in the book and the part): {}",
            review.bad_names.join(", ")
        )));
    }
    if chosen.iter().all(|choice| choice.action == Action::Skip) {
        return Err(Failure::new("No chapter of the part is chosen to join the book"));
    }
    if args.flag("dry-run") {
        report.info("dry run: nothing was written");
        return Ok(());
    }
    let joined = join.apply(&chosen, &names)?;
    let placed = |list: &[postext::engine::join::Placed]| -> Value {
        list.iter().map(|c| json!({"title": c.title, "file": c.file, "number": c.number})).collect()
    };
    report.data["added"] = placed(&joined.added);
    report.data["replaced"] = placed(&joined.replaced);
    report.data["resources"] = json!(joined.resources);
    report.data["renamed"] = joined.renamed.iter().map(|c| json!({"from": c.id, "to": c.rename})).collect();
    report.data["fontsAdded"] = json!(joined.fonts);
    report.data["written"] = json!(joined.written);
    let packed = |path: &Path| path.to_str() == Some("-") || input::ext(path) == "postext";
    let out = args.get("out").map(Path::new);
    if out.map_or(!target.is_dir(), packed) {
        let path = out.unwrap_or(target);
        let data = OpenOptions::default().from_provider(Arc::new(joined.files))?.to_bundle()?;
        // The book itself takes the result when no other file is named.
        output::write(path, &data)?;
        report.output(json!({"kind": "postext", "path": path, "bytes": data.len()}));
    } else {
        let folder = out.unwrap_or(target);
        let files = joined.files.iter().filter(|(name, _)| out.is_some() || joined.written.contains(*name));
        for (name, data) in files {
            output::write(&output::child(folder, name)?, data)?;
        }
        report.output(json!({"kind": "folder", "path": folder}));
    }
    let renamed: Vec<_> = joined.renamed.iter().map(|c| format!("{} → {}", c.id, c.rename)).collect();
    let renamed = if renamed.is_empty() { String::new() } else { format!(" ({})", renamed.join(", ")) };
    let fonts: Vec<String> = joined.fonts.iter().map(ToString::to_string).collect();
    let fonts = if fonts.is_empty() { String::new() } else { format!(", fonts added: {}", fonts.join(", ")) };
    report.info(&format!(
        "{} added, {} replaced, {}{renamed}{fonts}",
        count(joined.added.len(), "chapter"),
        joined.replaced.len(),
        count(joined.resources.len(), "resource")
    ));
    Ok(())
}
