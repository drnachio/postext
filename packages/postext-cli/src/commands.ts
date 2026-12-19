// Every command the CLI knows: its options, its help and the module that
// runs it (loaded only when the command is called, so `postext unpack`
// never loads the PDF writer).

import type { OptionSpec } from './args';
import type { CommandContext } from './context';
import { FAIL_OPTIONS } from './failPolicy';

export interface CommandSpec {
  name: string;
  summary: string;
  usage: string;
  description?: string;
  options: OptionSpec[];
  examples: string[];
  /** Lays text out or paints it: needs the canvas (Skia) loaded first. */
  canvas?: boolean;
  run: () => Promise<{ default: (ctx: CommandContext) => Promise<void> }>;
}

export const GLOBAL_OPTIONS: OptionSpec[] = [
  { name: 'json', kind: 'boolean', help: 'Print one JSON object on stdout (outputs, pages, warnings, timings); logs go to stderr' },
  { name: 'report-format', kind: 'string', arg: 'json|github|sarif|gitlab|junit', help: 'Print the warnings for a CI system on stdout: json (as --json), github (workflow annotations), sarif (code scanning), gitlab (Code Quality) or junit (test reports); several, comma separated, each to its --report-file' },
  { name: 'report-file', kind: 'string', arg: 'FILE', help: 'With --report-format: write the report to this file instead of stdout (one file per format, comma separated)' },
  { name: 'path-prefix', kind: 'string', arg: 'DIR', help: 'With --report-format: put this folder in front of each file the warnings name (the book\'s folder in the repository)' },
  { name: 'quiet', short: 'q', kind: 'boolean', help: 'Print errors only' },
  { name: 'verbose', kind: 'boolean', help: 'Print progress and every warning' },
  { name: 'color', kind: 'boolean', help: 'Colour the terminal output (--no-color turns it off; NO_COLOR is honoured)' },
  { name: 'help', short: 'h', kind: 'boolean', help: 'Show the help of the command' },
  { name: 'version', short: 'v', kind: 'boolean', help: 'Print the version' },
];

/** Options of every command that reads a book. */
export const BOOK_OPTIONS: OptionSpec[] = [
  { name: 'locale', short: 'l', kind: 'string', arg: 'TAG', help: 'Language to read a multilingual book in (es, en, pt-BR…)' },
  { name: 'chapters', short: 'c', kind: 'string', arg: 'LIST', help: 'Chapters to lay out, 1-based: "1,3-5" (page numbers restart)' },
  { name: 'set', short: 's', kind: 'list', arg: 'PATH=VALUE', help: 'Change one setting, e.g. --set page.dpi=300 --set bodyText.fontSize.value=11 (repeatable)' },
  { name: 'design', kind: 'string', arg: 'FILE', help: 'Set the book in the design of a design file (.postext from "postext design" or the Sandbox), or of another book' },
  { name: 'design-parts', kind: 'string', arg: 'LIST', help: 'With --design: only these parts, e.g. "page,text,headings"' },
  { name: 'preset', kind: 'string', arg: 'NAME', help: 'Start from a built-in preset, under the book\'s own settings: article (also whitepaper, paper, rfc, spec) for a document of one chapter, its running head the document\'s title, its paragraphs flush, its figures and diagrams floating' },
  { name: 'composition', kind: 'string', arg: 'TAG|auto', help: 'Set the composition rules of a language\'s tradition (es, en-US, en-GB, fr, de; auto: the book\'s language), after --design' },
  { name: 'config', kind: 'string', arg: 'FILE', help: 'Configuration JSON for loose Markdown (or merged over a book\'s)' },
  { name: 'markdown', kind: 'string', arg: 'gfm|none', help: 'Read GitHub-flavoured Markdown (pipe tables, images on their own line, ---, reference links and autolinks) as tables, figures, section breaks and links (gfm, the default of new books), or keep the reading of books made before it (none)' },
  { name: 'variant', kind: 'string', arg: 'NAME', help: 'Build the version of the book a variant of conditions.variants names (teacher-eu…)' },
  { name: 'when', kind: 'list', arg: 'AXIS=VALUE', help: 'Set one axis of the version to build, over --variant: --when audience=teacher --when region=us (output too; repeatable)' },
  { name: 'var', kind: 'list', arg: 'NAME=VALUE', help: 'Set one variable the text prints with :var{NAME} (repeatable)' },
  { name: 'hyphenation-exceptions', kind: 'list', arg: '[LANG=]FILE', help: 'Merge a list of words kept whole (text, TeX \\hyphenation, JSON) into the book\'s for this run: every language\'s list, or LANG\'s; a JSON object of lists by language fills each (repeatable)' },
  { name: 'resources', kind: 'string', arg: 'DIR', help: 'Pictures for loose Markdown; ids are file names without extension' },
  { name: 'fonts', kind: 'string', arg: 'DIR', help: 'Font files bundled with loose Markdown' },
  { name: 'name', kind: 'string', arg: 'TEXT', help: 'Book title for loose Markdown' },
  { name: 'font-dir', kind: 'list', arg: 'DIR', help: 'Extra folder to look for fonts the book does not carry (repeatable)' },
  { name: 'system-fonts', kind: 'boolean', help: 'Also look for fonts in the folders the system and its user install them in (Windows: %LOCALAPPDATA%\\Microsoft\\Windows\\Fonts and C:\\Windows\\Fonts; macOS: ~/Library/Fonts, /Library/Fonts, /System/Library/Fonts; Linux: ~/.local/share/fonts, ~/.fonts, /usr/local/share/fonts, /usr/share/fonts), after --font-dir. Off by default, so a build lays out the same on every machine' },
  { name: 'offline', kind: 'boolean', help: 'Never download fonts (Google Fonts); use cached and embedded faces only' },
  { name: 'cache-dir', kind: 'string', arg: 'DIR', help: 'Where downloaded fonts are kept (default: ~/.cache/postext)' },
  { name: 'threads', kind: 'string', arg: 'N|auto', help: 'Lay the chapters out on N threads (auto: by the length of the book and the cores of the machine); the same pages as on one thread, the default' },
];

const OUT: OptionSpec = { name: 'out', short: 'o', kind: 'string', arg: 'PATH', help: 'Output path ("-" writes to stdout)' };

/** Every version of a book in one run (#1984): the variants to build. */
const VARIANTS_PICK: OptionSpec[] = [
  { name: 'all-variants', kind: 'boolean', help: 'Build every variant of conditions.variants, one output each: book.teacher.pdf, book.student.pdf…' },
  { name: 'variants', kind: 'string', arg: 'LIST', help: 'Build these variants, comma separated, one output each' },
];
/** …and how they are written and run. */
export const VARIANTS_OPTIONS: OptionSpec[] = [
  ...VARIANTS_PICK,
  { name: 'out-pattern', kind: 'string', arg: 'PATTERN', help: 'With --all-variants: output names from {name}, {variant} and {ext} (default "{name}.{variant}.{ext}"; a {variant} in -o works too)' },
];
/** A review of every version at once (#1983). */
const REVIEW_CONDITIONS: OptionSpec = { name: 'review-conditions', kind: 'boolean', help: 'Keep the text of every version, each conditional block and phrase marked in its axis colour with its condition, the text this version leaves out struck through: a proof to review every version in one read' };
const VARIANT_JOBS: OptionSpec = { name: 'jobs', short: 'j', kind: 'number', arg: 'N', help: 'With --all-variants: variants built at once, each on a thread of its own (default 1: one after another, sharing what was measured)' };
/** The commands that build every variant in one run. */
export const VARIANT_COMMANDS = new Set(['pdf', 'html', 'epub', 'jats', 'bits', 'build']);

