//! The help screens: one of the whole program and one for each command.
//! `rust/migration/cli-help.ts` writes the data from the 1.x command, so
//! both name the same options. What only this program takes is added here.
use crate::terminal::bold;
use serde_json::Value;
use std::borrow::Cow;

#[derive(Clone)]
pub struct Opt {
    pub name: Cow<'static, str>,
    pub flag: bool,
    short: Option<Cow<'static, str>>,
    arg: Option<Cow<'static, str>>,
    help: Cow<'static, str>,
}
pub struct Command {
    pub name: String,
    summary: String,
    usage: String,
    description: Option<String>,
    book: bool,
    pub options: Vec<Opt>,
    examples: Vec<String>,
}
pub struct Help {
    global: Vec<Opt>,
    book: Vec<Opt>,
    pub commands: Vec<Command>,
}

impl Opt {
    fn read(v: &Value) -> Self {
        let text = |key: &str| v[key].as_str().map(|s| s.to_owned().into());
        Self {
            name: text("name").unwrap_or_default(),
            flag: v["flag"] == true,
            short: text("short"),
            arg: text("arg"),
            help: text("help").unwrap_or_default(),
        }
    }
    fn list(v: &Value) -> Vec<Self> {
        v.as_array().into_iter().flatten().map(Self::read).collect()
    }
}
impl Command {
    fn read(v: &Value) -> Self {
        let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
        Self {
            name: text(&v["name"]),
            summary: text(&v["summary"]),
            usage: text(&v["usage"]),
            description: v["description"].as_str().map(str::to_owned),
            book: v["book"] == true,
            options: Opt::list(&v["options"]),
            examples: v["examples"].as_array().into_iter().flatten().map(text).collect(),
        }
    }
}

