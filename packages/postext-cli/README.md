# postext-cli

**The [postext](https://postext.dev/) command line.**

`postext` turns a book written in Markdown into a PDF, HTML, an EPUB, page images or a Word file, from a terminal, a script or an agent. It is one self-contained executable per system: the Bun runtime, the postext engine, the PDF, EPUB, HTML and Word writers, the page painter (Skia), HarfBuzz, the default fonts (EB Garamond, Open Sans) and the ICC print profiles are all inside it. There is nothing to install.

## Get it

Every postext release attaches the executables to its [GitHub Release](https://github.com/drnachio/postext/releases/latest), with `SHA256SUMS` and [`readme.txt`](bin/readme.txt):

| File | System |
|---|---|
| `postext-macos-arm64` | macOS, Apple silicon |
| `postext-macos-x64` | macOS, Intel |
| `postext-linux-x64` | Linux x86-64 (glibc) |
| `postext-linux-arm64` | Linux ARM64 (glibc) |
| `postext-linux-x64-musl` | Linux x86-64, musl (Alpine: `apk add libstdc++ libgcc`) |
| `postext-windows-x64.exe` | Windows x64 |

```bash
curl -fL -o postext https://github.com/drnachio/postext/releases/latest/download/postext-linux-x64
chmod +x postext
./postext
```

With Node.js, `npx postext-cli` downloads the executable of your system from npm and runs it.

## Use

```bash
postext                                        # help
postext help pdf                               # options of a command
postext pdf book.postext -o book.pdf
postext pdf book/ --pdfx x4 --profile fogra51  # print-ready PDF/X-4
postext html book.postext -o book.html         # one self-contained page
postext epub book.postext --layout reflowable
postext image book.postext --page 12 -o p12.png
postext images book.postext --pages 1-10 -o pages/ --dpi 100 -f webp
postext docx book.postext -o book.docx
postext import-docx manuscript.docx -o manuscript/
postext idml book.postext -o out/book.idml --fonts  # InDesign package, fonts beside it
postext import-idml book.idml -o book/ --report     # an InDesign document (IDML) as a new book
postext import-idml package.zip -o book.postext     # a zipped InDesign package, with its fonts and pictures
postext pack book/ -o book.postext
postext unpack book.postext -o book/
postext join book.postext part.postext --dry-run   # chapters made apart, joined at their numbers
postext design book.postext -o house.postext      # the book's design, no chapters
postext pdf other/ --design house.postext         # another book in that design
postext info book.postext --pages
postext check book.postext --json
postext diagram book/ --id fig:login -o login.svg --json   # one diagram, cropped, with its check
postext build book/ --pdf out/book.pdf --html out/book.html --watch
```

A book is any of:

- a `.postext` bundle, the file the [Sandbox](https://postext.dev/en/sandbox) exports and opens;
- an unpacked book folder, with its `preset.json`, chapters, resources and fonts;
- loose Markdown files, one chapter each, in the order given (a folder: its `.md` files by name), with an optional `--config` JSON, a `--resources` folder of pictures (each named by its file name, or described in a `resources.json`) and a `--fonts` folder. GitHub-flavoured Markdown is read as written (pipe tables, images on their own line, `---`, reference links, autolinks); the pictures its images name are taken from their paths, relative to the Markdown file. `--markdown none` keeps the reading of books made before 1.119.

`postext idml` writes the laid-out pages as an InDesign Markup package with the [`postext-idml`](https://www.npmjs.com/package/postext-idml) package: `--images embed|link` keeps the pictures inside the file or puts them beside it in `Links/` (a picture imported from a TIFF or Photoshop file goes in as that original, as the PDF prints it), `--lines keep|reflow` ends every line where Postext ended it (`keep`, the default) or leaves the paragraphs to InDesign's composer, and `--fonts` writes the font files of the faces used beside the package, in `Document fonts/` (`-o` has to name a file; a family the book may not redistribute is left out, with a warning). `postext build --idml FILE` writes the same package beside the other outputs, with `--idml-images`, `--idml-lines` and `--idml-fonts`.

`postext import-idml` reads an InDesign Markup package (an `.indd` is not read: save it as InDesign Markup first) and writes a new book, a folder or a `.postext`, as composed pages that follow the document or as a flowing book (`--layout auto|pages|flow`). A book exported from Postext comes back with the same lines; a document made in InDesign is read with losses, which the summary counts and `--report` lists. The file may also be a zipped InDesign package (the folder File › Package makes, zipped, with Include IDML ticked): its IDML is imported with the pictures of its `Links/` and the font files of its `Document fonts/`, which the book carries (`--document PATH` names the IDML when the zip holds several; an `.indd` alone is refused). Linked pictures are read from `--links` first, then from the package, then from beside the file and its `Links/`; with a package, a face found in `--font-dir` is carried instead of the package's.

When checking loose Markdown, `--config` is checked for unknown keys before the temporary bundle removes defaults. For example, `bodyText.fontSzie` produces one `unknownConfigKey` warning suggesting `fontSize`. Use `--strict` to fail on warnings or `--fail-on unknownConfigKey` to fail on that kind. A failing check exits with code 3.

`--set path=value` changes one setting without editing the book (`--set page.dpi=150`, `--set bodyText.fontFamily=Lora`), and `--chapters 2-4` lays out part of it.

### Fonts

A family the book does not carry is looked up in the `--font-dir` folders, then, with `--system-fonts`, in the font folders of the user and the system (on Windows `%LOCALAPPDATA%\Microsoft\Windows\Fonts`, where right-click › Install puts a font, and `C:\Windows\Fonts`), then among the faces compiled in (EB Garamond, Open Sans), then in the cache, then downloaded once from Google Fonts (from Fontsource when Google Fonts does not have it) into `~/.cache/postext` (`%LOCALAPPDATA%\postext\cache` on Windows; `POSTEXT_CACHE_DIR` or `--cache-dir` moves it). `--offline` never downloads. A weight or a slant a family does not ship is set in its nearest face as it is, in the page images as in the PDF. A family found nowhere is set in EB Garamond, with a warning, so the layout and the PDF still agree. `--preset article` (also `whitepaper`, `paper`, `rfc`, `spec`) starts a one-chapter document from a built-in preset under its own settings: the title as running head, flush paragraphs, floating figures.

### Scripts and agents

- `--json` prints one JSON object on stdout: the outputs written, the page count, every warning (with the chapter file and line, and the page), and the time each step took. Messages go to stderr.
- Exit codes: `0` done, `1` failed, `2` wrong usage, `3` `check` found errors (or any warning with `--strict`), or `diagram` met a diagram that does not draw (or a problem `--fail-on` names).
- `postext diagram` draws one diagram written as code (a `.mmd`, `.dot`, `.d2` or `.puml` file, stdin, `chapter.md#fig:id`, or `book --id`) in the book's design at the width of its column, cropped, as SVG, PDF, PNG, WebP or JPEG, without laying the book out; `--json` adds a `diagrams` entry per diagram (scale, printed size, smallest stroke and word, alt text, nodes, warnings) whose JSON Schema is at https://postext.dev/schemas/postext-diagram.schema.json. `--all -o folder/` writes every diagram of a book, `--watch` draws again on every save.
- `postext config --json-schema` prints the JSON Schema of the configuration (served at https://postext.dev/schemas/postext-config.schema.json, for a config file's `"$schema"`), and `postext config --effective [book]` the configuration a book comes to with every default filled in; `--section diagrams` keeps one section, `-o` writes a file.
- `-o -` writes a single output to stdout (`postext image book.postext -p 1 -o - | …`).
- `postext build` lays the book out once for several outputs, and `--watch` keeps the engine and the fonts loaded: a change is laid out again in a fraction of a second.

## Develop

```bash
pnpm --filter postext-cli start pdf book.postext      # run from the sources
pnpm --filter postext-cli test                        # bun test (units and end to end)
pnpm --filter postext-cli build:bin                   # every executable into bin/
pnpm --filter postext-cli build:bin --current         # this machine's only
sh scripts/smoke.sh bin/postext-macos-arm64           # smoke test an executable
```

`scripts/build-bin.ts` cross-compiles every target from one machine: it fetches Skia's native addon for each platform from npm and embeds it. The release workflow builds them, runs `scripts/smoke.sh` on Linux (glibc and Alpine), macOS and Windows runners, attaches them to the GitHub Release and publishes the npm packages (`scripts/npm-publish.mjs`).

## License

MIT. The embedded EB Garamond and Open Sans are under the SIL Open Font License ([`fonts/`](fonts/)).