export const PDF_OPTIONS: OptionSpec[] = [
  { name: 'accessible', kind: 'boolean', help: 'Tagged PDF/UA structure (default: the book\'s setting, else on)' },
  { name: 'color-space', kind: 'string', arg: 'rgb|cmyk|grayscale', help: 'Colour space of the PDF' },
  { name: 'pdfx', kind: 'string', arg: 'none|x1a|x4', help: 'PDF/X standard for print' },
  { name: 'pdfa', kind: 'string', arg: 'none|1b|1a|2b|2u|2a|3b|3u|3a|4|4f', help: 'PDF/A archival standard (with --pdfx and --pdfua in one file)' },
  { name: 'pdfua', kind: 'string', arg: 'none|1|2', help: 'Declare PDF/UA-1, or PDF/UA-2 (PDF 2.0, with --pdfa 4 or 4f or none); tags the file' },
  { name: 'formula-mathml', kind: 'string', arg: 'auto|associated|structure|none', help: 'Where a PDF/UA-2 file carries the formulas\' MathML: an attached file, structure elements, or the alternate text only' },
  { name: 'validate', kind: 'boolean', help: 'Check the PDF with veraPDF (a local `verapdf`) against its PDF/A and PDF/UA targets' },
  { name: 'profile', kind: 'string', arg: 'NAME|FILE', help: 'Output ICC profile: fogra39, fogra51, swop5, gracol2006… or an .icc file' },
  { name: 'die-line', kind: 'string', arg: 'page|none', help: 'The die line of die-cut pages, on its own plate (page, default) or left out (none)' },
  { name: 'outlines', kind: 'boolean', help: 'PDF bookmarks from the headings (--no-outlines leaves them out)' },
  { name: 'page-negative', kind: 'boolean', help: 'Negative pages (white on black), for some print workflows' },
];

export const EXERCISE_KEY_OPTIONS: OptionSpec[] = [
  { name: 'exercise-keys', kind: 'string', arg: 'embed|omit', help: 'Carry exercise answer keys in digital output (embed, default) or omit them for server-side grading (omit)' },
  { name: 'answer-key', kind: 'string', arg: 'FILE', help: 'Write the exercise answer keys as a separate JSON file for server-side grading' },
];

export const HTML_OPTIONS: OptionSpec[] = [
  { name: 'mode', kind: 'string', arg: 'single|multi', help: 'Pages in one column (single) or side by side (multi, default)' },
  { name: 'assets', kind: 'string', arg: 'embed|folder', help: 'Pictures and fonts inside the file (embed) or beside it in assets/ (folder)' },
];

/** Every version on one page, with a switcher for the reader (#1986). */
const HTML_SWITCHER: OptionSpec = { name: 'switcher', kind: 'boolean', help: 'One page with every variant of conditions.variants (or those of --variants), each laid out on its own, and a switcher for the reader: --variant names the one it opens with, ?version=NAME in the address another' };

export const EPUB_OPTIONS: OptionSpec[] = [
  { name: 'layout', kind: 'string', arg: 'fixed|reflowable', help: 'Fixed pages as printed, or reflowable text (default fixed)' },
  { name: 'cover', kind: 'string', arg: 'FILE', help: 'Cover picture (default: the front of the print cover when the book has a print version, else the book\'s thumbnail)' },
  { name: 'optimize-images', kind: 'boolean', help: 'Shrink and re-encode pictures for the EPUB (default: epubGeneration.images.optimize, else off)' },
  { name: 'max-image-side', kind: 'number', arg: 'PX', help: 'Longest side a picture keeps when optimising, 0 keeps the size (default 2048)' },
  { name: 'image-quality', kind: 'number', arg: '1-100', help: 'JPEG quality of optimised pictures (default 82)' },
  { name: 'convert-webp', kind: 'boolean', help: 'Write WebP pictures as JPEG or PNG, for Kindle (default off)' },
  { name: 'marketplace', kind: 'string', arg: 'com|co.uk|de|…', help: 'Kindle store whose delivery fee the weight report estimates (default com)' },
  { name: 'identifier', kind: 'string', arg: 'ID', help: 'The book\'s dc:identifier (an ISBN, urn:uuid:…, a URI), kept whatever the title (default: the first chapter\'s isbn or identifier, else preset.json\'s identifier, else one derived from the book\'s id, never from its title)' },
];

export const IMAGE_OPTIONS: OptionSpec[] = [
  { name: 'format', short: 'f', kind: 'string', arg: 'png|jpeg|webp', help: 'Image format (default: from the file name, else png)' },
  { name: 'dpi', kind: 'number', arg: 'N', help: 'Resolution in dots per inch (default 150)' },
  { name: 'quality', kind: 'number', arg: '1-100', help: 'JPEG / WebP quality (default 90)' },
  { name: 'print-preview', kind: 'boolean', help: 'Show the trim and bleed as a printer sees them' },
];

/** The parts of a design, as the engine's DESIGN_PARTS lists them (a test
 *  pins the two together; the help loads no engine). */
export const DESIGN_PART_NAMES = ['page', 'writing', 'colors', 'text', 'composition', 'headings', 'lists', 'figures', 'callouts', 'exercises', 'comics', 'running', 'parts', 'output', 'folio', 'cover', 'advanced'];

const PAGES_HELP = 'Pages as printed ("3", "7-9", "iv") or by position ("#1", "#10-#20"), comma separated';