/// Name, value and meaning of an option that 1.x does not have.
type Extra = (&'static str, Option<&'static str>, &'static str);
const METADATA: &[Extra] = &[
    ("title", Some("TEXT"), "Title in the properties of the file"),
    ("author", Some("NAME"), "Author in the properties of the file (repeatable)"),
    ("publisher", Some("NAME"), "Publisher in the properties of the file"),
    ("description", Some("TEXT"), "Description in the properties of the file"),
    ("rights", Some("TEXT"), "Rights statement in the properties of the file"),
    ("language", Some("TAG"), "Language in the properties of the file"),
    ("date", Some("YYYY-MM-DD"), "Date in the properties of the file"),
    ("identifier", Some("ID"), "Identifier of the publication"),
];
const FACES: Extra = ("embed-fonts", None, "Leave the font files out with --no-embed-fonts");
const COVER: Extra = ("cover", Some("FILE"), "Picture for the cover");

fn extras(command: &str) -> Vec<Extra> {
    let mut out = match command {
        "pdf" | "cover" => {
            vec![("viewer-actions", None, "Leave out the actions of the viewer with --no-viewer-actions")]
        }
        "html" => vec![("layout", Some("fixed|reflowable"), "The printed pages, or text that flows"), COVER, FACES],
        "epub" => vec![FACES],
        "docx" => vec![("include-source", None, "Leave out the map back to the Markdown with --no-include-source")],
        "jats" | "bits" => vec![
            ("asset-dir", Some("DIR"), "Folder of the figures beside the XML"),
            ("citation-style", Some("configured|numbered"), "How the citations of the text are written"),
        ],
        "import-docx" | "import-idml" => vec![("force", None, "Write into a folder that is not empty")],
        _ => vec![],
    };
    if matches!(command, "pdf" | "cover" | "html" | "epub" | "scorm" | "jats" | "bits" | "brf" | "pef") {
        out.extend(METADATA);
    }
    out
}

const INPUT: [&str; 4] = [
    "  book.postext            a packed book (zip with preset.json)",
    "  folder/                 an unpacked book (preset.json, chapters/, resources/, fonts/)",
    "  a.md b.md …  | folder/  loose Markdown chapters, in the order given (a folder: its",
    "                          .md files by name); add --config, --resources, --fonts, --name",
];

fn plain(name: &'static str, arg: Option<&'static str>, help: &'static str) -> Opt {
    Opt { name: name.into(), flag: arg.is_none(), short: None, arg: arg.map(Into::into), help: help.into() }
}

/// Every command, with the options of this program after those of 1.x.
pub fn read() -> Help {
    let data: Value = serde_json::from_str(include_str!("help.json")).expect("the help is valid");
    let commands = data["commands"].as_array().into_iter().flatten().map(Command::read).collect();
    let mut help = Help { global: Opt::list(&data["global"]), book: Opt::list(&data["book"]), commands };
    let mut add = |after: &str, command: Command| {
        let at = help.commands.iter().position(|c| c.name == after).map_or(0, |at| at + 1);
        help.commands.insert(at, command);
    };
    let layout = "The printed pages, or text that flows (default reflowable)";
    let course = [
        ("out", Some("FILE"), "Output file"),
        ("scorm-version", Some("1.2|2004"), "Version of SCORM (default 2004)"),
        ("passing-score", Some("N"), "Score from 0 to 100 that passes the course"),
        ("layout", Some("fixed|reflowable"), layout),
        FACES,
        COVER,
    ];
    let scorm = Command {
        name: "scorm".into(),
        summary: "A course package (SCORM 1.2 or 2004) with the exercises of the book".into(),
        usage: "postext scorm <input…> -o out.zip".into(),
        description: None,
        book: true,
        options: course.map(|(name, arg, text)| plain(name, arg, text)).into(),
        examples: vec!["postext scorm book.postext -o course.zip".into()],
    };
    add("epub", scorm);
    let braille = data["commands"].as_array().and_then(|list| list.iter().find(|c| c["name"] == "brf"));
    let mut pef = Command::read(braille.unwrap_or(&Value::Null));
    pef.name = "pef".into();
    pef.summary = "Braille pages as a PEF file".into();
    pef.usage = "postext pef <input…> -o out.pef".into();
    pef.examples = vec!["postext pef book.postext -o book.pef --duplex".into()];
    pef.options.push(plain("duplex", None, "Emboss both sides of the sheet"));
    add("brf", pef);
    for command in &mut help.commands {
        // The WebP of 1.x can lose detail, and that of this program does not.
        for own in command.options.iter_mut().filter(|o| o.name == "quality") {
            own.help = "JPEG quality (default 90). A WebP has no loss and ignores it".into();
        }
        for (name, arg, text) in extras(&command.name) {
            if !command.options.iter().any(|o| o.name == name) {
                command.options.push(plain(name, arg, text));
            }
        }
    }
    help
}

fn lines(options: &[&Opt]) -> Vec<String> {
    let label = |o: &Opt| {
        let flag = if o.flag && o.name == "color" { "--[no-]color".into() } else { format!("--{}", o.name) };
        let short = o.short.as_ref().map_or("    ".into(), |s| format!("-{s}, "));
        format!("{short}{flag}{}", o.arg.as_ref().map_or(String::new(), |a| format!(" {a}")))
    };
    let wide = options.iter().map(|o| label(o).chars().count()).max().unwrap_or(0);
    let width = (wide + 2).min(34);
    let row = |o: &&Opt| {
        let l = label(o);
        let turn = if l.chars().count() >= width { format!("\n  {}", " ".repeat(width)) } else { String::new() };
        format!("  {l:<width$}{turn}{}", o.help)
    };
    options.iter().map(row).collect()
}

fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for word in text.split_whitespace() {
        match out.last_mut() {
            Some(line) if line.chars().count() + word.chars().count() < width => {
                line.push(' ');
                line.push_str(word);
            }
            _ => out.push(word.into()),
        }
    }
    out
}

const EXAMPLES: [&str; 12] = [
    "  postext pdf book.postext -o book.pdf",
    "  postext image book.postext --page 1 -o cover.png",
    "  postext images book.postext -o pages/ --dpi 100",
    "  postext html chapters/ --name \"Field notes\" -o notes.html",
    "  postext build book/ --pdf book.pdf --epub book.epub --watch",
    "  postext check book.postext --json",
    "  postext docx book/ -o book.docx && postext import-docx book.docx book/ --dry-run",
    "  postext import-idml book.idml -o book/ --report",
    "  postext jats article/ --profile pmc --package pmc --with-pdf -o article.zip",
    "  postext bits book/ --package zip -o book.zip",
    "  postext design book.postext -o novel.postext && postext pdf other/ --design novel.postext",
    "  postext config --json-schema -o postext-config.schema.json",
];

