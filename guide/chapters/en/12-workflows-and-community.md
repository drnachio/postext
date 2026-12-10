# Professional workflows, automation, and community {#tools lead="The Sandbox is only one door into Postext. Around the core engine sit an open archive format, a fast command-line binary, round-trip bridges to Word and InDesign, AI agent tooling, and an open MIT community." summary=".postext bundle, CLI, Word and InDesign exchange, WebMCP, postext-port, and roadmap"}

:index{term="WebMCP"}When a publishing house or technical team adopts Postext in production, it has to slot naturally into real daily habits: Git version control, authors submitting Word drafts, designers polishing finishes in InDesign, CI pipelines building fresh PDFs on every commit, and AI assistants capable of migrating entire backlists without breaking typographic rules.

## An entire book in a single archive: `.postext`

At the heart of the ecosystem sits the **`.postext` bundle**:index{term="bundle format (.postext)"}, whose anatomy and connections are mapped in :ref{id="bundle-ecosystem"}. Under the hood it is a transparent, inspectable ZIP archive organised into four clean layers:

- **`preset.json`:** the manifest holding metadata, shared design config, per-locale layers, structured tables, and ordered lists of chapters, resources, and fonts.
- **Locale chapters (`chapters/<locale>/`):** plain-text Markdown files that review cleanly with `git diff` and support parallel editing across teams.
- **`resources/`:** SVG diagrams, photographs, video posters, and vector PDF print masters shared across every language edition.
- **Fonts and cover copy (`fonts/` and `cover.md`):** embedded typefaces (`.woff2`, `.ttf`, or `.otf`) plus back-cover and spine copy powering both press covers and Folio 3D across every binding option.

The exact same `.postext` file opens directly in the web Sandbox, builds from the terminal, loads programmatically via `openBundle()`, and travels over email or Git with zero missing links or fonts.

## The command line (`postext`) and watch mode

:index{term="command line (postext)"}For build automation or authoring inside your preferred editor (VS Code, Neovim, Cursor, or Antigravity), Postext ships a **self-contained cross-platform CLI binary** (`postext`, also runnable via `npx postext-cli`). It requires no headless browser: it runs the full engine natively and writes images, PDF/X, EPUB 3, HTML, DOCX, or IDML in seconds.

:index{term="watch mode (--watch)"}:ref{id="cli-commands"} lists the core subcommands. Standing out for daily authoring is **`--watch`**: it keeps the engine and loaded fonts hot in memory and, every time you save a chapter or regenerate `preset.json`, rebuilds the book in under a second, refreshing the page JPEGs you are inspecting alongside all `check` diagnostics so you iterate smoothly without switching windows or losing your scroll position.

:::callout{type="syntax" title="Fast terminal workflow"}
```bash
# 1. Audit warnings across the entire book
postext check my-book/ --locale en

# 2. Typeset live (pages 6 to 9)
postext build my-book/ --pages 6-9 \
  --images /tmp/p --watch

# 3. Export press PDF/X and reflowable EPUB
postext pdf my-book/ --pdfx -o press.pdf
postext epub my-book/ --reflow -o bk.epub
```
:::

## Round-trip bridges with Word (`.docx`) and InDesign (`.idml`)

No publisher migrates a production line overnight. Postext therefore speaks bidirectionally with the two dominant formats across editorial teams:

- :index{term="Word (.docx)"}**Microsoft Word (`.docx`):** imports manuscripts while preserving headings, emphasis, footnotes, lists, images, and tables without losing semantic structure. In reverse, `postext docx` exports a cleanly styled Word document so copyeditors can work with Track Changes and fold edits smoothly back into Markdown.
- :index{term="InDesign (.idml)"}**Adobe InDesign (`.idml`):** `postext idml` writes the complete publication with master spreads, baseline grids, paragraph and character styles, threaded frames, artwork, and fonts—letting you lock Postext's exact line breaks (`--lines keep`) or hand reflow to InDesign's composer (`--lines reflow`). Going the other way, `postext import-idml` audits an InDesign package and outputs a faithful inventory of styles, stories, spot inks, and assets to guide a clean port into Postext without dragging legacy manual boxes along.

That two-way bridge avoids an all-or-nothing choice: teams can draft and edit in Markdown or Word, automate typesetting with Postext, and open `.idml` in a studio only when a client requests bespoke hand-finishing.

## AI agents: WebMCP and the `postext-port` skill

:index{term="postext-port skill"}Postext was designed from the ground up to collaborate cleanly with AI agents along two complementary paths:

1. **WebMCP inside the Sandbox:** when opened in a WebMCP-capable browser, the Sandbox exposes structured tools allowing an assistant to inspect chapters, resolve Check warnings, tune design parameters, or verify composed pages live—always backed by full undo history and confirmation before destructive edits.
2. **The `postext-port` skill:** an open kit of guides, scripts, and automatic checkers (`lint_project.py`, `composed_check.py`, `port_audit.py`) teaching any coding agent to port a PDF, Word file, or InDesign package into a clean Postext project while visually checking every rendered page against the source and verifying zero prose leaked into configuration. :ref{id="skill-tutorial"} shows this workflow porting a real book.

## Roadmap, values, and open MIT licence

Postext evolves across four broad phases summarised in :ref{id="development-phases"}. The core layout engine, enriched Markdown, five-script multilingual support, composed pages, comics, music, exercises, PDF/X prepress, and Folio 3D are already shipping in production. Upcoming milestones—synchronised margin notes, double-sided figure wrapping, and real-time collaboration—are designed and discussed openly at **github.com/drnachio/postext**.

Three guiding values steer every decision: **fidelity to editorial craft** over quick shortcuts, **long-term readability of format and code** so books remain openable decades from now, and **unconditional openness under the MIT licence**, welcoming personal projects, commercial houses, and educational platforms alike. To contribute, open an issue with a tricky typographic case, share a reusable design, or refine this very guide.

## Your quick-start checklist for a first book today

Ready to move from reading to publishing in under ten minutes? Follow this proven five-step sequence:

1. **Launch the Sandbox at postext.dev** and start a blank book—or edit a copy of this guide fearlessly (you can restore the original anytime).
2. **Pick a starting theme** (*Novel*, *Manual*, or *Magazine*) and set three core constants: page trim, column count, and a restrained two- or three-colour palette.
3. **Draft or import your first chapter** in enriched Markdown (or drop in an existing `.docx`) using clean heading levels, a `:ref`-cited figure, and a `:::callout` box.
4. **Proof the whole book in Canvas and Folio 3D:** inspect every facing spread, clear every notice in the **Check** panel down to zero, and verify WCAG contrast and photo DPI.
5. **Export and archive your `.postext`:** download your press PDF, EPUB 3, and open `.postext` bundle to commit in Git or share with colleagues.

## Where community contributions create the most impact

Postext thrives on diverse skills, and you never need to write code to make a meaningful difference:

- **Typographers and book designers:** sharing regional house rules, testing real-world books, contributing series presets, and refining page and table balance.
- **Editors and educators:** documenting practical needs for textbooks, comics, musical methods, and SCORM courses, or reviewing UI and guide translations.
- **Developers:** tackling issues labelled `good first issue`, strengthening Word and InDesign bridges, adding visual regression tests, or building web integrations.

Every contribution matters because editorial quality lives in concrete edge cases: one punctuation mark, one new script, or one demanding imprint invariably reveals improvements that elevate thousands of books. Even sharing a tiny minimal snippet reproducing an edge case strengthens the visual test suite for everyone. Whether you polish a hyphenation rule, test an Arabic spread, or contribute a single cookbook recipe, every pull request compounds directly into a sharper engine for all authors and publishers.

:::callout{type="concept" title="A format built to endure for decades"}
A Postext book is human-readable plain text, open JSON, and standard images inside an unencrypted ZIP with zero proprietary lock-in. Whatever happens to software twenty years from now, your books remain yours—openable, readable, diffable in Git, and re-typesettable without asking permission.
:::

## Official resources to keep exploring

- **Documentation and cookbook:** **postext.dev/docs** hosts the complete configuration reference, composed-page guides, CJK/Arabic specs, integration docs, and copy-paste recipes for real projects.
- **Repository and releases:** **github.com/drnachio/postext** publishes the MIT source code, standalone CLI binaries, release notes, and community forums.
- **Sample presets:** inside the Sandbox **Books** panel, open classic novels, scientific manuals, magazines, comics, and Arabic, Chinese, and Japanese editions to inspect real configurations and reuse any pattern.
- **Migration guides:** both `postext import-idml` and the `postext-port` skill include step-by-step annotated walkthroughs for moving existing catalogues without losing editorial identity.
- **Automated CI recipes:** ready-to-copy GitHub Actions workflows build press PDFs, fixed and reflowable EPUBs, and visual spread diffs on every pull request so editorial teams review rendered pages right beside their prose changes.

You now hold every piece needed to author, design, audit, and publish a book with genuine typographic craft. Open the Sandbox, import a draft, or start a blank chapter and watch the engine set your first complete spread in milliseconds.

And if you want to take the next step—embedding live pages, annotations, or direct editing inside your own web product or server pipeline—Part V walks through the entire integration API, `postext-viewer`, UTF-16 geometry, revision-safe anchors, and production deployment with clear performance, memory, and security budgets tested against real multi-hundred-page books.