export const COMMANDS: CommandSpec[] = [
  {
    name: 'pdf',
    summary: 'Typeset the book into a PDF',
    usage: 'postext pdf <input…> [-o book.pdf]',
    options: [OUT, ...PDF_OPTIONS, REVIEW_CONDITIONS, ...VARIANTS_OPTIONS, VARIANT_JOBS, ...FAIL_OPTIONS],
    examples: ['postext pdf book.postext -o book.pdf', 'postext pdf chapters/*.md --name "My book" -o book.pdf', 'postext pdf book.postext --pdfx x4 --profile fogra51', 'postext pdf thesis.postext --pdfa 2u --pdfua 1 --validate', 'postext pdf book.postext --all-variants -o out/book.pdf --jobs 2', 'postext pdf book.postext --review-conditions -o review.pdf'],
    canvas: true,
    run: () => import('./commands/pdf'),
  },
  {
    name: 'html',
    summary: 'Write the laid-out pages as an HTML page',
    usage: 'postext html <input…> [-o book.html | -o folder/]',
    description: 'A path ending in .html gets one self-contained file; any other path is a folder with index.html and assets/.',
    options: [OUT, ...HTML_OPTIONS, ...EXERCISE_KEY_OPTIONS, HTML_SWITCHER, REVIEW_CONDITIONS, ...VARIANTS_OPTIONS, VARIANT_JOBS, ...FAIL_OPTIONS],
    examples: ['postext html book.postext -o book.html', 'postext html book.postext -o site/ --mode single', 'postext html book.postext --switcher -o book.html', 'postext html book.postext --switcher --variants student,teacher --variant teacher -o book.html'],
    canvas: true,
    run: () => import('./commands/html'),
  },
  {
    name: 'epub',
    summary: 'Write an EPUB 3 book',
    usage: 'postext epub <input…> [-o book.epub]',
    options: [OUT, ...EPUB_OPTIONS, ...EXERCISE_KEY_OPTIONS, ...VARIANTS_OPTIONS, VARIANT_JOBS, ...FAIL_OPTIONS],
    examples: ['postext epub book.postext -o book.epub', 'postext epub book.postext --layout reflowable'],
    canvas: true,
    run: () => import('./commands/epub'),
  },
  {
    name: 'cover',
    summary: 'Typeset the print cover of a version: the sheet as a PDF, or the front cover as an image',
    usage: 'postext cover <input…> [--print-version ID] [--sheet cover|jacket|endpaper-front|endpaper-back] [-o cover.pdf | -o front.png]',
    description: 'The cover sheet of one of the book\'s print versions (its production settings): back, spine and front (and the flaps) at the size the binding and the book\'s pages give, with the bleed and the fold marks, set from the book\'s cover design and its cover Markdown; the title, the author and the spine come from the book\'s metadata when the cover Markdown leaves them out. A path ending in .png, .jpg or .webp (or --format) paints one panel of it, the front cover unless --zone names another.',
    options: [
      OUT,
      { name: 'print-version', kind: 'string', arg: 'ID', help: 'The print version (production.versions[].id; default: the first)' },
      { name: 'sheet', kind: 'string', arg: 'NAME', help: 'cover (default), jacket, endpaper-front or endpaper-back' },
      { name: 'zone', kind: 'string', arg: 'NAME', help: 'For an image: front (default), back, spine, flapFront, flapBack, or sheet for the whole' },
      { name: 'guides', kind: 'boolean', help: 'For an image: the whole sheet with the trim, folds, safe areas and the platform\'s barcode box drawn over it, to check against a printer\'s template' },
      { name: 'bleed-guide', kind: 'boolean', help: 'For an image: the proof of --guides with the edge of the sheet drawn too, where the bleed (or a case\'s turn-in) ends' },
      ...PDF_OPTIONS,
      ...IMAGE_OPTIONS,
    ],
    examples: ['postext cover book.postext -o cover.pdf', 'postext cover book.postext --print-version hardcover --sheet jacket -o jacket.pdf', 'postext cover book.postext -o front.jpg --dpi 300', 'postext cover book.postext --print-version kdp -o proof.png --guides', 'postext cover book.postext --print-version kdp -o proof.png --bleed-guide'],
    canvas: true,
    run: () => import('./commands/cover'),
  },
  {
    name: 'image',
    summary: 'Render one page as an image',
    usage: 'postext image <input…> --page N [-o page.png]',
    options: [{ name: 'page', short: 'p', kind: 'string', arg: 'N|#N', help: 'The page: as printed ("12", "iv") or by position ("#1")' }, OUT, ...IMAGE_OPTIONS],
    examples: ['postext image book.postext --page 1 -o cover.png', 'postext image book.postext -p "#3" --dpi 300 -f jpeg -o - > p3.jpg'],
    canvas: true,
    run: () => import('./commands/image'),
  },
  {
    name: 'diagram',
    summary: 'Draw one diagram (or every one of a book) in the book\'s design, cropped, with its check',
    usage: 'postext diagram <input…> [-o PATH|-] [-f svg|pdf|png|webp|jpeg] [--id ID] [--width column|page|LENGTH] [--json]',
    description: 'Draws a diagram written as code (.mmd/.mermaid, .dot/.gv, .d2, .puml/.plantuml, "-" for stdin, a block of a Markdown file as chapter.md#fig:id, or a diagram of a book with --id) in the book\'s fonts, ink, diagrams and diagramThemes, at the width of the column it prints in, cropped to the drawing. Reports the scale it is set at, its printed size, the thinnest stroke and smallest word, the alt text, the node boxes and every diagram warning with the problem codes of postext check (--json: a "diagrams" entry each). No book layout, no browser. Exit code 3 when a diagram does not draw (with --strict, on any warning; --fail-on picks the problems).',
    options: [
      { ...OUT, help: 'Output file ("-" writes to stdout), or a folder for several diagrams (default: {id}.svg here)' },
      { name: 'format', short: 'f', kind: 'string', arg: 'svg|pdf|png|webp|jpeg', help: 'File format (default: from the -o name, else svg)' },
      { name: 'id', kind: 'list', arg: 'ID', help: 'The diagram of the book or Markdown file: a fence\'s #id (fig:login, or login) or a diagram resource (repeatable)' },
      { name: 'index', kind: 'number', arg: 'N', help: 'The Nth diagram of the book or Markdown file, 1-based' },
      { name: 'all', kind: 'boolean', help: 'Every diagram of the book or Markdown files, into the -o folder' },
      { name: 'lang', kind: 'string', arg: 'mermaid|dot|d2|plantuml', help: 'The language of the source (default: from the file extension; Mermaid for stdin)' },
      { name: 'width', kind: 'string', arg: 'column|page|LENGTH|N%', help: 'The slot it is drawn for: one text column (default), the text block (page), a length (8cm, 480px) or a share of the column (60%); the fence\'s size=page and width apply unless this is given' },
      { name: 'fit', kind: 'string', arg: 'column|natural', help: 'Scale a drawing wider than its slot down to it (column), or keep its own size (natural); default diagrams.fit' },
      { name: 'theme', kind: 'string', arg: 'NAME', help: 'Draw in this theme: a built-in one or a diagramThemes id, over the fence\'s' },
      { name: 'nudge', kind: 'list', arg: 'ID:X,Y', help: 'Try a layout hint without writing it: move node ID by X, Y em of the node labels (repeatable, over the fence\'s)' },
      { name: 'pad', kind: 'string', arg: 'LENGTH', help: 'Room around the drawing (default 0)' },
      { name: 'background', kind: 'string', arg: 'transparent|paper|COLOR', help: 'The ground: none (default), the book\'s paper colour, or a colour (#ffffff)' },
      { name: 'svg-fonts', kind: 'string', arg: 'embed|none', help: 'Embed the faces the words are set in, so the SVG looks the same without them installed (embed, default), or name them only (none)' },
      { name: 'dpi', kind: 'number', arg: 'N', help: 'Resolution of a PNG, WebP or JPEG (default 150)' },
      { name: 'quality', kind: 'number', arg: '1-100', help: 'WebP / JPEG quality (default 90)' },
      { name: 'pattern', kind: 'string', arg: 'NAME', help: 'File names in the -o folder: {id}, {n}, {chapter}, {ext} (default "{id}.{ext}")' },
      { name: 'check-only', kind: 'boolean', help: 'Write no file: only the check' },
      { name: 'strict', kind: 'boolean', help: 'Exit code 3 on any warning' },
      { name: 'fail-on', kind: 'string', arg: 'LIST', help: 'Exit code 3 on these problems only, comma separated: syntaxError, typeUnsupported, styleIgnored, unknownClass, unknownTheme, chartDataMissing, scaled, hairline, textTooSmall, staleHint' },
      { name: 'watch', short: 'w', kind: 'boolean', help: 'Draw again whenever the source, the book, the design or the config changes (with --json, one JSON line per round)' },
      ...PDF_OPTIONS.filter((o) => o.name === 'color-space' || o.name === 'profile' || o.name === 'accessible'),
    ],
    examples: [
      'postext diagram flow.mmd -o flow.svg',
      'postext diagram chapters/03-auth.md#fig:login --json --check-only',
      'postext diagram book/ --id fig:login -f pdf -o login.pdf --design house.postext',
      'cat flow.dot | postext diagram - --lang dot -o - > flow.svg',
      'postext diagram book/ --all -o snapshots/ --json --fail-on syntaxError,textTooSmall,staleHint',
      'postext diagram flow.mmd --nudge "B:2.5,-1" --watch -o flow.svg',
    ],
    canvas: true,
    run: () => import('./commands/diagram'),
  },
  {
    name: 'images',
    summary: 'Render every page (or a range) as images',
    usage: 'postext images <input…> [-o folder/] [--pages LIST]',
    options: [
      { ...OUT, help: 'Output folder (default: pages/)' },
      { name: 'pages', short: 'p', kind: 'string', arg: 'LIST', help: PAGES_HELP },
      { name: 'pattern', kind: 'string', arg: 'NAME', help: 'File names: {n} position, {n:03} padded, {label} printed number, {chapter} (default "page-{n:03}")' },
      { name: 'jobs', short: 'j', kind: 'number', arg: 'N', help: 'Images encoded at once (default: CPU count)' },
      ...IMAGE_OPTIONS,
    ],
    examples: ['postext images book.postext -o pages/ --dpi 72', 'postext images book.postext --pages 1-10 -f webp'],
    canvas: true,
    run: () => import('./commands/images'),
  },
  {
    name: 'docx',
    summary: 'Export the chapters to a Word document',
    usage: 'postext docx <input…> [-o book.docx] [--variant semantic|formatted|facsimile]',
    description: 'Two documents of flowing text, editable in Word and Google Docs, built from the Markdown with native headings, lists, tables, notes and equations. semantic: content only, in plain styles that name each part, for correcting the words. formatted (default): the same text with the book\'s design as far as Word allows (page, columns, fonts, openers, boxes, running heads), with the book\'s fonts embedded. A third, facsimile, sets the PDF\'s pages line by line in text boxes, for comparing with the PDF; it is hard to edit and does not open well in Google Docs. All carry an export map: give the edited file back to `postext import-docx file.docx <book>` and the edits go into the chapters and resources.',
    options: [
      OUT,
      { name: 'variant', kind: 'string', arg: 'semantic|formatted|facsimile', help: 'Content only in plain styles (semantic), the book\'s design (formatted, the default) or the PDF\'s pages in text boxes (facsimile, lays the book out)' },
      { name: 'embed-fonts', kind: 'boolean', help: 'formatted, facsimile: embed the book\'s faces (default on; --no-embed-fonts names them only)' },
    ],
    examples: ['postext docx book.postext -o book.docx', 'postext docx book/ --variant semantic -o words.docx', 'postext docx book/ --variant facsimile -o pages.docx'],
    canvas: true,
    run: () => import('./commands/docx'),
  },
  {
    name: 'jats',
    summary: 'The book as a journal article in JATS XML',
    usage: 'postext jats <input…> [-o article.xml] [--tag-set publishing|archiving|authoring] [--profile pmc|scielo] [--package zip|pmc|meca] [--with-pdf] [--crossref FILE]',
    description: 'The article in JATS XML (NISO Z39.96) from the Markdown and the `article` front matter: journal and article metadata (authors with ORCID iDs and CRediT roles, affiliations with ROR ids, dates, licence, funding), sections, lists, figures and tables with their alt text, formulas as MathML with their TeX, footnotes, cross-references and the reference list both structured and as the citation style prints it. The figures are written beside the XML, or packed with it: --package zip, pmc (PubMed Central\'s flat package) or meca (NISO MECA). --profile checks PubMed Central\'s or SciELO\'s rules too. --crossref also writes the Crossref deposit (schema 5.3.1) of the article\'s DOI; nothing is sent.',
    options: [
      OUT,
      { name: 'tag-set', kind: 'string', arg: 'publishing|archiving|authoring', help: 'JATS tag set (default publishing)' },
      { name: 'jats-version', kind: 'string', arg: '1.4|1.3', help: 'JATS version (default 1.4)' },
      { name: 'profile', kind: 'string', arg: 'none|pmc|scielo', help: 'Also check the rules of PubMed Central (pmc; figures as PNG) or SciELO (scielo)' },
      { name: 'math', kind: 'string', arg: 'mathml+tex|mathml|tex', help: 'Formulas as MathML and TeX side by side (default), or one of them' },
      { name: 'references', kind: 'string', arg: 'both|element|mixed', help: 'Each reference structured (element), as printed (mixed) or both (default)' },
      { name: 'figures', kind: 'string', arg: 'original|png|tiff', help: 'Figure files as the book keeps them (default) or drawn as PNG or TIFF' },
      { name: 'package', kind: 'string', arg: 'zip|pmc|meca', help: 'Pack the XML and its figures (and the PDF) into a zip, PubMed Central\'s package or a MECA package' },
      { name: 'with-pdf', kind: 'boolean', help: 'Lay the book out and add its PDF beside the XML or in the package' },
      { name: 'crossref', kind: 'string', arg: 'FILE', help: 'Also write the Crossref deposit XML here (needs --depositor-name, --depositor-email, --registrant)' },
      { name: 'depositor-name', kind: 'string', arg: 'NAME', help: 'With --crossref: who deposits' },
      { name: 'depositor-email', kind: 'string', arg: 'EMAIL', help: 'With --crossref: where Crossref answers' },
      { name: 'registrant', kind: 'string', arg: 'NAME', help: 'With --crossref: the organisation the DOI is registered for' },
      { name: 'resource-url', kind: 'string', arg: 'URL', help: 'With --crossref: the article\'s landing page (default https://doi.org/<doi>)' },
      ...VARIANTS_OPTIONS,
      VARIANT_JOBS,
    ],
    examples: ['postext jats article/ -o article.xml', 'postext jats article/ --profile pmc --package pmc --with-pdf -o article.zip', 'postext jats article.postext --crossref deposit.xml --depositor-name "Field Press" --depositor-email doi@example.org --registrant "Field Press"'],
    canvas: true,
    run: () => import('./commands/jats'),
  },
  {
    name: 'bits',
    summary: 'The book in BITS XML, the JATS tag suite for books',
    usage: 'postext bits <input…> [-o book.xml] [--bits-version 2.2|2.1] [--package zip] [--with-pdf]',
    description: 'The book in BITS XML (the Book Interchange Tag Suite, JATS\'s sibling for books): book-meta from the first chapter\'s front matter (title, authors and editors, ISBNs with the versions\' own, publisher, date, edition, copyright, licence), the chapters before the first numbered one as front matter (preface, foreword, dedication, the contents from :::toc), a book-part per part and chapter with its label, sections, figures, tables, formulas as MathML with their TeX, notes and cross-references, and in book-back the works cited, the glossary and the index from the :index marks. The figures are written beside the XML, or packed with it: --package zip.',
    options: [
      OUT,
      { name: 'bits-version', kind: 'string', arg: '2.2|2.1', help: 'BITS version (default 2.2)' },
      { name: 'math', kind: 'string', arg: 'mathml+tex|mathml|tex', help: 'Formulas as MathML and TeX side by side (default), or one of them' },
      { name: 'references', kind: 'string', arg: 'both|element|mixed', help: 'Each reference structured (element), as printed (mixed) or both (default)' },
      { name: 'figures', kind: 'string', arg: 'original|png|tiff', help: 'Figure files as the book keeps them (default) or drawn as PNG or TIFF' },
      { name: 'package', kind: 'string', arg: 'zip', help: 'Pack the XML and its figures (and the PDF) into a zip' },
      { name: 'with-pdf', kind: 'boolean', help: 'Lay the book out and add its PDF beside the XML or in the zip' },
      ...VARIANTS_OPTIONS,
      VARIANT_JOBS,
    ],
    examples: ['postext bits book/ -o book.xml', 'postext bits book.postext --package zip --with-pdf -o book.zip'],
    canvas: true,
    run: () => import('./commands/bits'),
  },
  {
    name: 'brf',
    summary: 'The book in braille: a BRF file, or PEF',
    usage: 'postext brf <input…> [-o book.brf] [--code auto|ueb|es|fr] [--grade 1|2] [--cells N] [--lines N] [--math-code nemeth|latex] [--format brf|pef]',
    description: 'The book\'s text and formulas in braille, on braille pages of --cells by --lines (40 by 25 unless the book\'s braille settings say otherwise): a title page from the front matter, each chapter on a new page, headings centered (level 1) or at cell 5 and 7, paragraphs 3-1, lists 1-3, boxes between box lines, tables in the listed format, pictures as transcriber\'s notes with their caption and description, notes at the end of the chapter, and the braille page number at the right of each page\'s last line. The text is written in Unified English Braille, the Spanish or the French code (auto: the book\'s language), uncontracted, or with UEB\'s whole-word contractions for --grade 2. Formulas are written in the Nemeth Code (between the Nemeth switch indicators in UEB text) or as their TeX. BRF is North American Braille ASCII; a .pef file (or --format pef) is the Portable Embosser Format.',
    options: [
      OUT,
      { name: 'code', kind: 'string', arg: 'auto|ueb|es|fr', help: 'The literary code (default: braille.code, else auto, the book\'s language)' },
      { name: 'grade', kind: 'string', arg: '1|2', help: 'Uncontracted (1) or contracted (2, UEB only)' },
      { name: 'cells', kind: 'number', arg: 'N', help: 'Cells per line (default 40)' },
      { name: 'lines', kind: 'number', arg: 'N', help: 'Lines per page, the page number\'s included (default 25)' },
      { name: 'math-code', kind: 'string', arg: 'nemeth|latex', help: 'Formulas in the Nemeth Code or as their TeX (default: nemeth for UEB, latex for the other codes)' },
      { name: 'format', kind: 'string', arg: 'brf|pef', help: 'The file\'s format (default: by the extension of -o, else brf)' },
    ],
    examples: ['postext brf book/ -o book.brf', 'postext brf book.postext --grade 2 --cells 32 --lines 27 -o book.brf', 'postext brf book/ -o book.pef'],
    run: () => import('./commands/brf'),
  },
  {
    name: 'idml',
    summary: 'The laid-out pages as an InDesign package (IDML)',
    usage: 'postext idml <input…> [-o book.idml] [--images embed|link] [--lines keep|reflow] [--spreads facing|single] [--fonts] [--conditions all|active]',
    description: 'The PDF\'s pages as an InDesign Markup package: facing spreads for a book with mirrored margins (else one page per spread), rules, boxes, paths and pictures as page items, each composed frame\'s text as a text frame with its own story, callout styles as paragraph styles, authored CMYK colours as swatches. Every line ends where Postext ended it unless --lines reflow leaves the paragraphs to InDesign\'s composer.',
    options: [
      OUT,
      { name: 'images', kind: 'string', arg: 'embed|link', help: 'Pictures inside the file (embed, default) or beside it in Links/ (link)' },
      { name: 'lines', kind: 'string', arg: 'keep|reflow', help: 'Lines as Postext broke them (keep, default) or left to InDesign\'s composer (reflow)' },
      { name: 'text', kind: 'string', arg: 'thread|frames', help: 'Running text threaded through a frame per column (thread, default) or a frame per block (frames)' },
      { name: 'spreads', kind: 'string', arg: 'facing|single', help: 'Facing spreads or one page to a spread, whatever the margins say (default: facing for mirrored margins)' },
      { name: 'fonts', kind: 'boolean', help: 'Write the font files beside the package, in Document fonts/' },
      { name: 'conditions', kind: 'string', arg: 'all|active', help: 'A book with versions: every version\'s text as InDesign conditional text, a condition per axis value and a condition set per variant (all, default), or the active version only, as the PDF prints it (active)' },
    ],
    examples: ['postext idml book/ -o book.idml', 'postext idml book/ -o out/book.idml --images link --fonts', 'postext idml book/ -o teacher.idml --variant teacher --conditions active'],
    canvas: true,
    run: () => import('./commands/idml'),
  },
  {
    name: 'import-docx',
    summary: 'Bring Word edits back into a book, or turn a Word document into one',
    usage: 'postext import-docx <file.docx> <book> [--dry-run]  |  postext import-docx <file.docx> [-o folder/ | -o book.postext]',
    description: 'With a book (folder, .postext or Markdown files) and a file `postext docx` exported from it: the edits made in Word are merged into the chapter files and the resources\' wording (preset.json), and each one is reported as applied, in conflict with a change made since the export, or rejected (generated text). Exit code 3 when an edit was not applied. A flow file that Google Docs saved comes back too: Docs leaves the export map out, and it is written again from the book (if the book changed since the export, the report says so). Any other Word file is converted into a new book with the import template.',
    options: [
      { name: 'dry-run', short: 'n', kind: 'boolean', help: 'With a book: print the diff and the report, write nothing' },
      { name: 'resources', kind: 'string', arg: 'DIR', help: 'With loose Markdown chapters: their pictures folder (its resources.json takes caption edits)' },
      { ...OUT, help: 'A .postext file, or a folder for the unpacked book (default: the .docx name)' },
      { name: 'template', short: 't', kind: 'string', arg: 'FILE', help: 'Import template (.json, or a .docx that carries one); default: the one inside the file' },
      { name: 'split', kind: 'boolean', help: 'A chapter at every level-1 heading (default on; --no-split keeps one chapter)' },
      { name: 'locale', short: 'l', kind: 'string', arg: 'TAG', help: 'Language of the text (default en); with a book, the edition the file was exported from' },
      { name: 'config', kind: 'string', arg: 'FILE', help: 'Configuration JSON whose styles the import maps to' },
      { name: 'name', kind: 'string', arg: 'TEXT', help: 'Book title (default: the document title)' },
      { name: 'report', kind: 'boolean', help: 'Print the quality report of the document' },
      { name: 'auto-thumbnail', kind: 'boolean', help: 'With a .postext output: paint the first page as the cover (default on)' },
    ],
    examples: ['postext import-docx book.docx book/ --dry-run', 'postext import-docx book.docx book/', 'postext import-docx manuscript.docx -o manuscript/', 'postext import-docx manuscript.docx -o manuscript.postext --locale es'],
    canvas: true,
    run: () => import('./commands/importDocx'),
  },
  {
    name: 'import-idml',
    summary: 'Turn an InDesign document (IDML), or a zipped InDesign package, into a book',
    usage: 'postext import-idml <file.idml|package.zip> [-o folder/ | -o book.postext] [--layout auto|pages|flow] [--document PATH]',
    description: 'Reads an InDesign Markup package (File › Save As › InDesign Markup in InDesign; an .indd is not read) and writes a Postext book: the chapters as Markdown, the configuration the document\'s styles and pages give, and its pictures and tables as resources. pages: composed pages that follow the document page for page, each frame where it stood. flow: a flowing book, the text in reading order under the document\'s styles, for a book that Postext will set again. auto picks one and says why. Lines the document ends with forced line breaks stay the lines of the book. The file may also be a zipped InDesign package (the folder File › Package makes, zipped, with Include IDML ticked): its IDML is imported (--document names it when there are several; an .indd alone is not read), with the pictures of its Links/ folder and the font files of its Document fonts/ folder, which the book carries. Linked pictures are read from --links first, then from the package, then from beside the file and its Links/ folder; the ones not found are listed. The fonts the document names are listed too: a bare .idml carries no font files, so give them with --font-dir when the book is built; for a package, a face found in --font-dir is carried instead of the package\'s. What Postext has no equivalent for is counted in the report (--report prints it, --json carries it); nothing is left out silently.',
    options: [
      { ...OUT, help: 'A .postext file, or a folder for the unpacked book (default: the file\'s name)' },
      { name: 'document', kind: 'string', arg: 'PATH', help: 'A zipped package that holds several IDML documents: the one to import, by its path in the zip (Book/Book.idml)' },
      { name: 'layout', kind: 'string', arg: 'auto|pages|flow', help: 'Composed pages as in the document (pages), a flowing book (flow), or the importer\'s choice (auto, default)' },
      { name: 'links', kind: 'string', arg: 'DIR', help: 'Folder of the linked pictures, before the package\'s (default: the package\'s Links/, beside the file, and its Links/)' },
      { name: 'name', kind: 'string', arg: 'TEXT', help: 'Book title (default: the document\'s)' },
      { name: 'locale', short: 'l', kind: 'string', arg: 'TAG', help: 'Language of the text (default: the one most of the text is set in)' },
      { name: 'hidden', kind: 'boolean', help: 'Read hidden layers and hidden objects too' },
      { name: 'pasteboard', kind: 'boolean', help: 'Read what lies on the pasteboard too' },
      { name: 'non-printing', kind: 'boolean', help: 'Read non-printing objects too' },
      { name: 'conditions', kind: 'string', arg: 'when|visible|all', help: 'Conditional text: kept as the book\'s versions, each condition a :when test and each condition set a variant (when, default), only what is switched on (visible), or all of it as ordinary text (all)' },
      { name: 'changes', kind: 'string', arg: 'accept|reject', help: 'Tracked changes: as if accepted (default) or rejected' },
      { name: 'masters', kind: 'boolean', help: 'Master-page items as running heads and decoration (default on; --no-masters leaves them out)' },
      { name: 'report', kind: 'boolean', help: 'Print the import report: every finding, and how each paragraph style was read' },
      { name: 'auto-thumbnail', kind: 'boolean', help: 'With a .postext output: paint the first page as the cover (default on)' },
      { name: 'font-dir', kind: 'list', arg: 'DIR', help: 'Where the cover finds the document\'s fonts; with a package, faces found here are carried instead of the package\'s (repeatable)' },
      { name: 'offline', kind: 'boolean', help: 'Never download fonts for the cover' },
      { name: 'cache-dir', kind: 'string', arg: 'DIR', help: 'Where downloaded fonts are kept (default: ~/.cache/postext)' },
    ],
    examples: ['postext import-idml book.idml -o book/', 'postext import-idml package.zip -o book.postext', 'postext import-idml package.zip --document Book/Book.idml -o book/', 'postext import-idml book.idml -o book.postext --layout flow --links pictures/', 'postext import-idml book.idml --report --json'],
    canvas: true,
    run: () => import('./commands/importIdml'),
  },
  {
    name: 'join',
    summary: 'Join chapters to the book from other .postext books (a part of it made apart) and Markdown files, each in its place',
    usage: 'postext join <book> <part.postext|chapter.md>... [--chapters LIST] [--rename OLD=NEW] [--dry-run] [-o book.postext | -o folder/]',
    description: 'A book made in parts (a module converted on another computer, chapters laid out apart, a chapter corrected and exported again) comes back together: each chapter of the part keeps the number the layout gives it (its level-1 heading\'s {startAt=N}, else one more than the numbered chapter before; a heading style with numbered: false counts for nothing) and takes the place of the book\'s chapter with that number, or is added at its place (one past the book\'s last right after the last numbered chapter, before the back matter). Several files may come at once, each counted on its own, in the order of their names: a Markdown chapter whose heading states no number takes the one its file is named after (03-….md), else the one after the book\'s last. A chapter with no number (a cover, a dedication, a bibliography) takes the place of the book\'s unnumbered chapter of the same title, else goes where its file puts it (after the numbered chapter before it; 00-….md with the front matter). --chapters changes that, one entry per chapter of the part. The resources its text uses come along with their files; one named as a resource the book keeps using (in another chapter, its design or another resource) is renamed, with every reference to it. The design stays the book\'s: of the part\'s settings only the font families the book lacks are taken. The book is edited in place (its other editions, covers and stored layouts stay as they are) unless -o writes the result elsewhere; --dry-run prints what would happen. The Sandbox does the same with Import chapters… in the Chapters panel\'s book menu.',
    options: [
      { name: 'chapters', kind: 'string', arg: 'LIST', help: 'What becomes of each chapter of the part, in its order: add, add:N, replace, replace:N, add@K (after the book\'s chapter K, from 1; add@0 first), replace@K (a chapter with no number in place of the book\'s K-th, which has none either) or skip (default: what --dry-run shows)' },
      { name: 'rename', kind: 'list', arg: 'OLD=NEW', help: 'The id a clashing resource of the part takes, instead of the one proposed (repeatable)' },
      { name: 'locale', short: 'l', kind: 'string', arg: 'TAG', help: 'The edition of a multilingual book the chapters join, and the one the part is read in (default: the book\'s language)' },
      { name: 'dry-run', short: 'n', kind: 'boolean', help: 'Print the plan, write nothing' },
      { ...OUT, help: 'Write the joined book here (a .postext, or a folder) instead of in place' },
    ],
    examples: ['postext join book/ chapter-9.postext --dry-run', 'postext join book.postext 00-dedication.md 07-dusk.md bibliography.md', 'postext join book.postext part.postext --chapters "replace,add:5" --rename fig-1-1=fig-5-1', 'postext join book/ part.postext -o joined.postext --json'],
    run: () => import('./commands/join'),
  },
  {
    name: 'pack',
    summary: 'Pack a folder or loose files into a .postext bundle',
    usage: 'postext pack <folder | files…> [-o book.postext]',
    description: 'A folder with preset.json is zipped as it is. Loose Markdown files become the chapters, in the order given.',
    options: [
      OUT,
      { name: 'id', kind: 'string', arg: 'ID', help: 'Bundle id (default: a slug of the name)' },
      { name: 'description', kind: 'string', arg: 'TEXT', help: 'Bundle description' },
      { name: 'identifier', kind: 'string', arg: 'ID', help: 'The book\'s stable identifier, written as preset.json\'s identifier: an ISBN, urn:uuid:… or a URI (an EPUB\'s dc:identifier)' },
      { name: 'thumbnail', kind: 'string', arg: 'FILE', help: 'Cover picture (default: the first page, painted)' },
      { name: 'auto-thumbnail', kind: 'boolean', help: 'Paint the first page as the cover when the book has none (default on; --no-auto-thumbnail leaves it out)' },
    ],
    examples: ['postext pack my-book/ -o my-book.postext', 'postext pack 01.md 02.md --name "Notes" --config config.json --resources img/'],
    canvas: true,
    run: () => import('./commands/pack'),
  },
  {
    name: 'design',
    summary: 'Take a book\'s design into a design file',
    usage: 'postext design <input…> [-o design.postext] [--parts LIST]',
    description: `A design file is a .postext with no chapters: the settings of the parts asked for (the Design panel's groups: ${DESIGN_PART_NAMES.join(', ')}), with the font files and colour profile they name. A font marked as not redistributable is left out. The text, the resources and the settings that belong to the book as a whole (language, direction, numerals, resource types, checks) are not part of a design. Give it to any book with --design, or import it in the Sandbox's Design panel.`,
    options: [
      { ...OUT, help: 'The design file (default: <book>.design.postext)' },
      { name: 'parts', kind: 'string', arg: 'LIST', help: 'The parts to take, comma separated (default: all)' },
      { name: 'design-name', kind: 'string', arg: 'TEXT', help: 'The design\'s name (default: the book\'s)' },
      { name: 'id', kind: 'string', arg: 'ID', help: 'The design\'s id (default: a slug of the name)' },
      { name: 'description', kind: 'string', arg: 'TEXT', help: 'A line on what the design is for' },
    ],
    examples: ['postext design book.postext -o novel.postext', 'postext design book/ --parts page,text,headings -o type.postext', 'postext pdf other/ --design novel.postext -o other.pdf'],
    run: () => import('./commands/design'),
  },
  {
    name: 'config',
    summary: 'The JSON Schema of a configuration, or a book\'s configuration with every default filled in',
    usage: 'postext config --json-schema [--section NAME] [-o schema.json]  |  postext config --effective [input…] [--section PATH] [-o config.json]',
    description: 'The schema (JSON Schema draft 2020-12, generated from the engine\'s types; also at https://postext.dev/schemas/postext-config.schema.json) describes every setting of a configuration (a preset.json\'s "config", a --config file, a design) with its type, its words and its documentation: give it to an editor with "$schema", or to an agent. --effective prints what a configuration comes to with the defaults filled in (the same sections and shapes as the Sandbox\'s sandbox_get_config with effective: true): the book\'s, with --design, --config and --set applied; with no book, a --config file and --set over the defaults. --section narrows either to one section (diagrams, codeStyle, header…), --effective also to a setting inside one (diagrams.font).',
    options: [
      { name: 'json-schema', kind: 'boolean', help: 'Print the JSON Schema of a configuration' },
      { name: 'effective', kind: 'boolean', help: 'Print the configuration with every default filled in' },
      { name: 'section', kind: 'string', arg: 'NAME|PATH', help: 'Only this section (diagrams, codeStyle…), or with --effective a setting inside one (diagrams.font)' },
      { ...OUT, help: 'Write the JSON here instead of stdout' },
    ],
    examples: ['postext config --json-schema -o postext-config.schema.json', 'postext config --json-schema --section diagrams', 'postext config --effective book/ --section diagrams', 'postext config --effective --config config.json --section codeStyle', 'postext config --effective --section diagrams.font'],
    canvas: true,
    run: () => import('./commands/config'),
  },
  {
    name: 'unpack',
    summary: 'Extract a .postext bundle into a folder',
    usage: 'postext unpack <book.postext> [-o folder/]',
    options: [{ ...OUT, help: 'Output folder (default: the bundle name)' }, { name: 'force', kind: 'boolean', help: 'Write into a folder that is not empty' }],
    examples: ['postext unpack book.postext -o book/'],
    run: () => import('./commands/unpack'),
  },
  {
    name: 'info',
    summary: 'Describe a book: chapters, fonts, resources, locales',
    usage: 'postext info <input…> [--pages]',
    options: [{ name: 'pages', kind: 'boolean', help: 'Lay the book out to count its pages' }],
    examples: ['postext info book.postext', 'postext info book.postext --pages --json'],
    canvas: true,
    run: () => import('./commands/info'),
  },
  {
    name: 'check',
    summary: 'Lay the book out and report problems',
    usage: 'postext check <input…> [--strict] [--fail-on LIST]',
    description: 'Reports Markdown issues, unknown resources and directives, boxes the layout had to force, missing fonts and, for print, the preflight. Exit code 3 when an error is found (any warning with --strict; the problems --fail-on names with it).',
    options: [
      { name: 'strict', kind: 'boolean', help: 'Fail on warnings too' },
      FAIL_OPTIONS[1]!,
      { name: 'preflight', kind: 'boolean', help: 'Run the print preflight even when the book is not set up for print' },
      { name: 'all-variants', kind: 'boolean', help: 'Also read the text as every variant of conditions.variants and report each one\'s condition warnings' },
    ],
    examples: ['postext check book.postext', 'postext check chapters/ --json --strict', 'postext check book/ --fail-on syntaxError,unknownResourceId'],
    canvas: true,
    run: () => import('./commands/check/check'),
  },
  {
    name: 'fonts',
    summary: 'Fetch font families into the cache, for builds with --offline',
    usage: 'postext fonts <family…> | <book> [--weights LIST] [--cache-dir DIR]',
    description: 'Downloads from Google Fonts (or Fontsource, for the families it carries itself) every weight and style each family ships, or those --weights names, into the font cache. Given a book, it fetches the faces the book asks for. A container image or a CI cache made this way lays books out with --offline.',
    options: [
      { name: 'weights', kind: 'string', arg: 'LIST', help: 'Only these weights, e.g. "400,700"' },
      { name: 'cache-dir', kind: 'string', arg: 'DIR', help: 'Where downloaded fonts are kept (default: ~/.cache/postext, or POSTEXT_CACHE_DIR)' },
    ],
    examples: ['postext fonts "EB Garamond" "Source Sans 3"', 'postext fonts book/ --cache-dir .postext-cache'],
    run: () => import('./commands/fonts'),
  },
  {
    name: 'diff',
    summary: 'Compare two builds of a book page by page (changed, moved, added, removed)',
    usage: 'postext diff <base> <head> [--images DIR] [--summary FILE] [--comment HOST] [--fail-on-change]',
    description: 'Lays out both books (two .postext files, folders or commits checked out side by side) and matches their pages: a page set exactly as before is unchanged; between two such pages, one whose lines read the same but stand elsewhere has moved, one whose lines changed has changed, and the rest were added or removed. --images paints each changed page at 72 dpi as before | after | after with what changed in red, for a pull request; --summary writes the summary table in Markdown; --comment posts it on the GitLab merge request, Bitbucket or Azure DevOps pull request the job runs for, as one note that later runs edit. --json carries every change with its page labels and digests.',
    options: [
      { name: 'images', kind: 'string', arg: 'DIR', help: 'Paint the changed pages here, side by side' },
      { name: 'max-images', kind: 'number', arg: 'N', help: 'Paint at most this many changed pages (default 40)' },
      { name: 'summary', kind: 'string', arg: 'FILE', help: 'Write the summary as Markdown (a pull request comment, a job summary)' },
      { name: 'image-url', kind: 'string', arg: 'URL', help: 'With --summary: where the images will be served, to show them in the table' },
      { name: 'title', kind: 'string', arg: 'TEXT', help: 'With --summary: the heading (default "Page changes")' },
      { name: 'comment', kind: 'string', arg: 'gitlab|bitbucket|azure', help: 'In a merge or pull request pipeline: post the summary as a note, edited by later runs (token in POSTEXT_GITLAB_TOKEN, POSTEXT_BITBUCKET_TOKEN or SYSTEM_ACCESSTOKEN)' },
      { name: 'artifacts-url', kind: 'string', arg: 'URL', help: 'With --comment: a link to the changed pages, added under the summary' },
      { name: 'fail-on-change', kind: 'boolean', help: 'Exit with code 3 when any page changed' },
      ...VARIANTS_PICK.map((o) => ({ ...o, help: o.name === 'all-variants' ? 'Compare every variant both books declare, each laid out from the base and from the head' : 'Compare these variants, comma separated' })),
      ...IMAGE_OPTIONS.map((o) => (o.name === 'dpi' ? { ...o, help: 'Resolution of the images (default 72)' } : o)),
    ],
    examples: ['postext diff base.postext head.postext', 'postext diff base/ book/ --images out/diff --summary out/diff.md --json', 'postext diff base/ book/ --all-variants --summary out/diff.md', 'postext diff base/ book/ --images diff/pages --image-url "$CI_JOB_URL/artifacts/raw/diff/pages" --comment gitlab'],
    canvas: true,
    run: () => import('./commands/diff'),
  },
  {
    name: 'build',
    summary: 'Lay out once and write several outputs; --watch rebuilds on change',
    usage: 'postext build <input…> [--pdf F] [--html F] [--epub F] [--images DIR] [--docx F] [--idml F] [--jats F] [--bits F] [--watch]',
    options: [
      { name: 'pdf', kind: 'string', arg: 'FILE', help: 'Write the PDF here' },
      { name: 'html', kind: 'string', arg: 'PATH', help: 'Write the HTML here (.html file or folder)' },
      { name: 'epub', kind: 'string', arg: 'FILE', help: 'Write the EPUB here' },
      { name: 'images', kind: 'string', arg: 'DIR', help: 'Write page images here' },
      { name: 'docx', kind: 'string', arg: 'FILE', help: 'Write the Word file here' },
      { name: 'docx-variant', kind: 'string', arg: 'semantic|formatted|facsimile', help: 'With --docx: content only (semantic), the book\'s design (formatted, the default) or the laid-out pages in text boxes (facsimile)' },
      { name: 'docx-fonts', kind: 'boolean', help: 'With --docx: embed the book\'s faces (default on; the semantic file embeds none)' },
      { name: 'idml', kind: 'string', arg: 'FILE', help: 'Write the InDesign package (IDML) here' },
      { name: 'idml-images', kind: 'string', arg: 'embed|link', help: 'With --idml: pictures inside the file (embed, default) or beside it in Links/ (link)' },
      { name: 'idml-lines', kind: 'string', arg: 'keep|reflow', help: 'With --idml: lines as Postext broke them (keep, default) or left to InDesign\'s composer (reflow)' },
      { name: 'idml-text', kind: 'string', arg: 'thread|frames', help: 'With --idml: running text threaded through a frame per column (thread, default) or a frame per block (frames)' },
      { name: 'idml-spreads', kind: 'string', arg: 'facing|single', help: 'With --idml: facing spreads or one page to a spread, whatever the margins say' },
      { name: 'idml-fonts', kind: 'boolean', help: 'With --idml: write the font files beside the package, in Document fonts/' },
      { name: 'idml-conditions', kind: 'string', arg: 'all|active', help: 'With --idml: every version\'s text as InDesign conditional text (all, default; the book is laid out once more for it) or the active version only (active)' },
      { name: 'jats', kind: 'string', arg: 'FILE', help: 'Write the article as JATS XML here (a .zip with --jats-package)' },
      { name: 'jats-tag-set', kind: 'string', arg: 'publishing|archiving|authoring', help: 'With --jats: the tag set (default publishing)' },
      { name: 'jats-version', kind: 'string', arg: '1.4|1.3', help: 'With --jats: the JATS version (default 1.4)' },
      { name: 'jats-profile', kind: 'string', arg: 'none|pmc|scielo', help: 'With --jats: also check PubMed Central\'s or SciELO\'s rules' },
      { name: 'jats-math', kind: 'string', arg: 'mathml+tex|mathml|tex', help: 'With --jats: formulas as MathML and TeX (default), or one of them' },
      { name: 'jats-references', kind: 'string', arg: 'both|element|mixed', help: 'With --jats: references structured, as printed, or both (default)' },
      { name: 'jats-figures', kind: 'string', arg: 'original|png|tiff', help: 'With --jats: figure files as kept (default) or drawn as PNG or TIFF' },
      { name: 'jats-package', kind: 'string', arg: 'zip|pmc|meca', help: 'With --jats: pack the XML, its figures and the --pdf into a zip, PMC or MECA package' },
      { name: 'bits', kind: 'string', arg: 'FILE', help: 'Write the book as BITS XML here (a .zip with --bits-package zip)' },
      { name: 'brf', kind: 'string', arg: 'FILE', help: 'Write the book in braille here, as BRF (a .pef file: PEF)' },
      { name: 'braille-code', kind: 'string', arg: 'auto|ueb|es|fr', help: 'With --brf: the literary code (default auto)' },
      { name: 'braille-grade', kind: 'string', arg: '1|2', help: 'With --brf: uncontracted (1) or contracted (2, UEB only)' },
      { name: 'braille-cells', kind: 'number', arg: 'N', help: 'With --brf: cells per line (default 40)' },
      { name: 'braille-lines', kind: 'number', arg: 'N', help: 'With --brf: lines per page (default 25)' },
      { name: 'braille-math', kind: 'string', arg: 'nemeth|latex', help: 'With --brf: formulas in the Nemeth Code or as their TeX' },
      { name: 'bits-version', kind: 'string', arg: '2.2|2.1', help: 'With --bits: the BITS version (default 2.2)' },
      { name: 'bits-math', kind: 'string', arg: 'mathml+tex|mathml|tex', help: 'With --bits: formulas as MathML and TeX (default), or one of them' },
      { name: 'bits-references', kind: 'string', arg: 'both|element|mixed', help: 'With --bits: references structured, as printed, or both (default)' },
      { name: 'bits-figures', kind: 'string', arg: 'original|png|tiff', help: 'With --bits: figure files as kept (default) or drawn as PNG or TIFF' },
      { name: 'bits-package', kind: 'string', arg: 'zip', help: 'With --bits: pack the XML, its figures and the --pdf into a zip' },
      { name: 'pages', short: 'p', kind: 'string', arg: 'LIST', help: `With --images: ${PAGES_HELP}` },
      { name: 'pattern', kind: 'string', arg: 'NAME', help: 'With --images: file name pattern (default "page-{n:03}")' },
      { name: 'jobs', short: 'j', kind: 'number', arg: 'N', help: 'With --images: images encoded at once; with --all-variants: variants built at once, each on a thread of its own (default 1)' },
      { name: 'watch', short: 'w', kind: 'boolean', help: 'Stay running and rebuild when the sources change' },
      ...VARIANTS_OPTIONS,
      ...PDF_OPTIONS,
      ...HTML_OPTIONS,
      ...EPUB_OPTIONS,
      ...EXERCISE_KEY_OPTIONS,
      ...IMAGE_OPTIONS,
      ...FAIL_OPTIONS,
    ],
    examples: ['postext build book/ --pdf out/book.pdf --html out/book.html --images out/pages', 'postext build chapters/ --pdf book.pdf --watch', 'postext build book/ --pdf book.pdf --docx book.docx --docx-variant semantic', 'postext build article/ --pdf article.pdf --jats out/article.zip --jats-package pmc --jats-profile pmc', 'postext build book/ --pdf book.pdf --bits out/book.zip --bits-package zip', 'postext build book/ --pdf book.pdf --brf book.brf --braille-grade 2', 'postext build book/ --pdf out/{variant}/book.pdf --epub out/{variant}/book.epub --all-variants'],
    canvas: true,
    run: () => import('./commands/build'),
  },
];

/** Commands that read a book (and take BOOK_OPTIONS). */
export const BOOK_COMMANDS = new Set(['pdf', 'html', 'epub', 'image', 'images', 'diagram', 'docx', 'idml', 'jats', 'bits', 'brf', 'cover', 'pack', 'design', 'config', 'info', 'check', 'diff', 'fonts', 'build']);

export function findCommand(name: string): CommandSpec | undefined {
  return COMMANDS.find((c) => c.name === name);
}

export function commandOptions(spec: CommandSpec): OptionSpec[] {
  const own = new Set(spec.options.map((o) => o.name));
  const book = BOOK_COMMANDS.has(spec.name) ? BOOK_OPTIONS.filter((o) => !own.has(o.name)) : [];
  return [...spec.options, ...book, ...GLOBAL_OPTIONS];
}