/// The help of the whole program.
pub fn main() -> String {
    let help = read();
    let width = help.commands.iter().map(|c| c.name.len()).max().unwrap_or(0) + 3;
    let mut out = vec![
        format!(
            "{} {} — typeset Markdown books into PDF, HTML, EPUB, page images and Word",
            bold("postext"),
            env!("CARGO_PKG_VERSION")
        ),
        String::new(),
        bold("Usage"),
        "  postext <command> <input…> [options]".into(),
        "  postext help <command>".into(),
        String::new(),
        bold("Commands"),
    ];
    out.extend(help.commands.iter().map(|c| format!("  {:<width$}{}", c.name, c.summary)));
    out.extend([String::new(), bold("Input")]);
    out.extend(INPUT.map(String::from));
    out.extend([String::new(), bold("Examples")]);
    out.extend(EXAMPLES.map(String::from));
    out.extend([String::new(), format!("{} (every command that reads a book)", bold("Book options"))]);
    out.extend(lines(&help.book.iter().collect::<Vec<_>>()));
    out.extend([String::new(), bold("Global options")]);
    out.extend(lines(&help.global.iter().collect::<Vec<_>>()));
    out.extend([
        String::new(),
        format!(
            "{}  0 done · 1 failed · 2 wrong usage · 3 check found problems, or Word edits not applied",
            bold("Exit codes")
        ),
        String::new(),
        network().into(),
        format!("Run {} for the options of a command. Docs: https://postext.dev/docs", bold("postext help <command>")),
    ]);
    out.join("\n")
}

fn network() -> &'static str {
    if cfg!(feature = "download") {
        "Fonts that a book lacks are downloaded once to the cache. --offline uses the cache alone."
    } else {
        "This program was built without downloads: a book needs its fonts in it, in a folder or in the cache."
    }
}

/// The help of one command.
pub fn of(command: &Command, help: &Help) -> String {
    let mut out = vec![
        format!("{} — {}", bold(&format!("postext {}", command.name)), command.summary),
        String::new(),
        bold("Usage"),
        format!("  {}", command.usage),
    ];
    if let Some(text) = &command.description {
        out.push(String::new());
        out.extend(wrap(text, 78).into_iter().map(|l| format!("  {l}")));
    }
    if command.book {
        out.extend([String::new(), bold("Input")]);
        out.extend(INPUT.map(String::from));
    }
    out.extend([String::new(), bold("Options")]);
    out.extend(lines(&command.options.iter().collect::<Vec<_>>()));
    if command.book {
        let rest: Vec<_> = help.book.iter().filter(|o| !command.options.iter().any(|x| x.name == o.name)).collect();
        out.extend([String::new(), bold("Book options")]);
        out.extend(lines(&rest));
    }
    out.extend([String::new(), bold("Global options")]);
    out.extend(lines(&help.global.iter().collect::<Vec<_>>()));
    out.extend([String::new(), bold("Examples")]);
    out.extend(command.examples.iter().map(|e| format!("  {e}")));
    out.join("\n")
}

/// The command of a name that is not one, when it is a few letters away.
pub fn closest(name: &str) -> Option<String> {
    let distance = |a: &str, b: &str| {
        let (a, b): (Vec<_>, Vec<_>) = (a.chars().collect(), b.chars().collect());
        let mut row: Vec<usize> = (0..=b.len()).collect();
        for (i, x) in a.iter().enumerate() {
            let mut corner = row[0];
            row[0] = i + 1;
            for (j, y) in b.iter().enumerate() {
                let next = (corner + usize::from(x != y)).min(row[j] + 1).min(row[j + 1] + 1);
                corner = std::mem::replace(&mut row[j + 1], next);
            }
        }
        row[b.len()]
    };
    let ranked = read().commands.into_iter().map(|c| (distance(name, &c.name), c.name));
    ranked.min_by_key(|(d, _)| *d).filter(|(d, _)| *d <= 3).map(|(_, name)| name)
}
