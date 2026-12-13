# The Postext Cookbook: contributor guide

The Cookbook (*Recetario* in Spanish) is the gallery of complete Postext examples at
[postext.dev/en/cookbook](https://postext.dev/en/cookbook). Each entry is a **recipe**: a real
publication set with Postext, with its pages, the code to copy, a CodePen, a `.html` download,
often a PDF, and a short write-up that explains the method and the pitfalls.

This guide is for the people and AI agents who write recipes. The lint and the capture
enforce most of its rules. When a rule here and a tool disagree, the tool is right and this
guide needs a fix.

**Contents:** 1 What a recipe is · 2 Folder anatomy · 3 Commands · 4 `recipe.json` ·
5 The pen · 6 The design bar · 7 Never the default skin · 8 Content and licences ·
9 The write-up · 10 Registries · 11 Capture and checks · 12 Review · 13 For AI agents

---

## 1. What a recipe is

- **A publication.** A recipe sets real pages: a magazine opener, a textbook
  page with margin notes, a poem sequence, a print-ready PDF. The pages are judged before
  anyone reads the code.
- **One subject.** It teaches one to three features (`features.primary`) and
  answers at least one reader question (`answers`). Everything else on the page stays quiet
  and correct.
- **Runs on its own.** The composed `script.js` runs in CodePen, in a downloaded `.html`
  file or pasted into any `<script type="module">`, with no build step.
- **Honest about gaps.** When Postext cannot do something (pipe tables, Markdown `![]()`
  images, raw HTML), the recipe shows the workaround and says so; it never fakes the
  feature.
- **Permanent.** A recipe has a catalogue number (Nº) that is never reused and an English
  slug that never changes (renames go through `formerSlugs`).
- **Bilingual where it can be.** Samples come in English and, most of them, Spanish; their
  write-ups are required. The site is also in Catalan, French, German, Italian, Brazilian
  Portuguese, Simplified Chinese, Japanese and Arabic: `ca.mdx`, `fr.mdx`, `de.mdx`, `it.mdx`, `pt.mdx`,
  `zh.mdx`, `ja.mdx` and `ar.mdx` translate the Spanish and English write-ups, and their pages show the
  Spanish (Catalan), the English (French, German, Italian, Portuguese) or the
  first (Chinese, Japanese, Arabic) sample. A Chinese,
  Japanese or Arabic book is written in its own language in both samples (§6).

A recipe is **not** a feature demo on placeholder text, a page in the engine's default look,
or a copy of a third-party publication.

**Chapters.** Every recipe belongs to exactly one chapter, the one of *what it teaches*
(`cookbook/_registry/taxonomy.json`). Genre is a separate facet: a magazine *opener* belongs
in Headings; a whole magazine *issue* belongs in Complete publications.

| Part | Nº | Chapter id | English | Spanish |
|---|---|---|---|---|
| I · The page | 1 | `page` | Page & grid | Página y retícula |
| | 2 | `type` | Type & text | Texto y tipografía |
| | 3 | `headings` | Headings & openers | Títulos y aperturas |
| II · The book | 4 | `running-heads` | Running heads & folios | Cabeceras y folios |
| | 5 | `structure` | Book structure | Estructura del libro |
| | 6 | `boxes` | Boxes & notes | Recuadros y notas |
| | 7 | `figures` | Figures & images | Figuras e imágenes |
| | 8 | `tables` | Tables | Tablas |
| III · In practice | 9 | `publications` | Complete publications | Publicaciones completas |
| | 10 | `output` | Output & integration | Salida e integración |
| | 11 | `comics` | Comics & manga | Cómic y manga |
| | 12 | `textbooks` | Textbooks | Libros de texto |
| IV · For developers | 13 | `cms` | CMS integration | Integración con CMS |

A recipe in `publications` composes at least eight features over at least four pages.
Chapter numbers are permanent and new chapters are appended, so `comics` (11) sits in part III
after `output`: it holds the recipes whose subject is a comic page or strip (`:::page`,
`:::strip`, lettering, balloons, reading direction); a magazine that merely prints a strip among
its articles stays in `publications`. Its features are in the `comics` group of
`features.json`, its questions are Q162–Q178 and its planned recipes are wave 11 of
`_roadmap.json` (Nº 144–155).
`textbooks` (12) follows it: the recipes whose subject is a textbook as a whole (a unit, a
spread, a reader, a workbook). A technique that only carries the `textbook` genre stays in the
chapter of what it teaches.
`cms` (13) opens part IV, *For developers*, in the guide's night: the developer recipes below.

### Developer recipes

The recipes of part IV (`cms`, #1767) are for the people who build editorial tools on
Postext: a content management system, a review tool, a proofreading service. Each one is a
short pen that shows one technique of the integration API (`createViewer` from
`https://esm.sh/postext-viewer`, `rangeRects` and `caretAt` from `https://esm.sh/postext` or
`/geometry`, `textAnchor`, `applyEdits` and the marks from `https://esm.sh/postext/annotate`),
with a write-up like any other. Their subject is the code, so some rules of a publication do
not hold, and the tools know which (`isDeveloperRecipe` in `lib/cookbook/types.ts`):

- **No Sandbox.** The capture writes no `.postext` bundle (so no C33), `pnpm cookbook sandbox`
  and `--sandbox-only` pass them by, and the recipe page shows no Open in Sandbox button:
  CodePen leads. `capture.sandbox` and `folio` are refused.
- **The card is the pen.** `capture.card` is `"screenshot"` with a `selector` (the element
  that holds the viewer or the pen's own view), as the Folio recipes do: the card shows the
  tool, with real pages in it.
- **The pages are still pages.** A developer pen lays out a real document (no placeholder
  text, §8 and §9), in a design of its own (§7), and the capture still records the documents
  it builds and publishes their pages, so every check of §11 on the pages holds (fonts, C12,
  C36, ragged lines). The design bar (§6) asks less: the pages are a quiet, correct sample
  (a book page, an article), not the hero of the recipe; the card and the pictures of the
  running pen judge the tool around them.
- **Pictures of the pen at work.** The marks, the selection, the toolbar and the popover live
  outside the pages, so a light table of bare pages would not show what the recipe builds.
  `capture.shots` lists the states to photograph instead: `[{}, { "state": "select" }]` takes
  the pen as it opens, then runs the state `select` the pen hands over with
  `kitShots({ select: () => { … } })` (the `shots` kit block; a state may be `async`), waits
  for the viewer to settle and photographs it again. Each entry may name its own `selector`
  (default `capture.selector`). The capture writes `s01.webp`, `s01.s.webp` (thumbnail)… next
  to the pages, at DPR 2 and at most 1,600 px wide, and the recipe page shows them one at a
  time on the night desk in place of the light table. The write-up captions every picture in
  its frontmatter (`shots: ["…", "…"]`, one per entry, in every language) and drops
  `pageNotes`. A state is for the capture only: it calls the pen's own functions (`offer`,
  `pick`, `view.revealAnnotation`) as a reader would through the interface, and an app that
  copies the pen leaves the `kitShots` call out. Keep each picture's point in view: reveal
  the range before opening a card under it, and choose a state whose popover fits the
  viewport.
- **No `showPages` needed.** The `viewer` kit block is still listed (its `kitStatus` puts a
  line in the bar), but a pen that shows its pages through `postext-viewer` or its own canvas
  does not call `showPages`, and then need not import `renderPageToCanvas` for it.
- **A page editor's pen imports no engine.** `createPageEditor` (from
  `https://esm.sh/postext-viewer/editor`) loads the fonts, lays the document out on a worker
  and shows it, so its pen may have no import from `https://esm.sh/postext`. It sets
  `engine.worker: true`, and the capture records the document the editor laid out first.
  `applyEdit` comes from `https://esm.sh/postext-viewer/markdown`.
- **Levels.** 1: one viewer or one call over a built document; 2: events, marks, layers or
  anchors combined; 3: a viewer of the pen's own, edits carried through a revision, a model
  of the host's own kept beside the pages, or several writing modes.

`postext-viewer` is versioned on its own, like `postext-folio`: the capture pins
`packages/postext-viewer`'s version over the pinned engine. Until it is on npm a developer
recipe is a preview draft (§3) in `cookbook/_pending/`.

## 2. Folder anatomy

```
cookbook/
├── README.md                 this guide
├── recipe.schema.json        JSON Schema of recipe.json (pnpm cookbook schema)
├── _roadmap.json             the planned line-up: Nº, chapter, order and coverage of each
│                             planned recipe (read by `new` and `coverage`)
├── _registry/*.json          bilingual vocabularies: taxonomy, features, apis, config,
│                             questions, gaps, warnings, gotchas, collections (§10)
├── _kit/*.js                 helpers every pen shares, inlined by composition (§5.4)
├── _template/                what `pnpm cookbook new` copies
└── <slug>/                   one folder per recipe; the folder name is the slug
    ├── recipe.json           metadata (§4)
    ├── en.mdx  es.mdx        the write-ups (§9); both are required
    ├── ca.mdx  fr.mdx  de.mdx  it.mdx  pt.mdx  zh.mdx  ar.mdx  ja.mdx  their Catalan, French, German, Italian, Portuguese, Chinese, Arabic and Japanese translations (the lint asks for them)
    ├── script.js             the pen, with markers (§5)
    ├── content.en.md         the sample document, one file per sample language
    ├── [content.es.md]
    ├── [content.<slot>.<lang>.md]   named slots, e.g. the chapters of a book
    ├── [index.html] [style.css]     only for recipes with live controls
    ├── [pen.json]            extra CodePen tags or scripts (never fonts)
    └── [assets/]             pictures the pen fetches; file names are immutable

apps/web/public/cookbook/<slug>/     GENERATED by `pnpm cookbook capture`, committed
├── capture.json                     what the capture measured and verified
└── <lang>/p01.webp p01.s.webp …     pages (1000 px and 240 px wide)
    card.webp card.480.webp og.jpg   gallery card and social image
    [<slug>.pdf]                     when downloads.pdf is set
    <slug>.postext                   the document, for Open in Sandbox
```

Slugs are English kebab-case outcome phrases of two to five words, 3–48 characters, with no
number, level or version in them: `magazine-photo-opener`, not `recipe-9` or `openers-v2`.

## 3. Commands

Run them from the repository root. They print one line per recipe and edition, then the
findings; they exit 0 when green, 1 on any failure, 2 on a usage error.

| Command | What it does |
|---|---|
| `pnpm cookbook new <slug> --chapter <id> [--from <slug>]` | Copies `_template/` (or another recipe) to `cookbook/<slug>/` as a **draft**: a planned slug keeps its Nº, chapter and order from `_roadmap.json`, any other takes the next free Nº and the last place in the chapter; today's dates, and the slug and Nº written into `script.js`. |
| `pnpm cookbook dev <slug> [--lang es] [--port 4400]` | Serves exactly the page the capture runs, and reloads it whenever you save a file of the recipe or the kit. Open it next to your editor. |
| `pnpm cookbook lint [slug…] [--engine local]` | The static checks: `recipe.json`, both write-ups, every composed edition of the pen, assets, credits. Run it until it is silent. With `--engine local`, a draft may pin the next release (see below). It fails every note about a pitfall the engine fixed at or before the recipe's pin (`gotchas.json` `fixedIn`): its id in `gotchas`, and each `workarounds` entry with the same `followup`. |
| `pnpm cookbook lint [slug…] --as-of x.y.z` | Judges those notes as if every recipe pinned at least that version: the list a clean-up works through before it bumps the pins. |
| `pnpm cookbook capture [slug…]` | Runs the pen in Chrome against the released engine, verifies it (§11) and writes the pages, card, social image, PDF and `capture.json`. With no slug: every recipe whose capture is missing or stale. |
| `pnpm cookbook capture <slug> --check` | Runs and verifies, writes nothing (a regression run). |
| `pnpm cookbook capture <slug> --preview-dir <dir>` | Also writes PNG copies of every page, the card and the social image, and the PDF the pen builds, to `<dir>/<slug>/<lang>/`, with the `capture.json` entry the edition would get and `vdt.txt`, the layout text its hash is taken of (every block and line with its box): `diff` the `vdt.txt` of two `--engine npm@x.y.z` runs to see which lines a release moved. |
| `pnpm cookbook dev <slug> --engine local`, `pnpm cookbook capture <slug> --engine local --preview-dir <dir>` | Run the pen on the workspace engine (`packages/postext/dist` and `packages/postext-pdf/dist`, and the `dist` of `postext-folio`, `postext-epub`, `postext-scorm` or `postext-viewer` when the pen imports it; run `npx tsc` in each first; MathJax is served as the one module `pnpm build` ships and HarfBuzz as the binary it copies, whichever of the two wrote `dist`; a worker recipe starts its layout worker on the same files) instead of the released one, to preview a recipe that needs an unreleased feature. The capture only checks: a published recipe is captured from npm once the engine is released. |
| `pnpm cookbook capture [slug…] --sandbox-only` | Writes only each edition's `<slug>.postext`, its `sandbox` entry in `capture.json` and the bundle's own findings there (`sandbox`, C33), running the pen on the engine version `capture.json` records. Pages, card, social image and PDF are left alone. With no slug: every captured recipe; with `--check`, nothing is written and the bundles are only verified. It is all a change of `folio` or `capture.sandbox` needs. |
| `pnpm cookbook capture [slug…] --verify` | For after a release: runs as a capture does and writes only the record that this release left the capture unchanged (`verified` in `capture.json`, §11), which the recipe page, its Markdown page and the gallery print as "tested with". A recipe whose files would change is listed as needing a recapture, with the reason (layout hash, pixels, PDF, bundle), and the command exits 1. The round after a release is `pnpm cookbook capture --all --verify`, a look at what it lists, and `pnpm cookbook capture <those>`. |
| `pnpm cookbook sandbox [slug…] [--lang en,es] [--strict]` | Lays out each captured edition's `<slug>.postext` the way the Sandbox does, on the working tree: its font loader (Fontsource's static cuts, by family name), its layout service and its worker, built with bun from `packages/postext-sandbox` (build the packages first: `pnpm turbo run build --filter=postext-sandbox...`). It compares what comes back with `capture.json` (§11): pages, lines and warnings. With no slug: every captured recipe. `--concurrency`, `--timeout <s>` (60 per edition) and `--report <out.json>` as for a capture. |
| `pnpm cookbook sandbox [slug…] --site https://postext.dev` | The same comparison on a deployed site: the Sandbox route a recipe page links to, one browser context per edition, the layout worker's documents read from the page. It also fails when the page fetched another edition's bundle. Page differences fail here (`--no-strict` makes them warnings). |
| `pnpm cookbook capture <slug> --stress 1.3 --check` | The stress test (C38, §11): each edition runs as written and once more with every text 30 % longer, and the second run reports what each page did. Implies `--check`. |
| `pnpm cookbook capture <slug> --stress 1.3 --stress-out <dir>` (or `bench … --stress-out <dir>`) | Also writes the stretched edition to `<dir>/<slug>/<lang>/`: every page as `p01.png`…, the Markdown it was laid out from (`<lang>.stretched.md`) and `stress.json` with the C38 findings. `--preview-dir` writes the pages as written. |
| `pnpm cookbook capture <slug> --check --compare [--max-diff 12] [--no-pixels] [--strict]` | Compares the layout and every published page with the approved capture of the same sources (C39, §11). |
| `pnpm cookbook bench [slug…] [--engine local] [--stress 1.3] [--no-pixels] [--hash-warn]` | The composed-page bench (§11): with no slug, every recipe whose Markdown declares composed pages, stale or not; each edition checked as a capture checks it, plus C37–C41, the stress test and the comparison with the approved pages. Writes nothing. |
| `pnpm cookbook capture --all --sheet <out.webp>` | A contact sheet of every card and first spread, for the design review. |
| `pnpm cookbook schema` | Regenerates `cookbook/recipe.schema.json` (editors use it through `$schema`). |
| `pnpm cookbook coverage` | Questions, features, warnings and gaps that no recipe covers yet, and the planned recipes that have no folder: the contributors' roadmap. |

A capture writes only the files that say something new (§11): a recipe whose layout did not
change keeps its folder byte for byte, also on a new release; pass `--force` to rewrite
everything anyway. `COOKBOOK_CAPTURE_DIR=<dir>` reads and writes captures in another folder (a
copy of `apps/web/public/cookbook`), to try a capture or a `--verify` round without touching
the committed files. `COOKBOOK_RECIPES_DIR=<dir>` reads the recipe folders from another
directory (the kit, the registries and the template still come from `cookbook/`): the bench's
fixture recipe lives in `apps/web/src/lib/cookbook/fixtures/recipes/`. Drafts show on the site in development
(`next dev`) or with `COOKBOOK_DRAFTS=1`; production lists published recipes only.

**Recipes for the next release.** A recipe that shows a feature not yet on npm is written as a
draft that pins the version the feature will ship in (`engine.postext` newer than
`packages/postext/package.json`, at most the next major). Such a *preview draft* passes
`pnpm cookbook lint <slug> --engine local`, and runs with `dev` and `capture`
`--engine local`; a capture from npm refuses it. It stays on its feature branch: the
repository tests take it only with `COOKBOOK_PREVIEW=1` (`COOKBOOK_PREVIEW=1 pnpm test` in
`apps/web`), and without it they fail its engine pin and ask for its capture, as plain
`pnpm cookbook lint` does. A draft in `develop` pins a released engine and has its capture, so
the recipe lands in a PR after the release: pin nothing new, run
`pnpm cookbook capture <slug>` and publish it. A preview draft written on `develop`, where
it would fail the tests, waits in `cookbook/_pending/<slug>/`, which the tools and the tests
skip; after the release, move it to `cookbook/<slug>/`, capture it and publish it.

## 4. `recipe.json`

The TypeScript source of truth is `RecipeMeta` in `apps/web/src/lib/cookbook/types.ts`;
`validate.ts` checks it. The fields you edit most:

| Field | Rule |
|---|---|
| `number` | Permanent Nº, assigned by `new`. Never change or reuse it. |
| `status` | `draft` → `published` (by the reviewer) → `retired` (needs `replacedBy`). |
| `chapter`, `order` | One chapter; sparse order inside it (10, 20, 30…). |
| `level` | 1 Basic, 2 Intermediate, 3 Advanced (rubric below). The lint warns when the code reads two levels away. |
| `genres` | 1–3 of `novel poetry textbook workbook manual paper report magazine newsletter catalogue photobook comic ephemera any`. |
| `outputs` | 1–4 of `canvas html pdf epub scorm bundle live`. `pdf` ⇔ the `pdf` kit block ⇔ an import from `https://esm.sh/postext-pdf` ⇔ `engine.postextPdf`; `epub` ⇔ an import from `https://esm.sh/postext-epub`; `scorm` ⇔ an import from `https://esm.sh/postext-scorm`. |
| `features` | `primary`: 1–3 features the recipe **teaches**; `also`: up to 17 others it uses. Ids from `_registry/features.json`. |
| `answers` | Question ids (`Q01`…`Q185`); `answers[0]` is the question the recipe page leads with. |
| `gaps` | Unsupported features the recipe works around (gives the Workaround badge). When the engine closes one (`fixedIn` in `gaps.json`) and the recipe pins that version or a later one, the id leaves the list: the lint fails it. |
| `gotchas`, `explainsWarnings` | Shared pitfalls and warning kinds shown under Pitfalls. |
| `related` | Up to four hand-picked sibling slugs; the rest are computed. |
| `workarounds` | Notes on code a reader would not expect: `{ followup?, issue?, package, note }`. With a `followup` (the engine follow-up, such as `EF-66`; `issue` adds a GitHub issue number), the note is a workaround: an engine bug the recipe routes around, deleted with its code when the fix is released; the lint reports it once a pitfall with that follow-up has `fixedIn` at or below the recipe's pin. Without a `followup` it is a design note: a setting the recipe keeps by choice, which stays as long as the code does. The page does not print these notes. |
| `engine` | `postext` minimum version (≤ the released one, or the next release in a preview draft, §3); `postextPdf` for PDF recipes; `math`, `worker` flags. |
| `kit` | Blocks to inline: always `core`, `fonts`, `viewer`; plus `pdf`, `images`, `cjk`, `arabic`, `cyrillic`, `book`, `comics` and `shots` when used (`book` or `cjk`, never both: each declares `showBook`). |
| `sample.locales` | Languages with a `content.<lang>.md`; `[0]` is the fallback edition. Usually `en` and `es`; any site locale may have an edition of its own (a comic re-lettered per language writes all six), and a page shows its own edition, else the Spanish one for Catalan, else `[0]`. A value that changes with the edition is written `t({ en: 'en', ja: 'ja', … })`; the lint reads `config.locale` written so for each edition. |
| `capture` | `hero` (a page, or a spread `[verso, recto]`; page 1 is a recto on its own), `card` (`spread`, `page`, `loupe`, `crop`, `screenshot`), `focus` for loupe and crop, `pages`, `expect` (what the recipe means to show: `pages`, `warnings`, `nearEmptyPages`, `console`, `defaultSkin`, `raggedLines`, the number of justified lines the edition may set ragged, check C34, 0 by default, and `systemFont`, the marks the pages take from a font of the system, check C36, `imageMb`, the megabytes of page images a book of paintings means to publish, and `cardKb`, the kilobytes of `card`, `card480` and `og` where they pass their aim, check C20), `doc`, the recorded build whose pages are published: `last` by default, `first` or an index from 0, or a list of them for a pen that builds several documents, such as two editions (Nº 079), and `sandbox`, which of the builds of such a list the Sandbox bundle is made from: `first` (the default), `last` or an index from 0 into the list (§11; the lint fails an index the list does not have, and the field without a list). The pages of a list are numbered on from one build to the next, each build's page 1 stands alone, and the checks and the detected features read the first build. Page numbers count from 1 at the document's first page, whatever its printed folio (`continuation.pageNumbering.startAt`) or its place in the book (`continuation.pageIndexOffset`). Versos and rectos follow the physical book page (`pageIndexOffset` + index + 1), not the folio: the capture checks that a spread's verso is an even book page. A spread is named in reading order, `[verso, recto]`, also in a book bound on the right, which the light table and the card lay out mirrored (`[3 \| 2]`). `shots`, for developer recipes only: the states the recipe page shows as pictures of the running pen (§1, Developer recipes). |
| `downloads.pdf` | Keep and serve the PDF the pen builds. |
| `folio` | How the Sandbox's Folio view shows the publication in 3D: `paper` (stock `type`, `grammage`, `texture`, `shade`, `showThrough`…), `binding` (`type`, `cover`, `coverMaterial`, `coverColor`), `surface` and `lighting`, as `PostextConfig.folio`, a colour written `#rrggbb` or as a ColorValue (`{ "hex": "#…", "model": "cmyk", "cmyk": {…} }`). Only the `.postext` bundle carries it (over the pen's own `config.folio`); it never changes the pages, so editing it needs `pnpm cookbook capture <slug> --sandbox-only`, not a recapture. Pick the object the recipe sets: a novel on book wove in a cloth case, a magazine saddle-stitched on gloss, a menu on card. Use `cover: "pages"` only when the document has an even page count, so the last page closes the book as its back; otherwise a `case` in a palette colour. When the page paints its own paper colour, give a light `shade` (about the page colour 60 % of the way to white) so the stock does not tint it twice. |
| `credits` | Authors; text, image and font credits (§8). |
| `license` | `{ "code": "MIT", "content": "MIT" \| "CC-BY-4.0" }` for your own code and prose. |
| `created`, `updated` | ISO dates; bump `updated` on any change a reader can see. |

**Level rubric.** *Basic*: Markdown plus at most four design sections in the config (the
`colorPalette` and the empty `header` and `footer` every recipe carries do not count), no
design slots, one resource at most, a single `buildDocument`. *Intermediate*: design slots (openers, running
heads), placed resources, named styles or a PDF, EPUB or SCORM export. *Advanced*: any of `buildBundle`,
part palettes, rotated or split tables, a column-and-a-half float channel with side captions,
maths, workers or interactive rebuilds.

## 5. The pen: `script.js`

### 5.1 Principles

1. **The composed file is self-sufficient.** It loads its own fonts from Fontsource (the same
   files the PDF embeds), builds its own viewer and needs nothing else. `index.html`,
   `style.css` and `pen.json` are optional.
2. **Top-level `await` runs the whole pipeline.** The module settling is the completion
   signal the capture waits for. Interactive recipes paint their first state at top level and
   attach listeners afterwards.
3. **One engine entry.** Named imports come from `https://esm.sh/postext` (plus
   `https://esm.sh/postext-pdf` for PDFs, `https://esm.sh/postext-folio` for the 3D book,
   `https://esm.sh/postext-epub` for EPUB files, `https://esm.sh/postext-scorm` for SCORM packages,
   and, in a developer recipe, `https://esm.sh/postext/annotate`, `https://esm.sh/postext/geometry`,
   `https://esm.sh/postext-viewer` and its entries `/markdown` and `/editor`), never pinned: the capture pins the released
   version for you. Maths recipes use the same import; `https://esm.sh/postext?bundle`, which
   postext 1.4 needed for MathJax, still lints in an `engine.math` recipe written with it.
4. **Design first.** The file reads top to bottom: design, content, fonts, build. The answer
   sits at the top of CodePen's JS panel; the long sample and the kit are folded away.
5. **Never the default skin** (§7).

### 5.2 Skeleton and markers

Start from `_template/script.js`; it runs as it is. The fixed parts, in order:

```js
// ═══ Postext Cookbook · Nº 009 · Magazine opener on a full-bleed photo ═══════════   line 1
// https://postext.dev/en/cookbook/magazine-photo-opener                              line 2
// Code: MIT · Text: ESO eso2315 (CC BY 4.0) · Photo: ESO/VPHAS+ (CC BY 4.0)           line 3
// Fonts: Newsreader, Archivo, Chivo (SIL OFL 1.1) · Needs postext ≥ 1.25.0           line 4
import { buildDocumentWithFonts, renderPageToCanvas } from 'https://esm.sh/postext';

const LANG = 'en'; // @lang: the language of the sample document ('en' | 'es')
const RECIPE = 'magazine-photo-opener';

// ─── 1 · Design ─────────────────────────────────────────────────────────────
// #region answer: <what it shows>      exactly one; 10–40 lines; the technique itself
// #endregion
const config = { /* … */ };            // one object; a change made in place is seen by the next build

// ─── 2 · Content ────────────────────────────────────────────────────────────
const markdown = /* @content */ '';     // content.<lang>.md, inlined by composition

// ─── 3 · Fonts ──────────────────────────────────────────────────────────────
const FONTS = { Newsreader: ['400', '400i', '700', '700i'], Archivo: ['700'] };

// ─── 4 · Build & show ───────────────────────────────────────────────────────
const doc = await buildDocumentWithFonts({ markdown }, config, kitFonts(FONTS));
showPages(doc, { title: t({ en: 'Magazine opener', es: 'Apertura de revista' }) });

// @kit                                  the last line
```

Composition (`apps/web/src/lib/cookbook/compose.ts`) turns this source into the file that
CodePen, Copy, the `.html` download and the capture all run, so they are identical:

| Marker (exact form) | Replaced by |
|---|---|
| `const LANG = 'en'; // @lang` | the edition's language |
| `/* @content */ ''` | a literal of `content.<lang>.md` (falling back to `sample.locales[0]`) |
| `/* @content:<slot> */ ''` | a literal of `content.<slot>.<lang>.md` |
| `/* @content@<lang> */ ''` | a literal of `content.<lang>.md` of that edition, in every edition (the Japanese original a manga sets beside each lettering) |
| `// @kit` (last line) | the kit blocks listed in `recipe.json` `kit`, in the order core, fonts, viewer, pdf, images, cjk, arabic, cyrillic, book, comics, shots |
| `// #region <id>: <title>` … `// #endregion` | kept as is; the write-up excerpts regions by id |

The banner's four lines, the section banners `1 · Design`, `2 · Content`, `3 · Fonts`,
`4 · Build & show`, the `RECIPE` constant (equal to the folder name) and the `FONTS` object
are all linted. Regions: exactly one `answer`, at most six others, never nested.

### 5.3 Variants

- **PDF.** Add `"pdf"` to `outputs` and `kit`, `"postextPdf": "1.25.0"` to `engine`, and
  `"downloads": { "pdf": true }` to serve the file:
  ```js
  import { renderToPdf, decompressWoff2 } from 'https://esm.sh/postext-pdf';
  offerPdf(() => renderToPdf(doc, { fontProvider: fontsourceProvider, resourceBytes: imageBytes }),
    `${RECIPE}.pdf`);
  ```
- **Pictures.** Add the `images` kit block and `registerResourceImage` to the import. Put the
  files in `assets/` (see the limits in §5.6), load them before the build and declare bitmaps
  at print size: `await loadImage('lagoon.jpg', asset('lagoon-2400.jpg'))`, then a resource
  `{ id, typeId: 'figure', kind: 'bitmap', createdAt: 0, updatedAt: 0, bitmap: { fileId: 'lagoon.jpg', format: 'jpeg', width: 2400, height: 1520 }, caption, note, altText }`.
  Draw generated SVG with `loadSvg(fileId, markup)`. A drawing printed in the document's one
  ink (`diagramStyle.singleInk`) is loaded with `loadSvg(fileId, markup, { singleInk: true })`:
  the canvas tints it as it paints and the PDF recolours the bytes `imageBytes` hands it.
- **Books.** `await prepareFonts(text, config, kitFonts(FONTS))`, then
  `await withLoadedFonts(() => buildBundle({ chapters: [{ markdown }, { markdown: chapter2 }], config, resources }), { ...kitFonts(FONTS), text })`
  with `const chapter2 = /* @content:chapter-2 */ '';` and `content.chapter-2.en.md`.
  `showPages` pairs pages across chapters and `renderToPdf` accepts the array of documents.
- **HTML.** `document.getElementById('pages').innerHTML = renderToHtml(doc, { mode: 'single', background: '#fff', resourceImageUrl: imageUrl })`.
  Always pass a background (HTML pages are transparent) and use `capture.card: "screenshot"`.
- **Maths.** Import `initMathEngine` with the other symbols from `https://esm.sh/postext`,
  `await initMathEngine()` before the build and set `engine.math: true`. Since postext 1.5
  MathJax ships inside the package and that import loads it, with a clean console. A recipe
  written for 1.4 imports every symbol from `https://esm.sh/postext?bundle` instead (never
  from both URLs: they are two engines), which the lint still accepts in an `engine.math`
  recipe; move it to the plain import when its script next changes. Until then that build
  prints two lines the recipe has to expect:
  `"expect": { "console": ["module \"buffer\" not found", "module \"esprima\" not found"] }`.
- **Live controls.** `index.html` holds `<form id="controls">…</form>`; a `render()` changes
  `config` in place (the next build sees it), rebuilds with `buildDocument` and calls `showPages`. Add `"live"` to `outputs`.
- **Workers.** Follow the docs' "Running layout in a Web Worker" and set `engine.worker: true`.
- **Folio (3D book).** Import `createFolioFromDocument` from `https://esm.sh/postext-folio` (the
  capture pins `packages/postext-folio`'s version) and mount it in a container with a height:
  ```js
  createFolioFromDocument(stage, doc, { appearance: { textureBaseUrl: 'https://postext.dev/folio/textures' } });
  ```
  The look comes from `config.folio` (keep it equal to `recipe.json` `folio`) and each page's
  `:::paper`. Call `showPages` as well, so the flat pages follow under the book, and use
  `capture.card: "screenshot"` with `"selector": "#folio"`: the capture's Chrome draws WebGL.
  Nº 100–103 are the models.
- **EPUB.** Add `"epub"` to `outputs` and import `renderToEpub` (and `readEpub`, to list what a
  file holds) from `https://esm.sh/postext-epub`; the capture pins `packages/postext-epub`'s
  version. Write the files at top level, from the documents the pen built, so the capture sees
  them (C30), and hand the writer the Fontsource files as bytes (`fonts`):
  ```js
  const fixed = await renderToEpub(docs, { layout: 'fixed', metadata: { title, language: LANG }, fonts });
  ```
  Offer each file through an `<a download>` link. `epub-fixed-and-reflowable` (Nº 115) is the
  model. To keep the page free while a long book is written, import `createEpubWorker` from
  `https://esm.sh/postext-epub/worker` instead and call `createEpubWorker().render(docs, …)`
  with the same options; the capture records its files like `renderToEpub`'s (needs
  postext-epub ≥ 0.1.1, which starts its worker from esm.sh).
- **SCORM.** Add `"scorm"` to `outputs` and import `renderToScorm` (and `scormTree` and
  `treeLeaves`, to cut the course into SCOs by heading) from `https://esm.sh/postext-scorm`; the
  capture pins `packages/postext-scorm`'s version, with the same `postext` and `postext-epub`
  as its peers. It takes the options `renderToEpub` takes plus `version` (`'1.2'` or `'2004'`)
  and `items`. Write the package at top level, from the documents the pen built, so the capture
  reads it back (C42), and offer it through an `<a download>` link.
  `self-checking-course-module` (Nº 179) is the model.
- **Print cover.** Lay the book out first, then hand its pages to `buildCover` from
  `https://esm.sh/postext/production` and build the sheet it returns as a second document:
  ```js
  const built = buildCover({ config, version: 'paperback', pages: book.pages, markdown: coverText, metadata: book.metadata, resources });
  const sheet = await buildDocumentWithFonts(built.content, built.config, kitFonts(FONTS));
  ```
  `config` holds `production` (the bindings and versions), `cover` (the design) and `folio.paper`
  (the spine is worked out from them and the page count), and the cover's text is a content file
  of its own (`const coverText = /* @content:cover */ '';`, `content.cover.<lang>.md`, a
  `:::frame{slot="back"}` per panel). Load the files of `built.files` (the barcode) with
  `loadSvg` before the sheet's build. Set `capture.doc: ["first", "last"]` so the capture
  publishes the book's pages and then the sheet, numbered after them (a book of 37 pages puts
  the sheet at 38: name that number in `capture.pages` and `hero`, and recount when the text
  changes), and `capture.sandbox: "first"`, so the Sandbox bundle holds the book; the capture
  records the cover Markdown (shim `postext-production.js`) and the bundle carries it as
  `cover.md`, beside the `production` and `cover` of the configuration. Hand `renderToPdf` both
  documents, `[book, sheet]`, so the PDF has the pages C14 counts. The barcode's digits name
  OCR-B, which Fontsource does not serve: rewrite its `font-family` to a face the pen loads, or
  the PDF's font provider fails. `paperback-cover-with-flaps` (Nº 196) is the model.
- **Developer recipe** (chapter `cms`, §1). Build the document, then hand it to the tool the
  recipe teaches, in a container with a height of its own:
  ```js
  const viewer = createViewer(document.getElementById('viewer'), { document: doc, markdown });
  ```
  Use `capture.card: "screenshot"` with that container as the `selector`, and no `capture.sandbox`
  or `folio`. `book-in-a-page-viewer` (Nº 211) is the model.

### 5.4 The kit

The kit (`cookbook/_kit/*.js`) is inlined, never copied, so a recipe cannot drift from it.
Its functions are hoisted declarations you can call from anywhere in the script:

| Function | Block | Use |
|---|---|---|
| `mm(n)`, `pt(n)`, `em(n)` | core | Dimensions: `mm(18)` is `{ value: 18, unit: 'mm' }`. |
| `t({ en, es })` | core | The string for the sample's language. |
| `asset(file)` | core | The jsDelivr URL of `cookbook/<slug>/assets/<file>`. |
| `kitFonts(FONTS)` | fonts | The options of the engine's `buildDocumentWithFonts`, `prepareFonts` and `withLoadedFonts` (import them from postext): the Fontsource resolver and the faces of `FONTS`. The engine loads every face the config and `FONTS` ask for before the first build, then any face the pages used that was missing, and builds again; a face it could not load is a `fontFallback` content warning. List the exact weights and slants the pages set, the bold of a label and the italic of a note too: a weight another face of the family answers without synthesis (a 600 italic set from the 700 italic) is not fetched, the PDF embeds the exact file, and C12 fails the difference. |
| `fontsourceResolver` | fonts | The resolver itself: a face's latin file, plus latin-ext when the text has letters such as č ł †, and greek when it has Greek letters, for the families that ship those files (`kitSubsetsFor`; Lora and Gelasio have no greek file: set Greek in them as maths, `$\chi^2$`), always in that order; null for a weight or slant Fontsource does not ship. |
| `fontsourceAt(id)` | fonts | The folder of a family's package on jsDelivr at the one version `@5` resolves to, read from the package's own `package.json`, once per family. Every block builds its addresses from it: jsDelivr resolves a range for each address on its own clock, and a family cut again by a release would otherwise arrive from two versions. The range itself when the package cannot be asked. |
| `loadFonts(FONTS, text)` | fonts | For the cjk, arabic and comics blocks, which add files of their own after it: the latin (and latin-ext, greek) files of `FONTS` added to `document.fonts` by hand, in that order once all have loaded. Such a pen builds with `withLoadedFonts(() => buildDocument(…), { ...kitFonts(FONTS), text })`. |
| `showPages(doc \| docs, { title, width, ...render })` | viewer | The dark desk with facing spreads; sets `data-postext="ready"`. `width` is a page's width on the desk in CSS pixels (460); every other option goes to `renderPageToCanvas` (`singleInk: true` tints every SVG picture registered without a flag, `trim`, `onWarning`, `printPreview`), and the scale stays the viewer's. `showBook` hands them on. |
| `offerPdf(makePdf, filename)` | pdf | A "Build the PDF" button, then open and download links. |
| `fontsourceProvider` | pdf | The PDF font provider: snaps to shipped weights, falls back from missing italics, and embeds the latin file, then the latin-ext and greek files a face's letters need, as `loadFonts` loads them on screen. Each file's bytes carry its `unicodeRange` and its `order` among the files of the face on screen: the browser sets a character two files hold in the one added last, and postext-pdf (from the release that reads them, in a document shaped in its own language) sets it in the same file. An older postext-pdf reads the bytes as it did. |
| `loadImage(id, url)`, `loadSvg(id, svg, options)` | images | Register pictures for the canvas and keep their bytes. `loadSvg` inlines the fonts the drawing names (when the pen imports `inlineSvgFonts`) and hands `options` to `registerResourceImage` as it is: `{ singleInk: true }` tints that drawing to the document's ink on the canvas, `{ singleInk: false }` keeps its colours when the render tints the rest. Nº 051 is the model. |
| `imageBytes`, `imageUrl` | images | The `resourceBytes` of `renderToPdf` and the `resourceImageUrl` of `renderToHtml`. |
| `loadCjkFonts(faces, text, { vertical })` | cjk | Chinese, Japanese and Korean faces (the other families of `faces` are left to `loadFonts`): one `FontFace` per Fontsource unicode-range file, loading the files `text` touches; fails on a character no file has, or when api.fontsource.org does not answer. One face: `loadCjkFonts(FONTS, markdown)`. Several voices: one call per voice with the text it sets, `loadCjkFonts({ 'LXGW WenKai TC': ['400'] }, quotes)`, so the Kai and Hei faces do not fetch a file for every character of the book (C12 fails a character set from a file that was not loaded). `vertical: true` also loads each family's vertical punctuation for the canvas (import `loadVerticalAlternates`). |
| `cjkPdfProvider` | cjk | The PDF font provider for such faces: the files the screen set each face's characters in, marked with their `unicodeRange` and `order` as `fontsourceProvider` marks its own. `loadCjkFonts` adds the numbered files after latin, so a letter, a digit or a space a numbered file repeats is that file's on screen and in the PDF (`Shift_JIS` in Noto Serif JP is two numbered files, with no pair kerned across them). Other families get `fontsourceProvider`'s latin file (so list `pdf` too), and their latin-ext file as well when the face sets letters only that file has: ō ū in rōmaji, ǎ in pinyin. |
| `loadArabicFonts(faces, text)` | arabic | The arabic file of every listed weight of each Arabic family (Amiri, Noto Naskh Arabic, Scheherazade New…; the other families of `faces` are left alone), after `loadFonts`, which loads their latin files. Fails on an Arabic-script character the arabic files lack, or when api.fontsource.org does not answer. List every weight the pages set in Arabic in `FONTS`: a weight the engine loads in its later round gets its latin file only (C12 fails it). |
| `arabicPdfProvider` | arabic | The PDF font provider for such faces: the arabic file when the face sets Arabic, then latin, and latin-ext for letters such as ā ḥ ʿ, each marked with its `unicodeRange` and `order` (the arabic file has a space and brackets its range does not claim: they are latin's on screen and in the PDF); postext-pdf shapes the Arabic with HarfBuzz from those bytes. Other families go to `fontsourceProvider`, so list `pdf` too. |
| `kitCyrillicFonts(FONTS, latin)` | cyrillic | `kitFonts(FONTS)` for a pen in Cyrillic: the fonts block's files, then the cyrillic file (Russian, Ukrainian, Belarusian, Bulgarian, Serbian, Macedonian, the stress mark and №) and the cyrillic-ext one (Kazakh, Kyrgyz, Tatar, Bashkir, Tajik, Mongolian) `text` needs. Fails on a family with no Cyrillic, unless `latin` names it as setting Latin text alone. |
| `cyrillicPdfProvider` | cyrillic | `fontsourceProvider` with those files after its own (list `pdf` too). |
| `showBook(doc \| docs, { title, binding })` | book | `showPages` for a book bound on either edge: a right-bound document (`doc.binding`, `'right'` for `page.binding: 'right'` and, with the binding left to `'auto'`, for right-to-left text and vertical text) lies mirrored, page 1 alone on the left of the spine, then `[3 \| 2]`. The `cjk` block carries the same function for the Chinese recipes captured with it; a recipe lists one of the two. |
| `loadComicFonts(faces, text)` | comics | After `loadFonts` (and `loadCjkFonts` or `loadArabicFonts` for those scripts): for each family, the regular, bold, italic and bold italic Fontsource does not ship are declared with its nearest file, so the bold of a shout or a sound effect and the italic of an inner voice measure and paint the letters the PDF embeds, not a bold or a slant the browser makes up. The comic faces of `defaultComicFont` and `defaultComicSfxFont` (Comic Neue, Zen Antique, Noto Sans SC, LXGW WenKai TC, Playpen Sans Arabic; Bangers, Dela Gothic One, ZCOOL KuaiLe, Lalezar) mostly ship one weight: list in `FONTS` only what Fontsource ships (`Bangers: ['400']`) and let this block add the rest. A CJK face needs the `cjk` block, an Arabic face setting Arabic the `arabic` block. |
| `comicPdfProvider` | comics | The PDF font provider of a comic in any script: CJK faces to `cjkPdfProvider`, Arabic faces to `arabicPdfProvider` (when those blocks are listed), the rest to `fontsourceProvider`; each embeds the shipped file `loadComicFonts` declared. Needs the `pdf` block. |
| `comicPanel(id, asset('x.jpg'), meta)` | comics | Loads a panel picture and returns its resource for `art=` and `pop=`, with the `safeArea`, `anchors`, `avoid` and `faces` of `meta`, its entry in the art manifest (`{ width, height, alt, safeArea, anchors, avoid, faces }`; `faces` are the faces of the people who do not speak, which no balloon covers). Write `asset('…')` in the call, so the lint checks the file. Needs the `images` block. |
| `kitShots({ name: fn })` | shots | The states `capture.shots` photographs a developer recipe in (§1, Developer recipes). Capture only: your own app leaves the call out. |

A change to the kit changes every recipe's source hash, so every capture goes stale and the
whole Cookbook is verified again.

### 5.5 Style and engine traps (linted)

- ES2022, two-space indent, single quotes, semicolons, lines of 100 characters or fewer.
  No classes, no frameworks, no dependencies beyond `postext` and `postext-pdf`.
- Comments in English (the Spanish explanation lives in `es.mdx`). They say *why*, and cite
  shared pitfalls by id: `// gotcha: resource-double-quotes`. Cite a pitfall the recipe's
  engine still has: one that `gotchas.json` marks `fixedIn` at or before the pin is history
  (§10), and a comment or a line of code that routes around it goes.
- `const config = { … }`, one object; a factory (`const config = () => ({ … })`) still lints.
  Since postext 1.25 the engine sees a config changed in place.
- A `headings` object is partial: it merges onto each level's defaults, so an H1 keeps its
  break to a recto (`{ enabled: true, parity: 'always-odd' }`) whatever else the object sets.
  Write `breakBefore` on a level only to change it: `{ parity: 'odd' }` for a recto with no
  blank page forced before it, `{ enabled: false }` for chapters that run on. A pen may
  still restate the default; the lint asks for it only in a recipe pinned below 1.5.0,
  where any `headings` object dropped the break.
- `fontFamily` names one family. The engine sets a CSS stack in its first family and ignores
  the other names (there is no fallback chain), so the lint fails a stack.
- Numbering formats are spelt alike everywhere: lists, resource counters, page labels and
  `:::numbering` each take `'arabic'` or `'decimal'`, `'upper-roman'` or `'roman-upper'`, and
  the template tokens (`'1'`, `'i'`, `'I'`, `'a'`, `'A'`). A name the engine does not know
  numbers in decimal and comes back as an `unknownNumberFormat` config warning, which fails
  the capture (C31).
- `::resource{id="…"}` takes double quotes. Frontmatter values are quoted, in the sample as
  in the write-ups: the engine prints an unquoted number, date or list (a date as its
  calendar day in the document's language), but YAML reads an unquoted `: ` or `#` as
  syntax, and a quoted value prints exactly as typed.
- The faces load before the build: `kitFonts(FONTS)` handed to the engine, `loadFonts(FONTS, …)`
  under the cjk, arabic and comics blocks, or `loadBundleFonts(bundle)` when the pen takes
  them from a bundle's own files. The lint warns when it finds none of the three.
- Bitmaps declare `width` and `height` in pixels at print size.
- No `Math.random()` (use a seeded Mulberry32 for generated art), no clock, no dates from
  `new Date()`: captures must be deterministic.
- SVG without `<marker>`, filters or masks (they fall back to raster in the PDF); draw
  arrowheads as paths.

### 5.6 Limits and network

| Item | Limit |
|---|---|
| Recipe code (lines outside the content, the kit and `#region art…` artwork) | ≤ 300; aim for ≤ 120 (level 1), ≤ 180 (level 2), ≤ 250 (level 3) |
| Composed script / CodePen prefill | ≤ 72 KB / ≤ 96 KB |
| Each content file | ≤ 2,500 words; Chinese characters count 1.7 to the word (about 4,250 characters), Japanese 2.2 (about 5,500: its kana spell out what Chinese writes in one character; a sentence with kana is Japanese); Korean and Arabic count their spaced words, as Latin text does; fullwidth Ａ１ counts as A1 |
| Captured pages | 2–12 |
| Each asset / all assets | ≤ 400 KB / ≤ 2 MB; images ≤ 2400 px on the long side, JPEG q80 |
| Captured media per edition (PDF excluded) | warning at 0.9 MB (0.1 MB per published page past 9), failure at 1.4 MB; a book of painted pages states its figure in `capture.expect.imageMb` (above 0.9, at most 2): no warning up to it, a failure past it. Cards: `card.webp` and `og.jpg` aim for ≤ 90 KB, `card.480.webp` for ≤ 35 KB; `capture.expect.cardKb` states the figure of a card painted edge to edge |
| PDF text | letters in a face's Fontsource `latin`, `latin-ext` or `greek` files, or set in a CJK face loaded by the `cjk` block or an Arabic face completed by the `arabic` block (with the `cjk` block, Greek reaches the PDF only from a face the pen serves itself); symbols such as → ≈ ✓ ★ are in none of these files: the lint warns, and the capture fails a character no loaded file of its family holds (C36) |

A pen may fetch from `esm.sh`, `cdn.jsdelivr.net/npm/@fontsource/*`,
`cdn.jsdelivr.net/npm/@fontsource-variable/*` (a variable font's one file, since postext 1.134),
`cdn.jsdelivr.net/gh/drnachio/postext@main/cookbook/*`, `api.fontsource.org` and
`postext.dev`. Nothing else, and no hotlinking. Assets are immutable: a changed file gets a
new name (`lagoon-2400-v2.jpg`), because jsDelivr caches `@main` for hours.

## 6. The design bar

A recipe is published only when its pages would pass for a professional publication. Check
every box before you ask for a review. The ranges come from the showcase books.

**Page and geometry**
- [ ] A trim chosen for the genre, never the 17 × 24 cm default: magazine 225 × 297 or
      168 × 237 mm, trade book 155 × 235, catalogue 210 × 270, textbook 210 × 275–280.
- [ ] `mirror: true`; top margin 22–24 mm, bottom 20–24, sides 14–22 (a wide outer margin
      when one column needs a readable measure).
- [ ] The layout the genre needs: `double` with a 6–9 mm gutter for magazines (`multiple`
      with `columnCount: 3` for a three-column feature); `multiple` with 5–8 columns and a
      4–5 mm gutter for newspapers (`broadsheet`, `berliner`, `tabloid` or `compact` trim); `oneAndHalf`
      with a 26–30 % side column (`sideColumnRole: 'floats'`, `sideColumnSide: 'outer'`) for
      glosses and textbooks; `single` for catalogues and literary books.
- [ ] A measure of 45–75 characters.

**Typography**
- [ ] Three voices: text, display and label faces, either a superfamily (Source Serif 4 +
      Source Sans 3) or a deliberate contrast (Newsreader + Archivo + Chivo; EB Garamond +
      Bodoni Moda + IBM Plex Sans Condensed; Alegreya + Playfair Display + Alegreya SC).
- [ ] Body 9.3–12.4 pt with leading ×1.33–1.47, never the 8 pt default.
- [ ] One texture: *book* (justified serif, 4–5 mm indent, `indentAfterHeading: false`) or
      *report/magazine* (ragged sans, no indent, `paragraphSpacing: true`), never mixed.
- [ ] Hyphenation on, in the text's language; `optimalLineBreaking`; widows, orphans and
      runts avoided.
- [ ] Display scale: cover titles 46–88 pt, opener titles 23–35 pt (about 2.5–3.5× the body),
      H2 11.5–17 pt, H3 10–15.6 pt.
- [ ] Kickers and labels 7.5–11.7 pt, capitals tracked 0.15–0.25 em, weight 600–700, in the
      accent.
- [ ] Bold, italic and references in ink (or references deliberately styled), never blue.

**Colour**
- [ ] A 5–8 entry palette with semantic ids (`ink`, `band`/`accent`, `tint`, `rule`, `muted`,
      `paper`), and **every** colour in the config linked with `paletteId`.
- [ ] Ink a tinted near-black, one accent (at most a second), pale tints, 0.5 pt
      hairlines in `rule`.
- [ ] Contrast: body and captions ≥ 4.5:1, display ≥ 3:1, small bold kickers ≥ 4.5:1.

**Furniture and rhythm**
- [ ] Running heads: verso folio + book title, recto chapter + folio, 7.5–9.75 pt, anchored
      to the page with explicit mm offsets; `parity` and `pages: 'body'`; a drop folio on
      openers.
- [ ] No running heads on covers and front matter (their heading styles set
      `header`/`footer: { elements: [] }`).
- [ ] Openers are `advancedDesign` with a `minHeight`, fed by heading attributes; a
      `breakBefore.parity` chosen on purpose (`'any'` for short chapters).
- [ ] Each callout uses one device: a 2.5 pt top stripe, a 3 pt side stripe or a tint; never
      the grey default box.
- [ ] Captions in the label face, 7.4–9.75 pt, label bold in the accent, credit notes 6.3–8.2 pt
      muted.
- [ ] Tables with horizontal 0.5 pt rules, header filled in ink or accent with white bold
      labels, 1–1.8 mm padding.
- [ ] Chapters end on a paragraph, not a box; no forced breaks that leave near-empty pages.

**Content**
- [ ] Real, coherent long-form text for a named publication, real numbers in tables and
      panels, captions with credits, a one-line colophon. No lorem ipsum, no repeated
      paragraphs.
- [ ] Spanish conventions in Spanish text: « », a dash (—) for dialogue, a decimal comma.
- [ ] Invented facts read as fiction, never as claims about real organisations.

**The card**
- [ ] The hero page or spread shows what the recipe teaches: a picture or colour field
      over half the card, a title of 45 pt or more with high contrast. Text-only pages are
      grey mush at card size.
- [ ] No 1 px hairline patterns or ruled baseline grids on the hero: they alias into noise.

### Chinese pages

A recipe set in Chinese meets the bar above with these changes, taken from clreq and the
showcase's 红楼梦. The Latin rules on hyphenation, italics and Spanish conventions do not apply
to the Chinese text.

**Page and grid**
- [ ] The type area in characters (`cjk.grid`): a measure of 17–45 characters per line, 25–40
      in a single-column horizontal book, 30–45 in a vertical one, 17–25 in a column of a
      magazine or a newspaper, and a whole number of ems in every case. Lines per page stated,
      not left to the margins.
- [ ] A trim from Chinese practice: 大32开 140 × 203 mm, 32开 130 × 184 mm, 16开 184 × 260 mm;
      天头 (head margin) larger than 地脚 (foot).
- [ ] Vertical text bound on the right (`layout.writingMode: 'vertical-rl'`, which sets
      `page.binding` to `'right'`), shown with `showBook`; its `capture.hero` in reading order.

**Typography**
- [ ] `config.locale` written out: `'zh-Hans'` or `'zh-Hant'` (`'zh-HK'`), never `LANG`.
- [ ] Body 9–12 pt (五号 10.5 pt in books, 小五 9 pt in two columns), leading 1.5–2 × the
      size; a line gap large enough for any ruby or marks the page sets.
- [ ] Three voices from the Chinese styles: 宋/明 (Song or Ming) for the text, 黑 (Hei) for
      heads and labels, 楷 (Kai) for quotations, prefaces and notes. Noto Serif SC/TC,
      Noto Sans SC/TC and LXGW WenKai TC are on Fontsource. Each voice loads with the text
      it sets (`loadCjkFonts`, one call per voice).
- [ ] Justified, with a 2-character first-line indent (`em(2)`) and no space between
      paragraphs; no hyphenation.
- [ ] One punctuation style chosen for the region: Kaiming on the mainland (the `'auto'`
      default for `zh-Hans`), full width and centred in Taiwan and Hong Kong; quotation marks
      “ ” ‘ ’ in horizontal mainland text, 「」『』 in Taiwan and in vertical text.
- [ ] No italics in Chinese: emphasis dots (`*…*` in a document tagged Chinese, or
      `:dots[…]`), bold or the Kai face; italics only for Latin words.
- [ ] No `cjkLooseLine` in the capture (C24): a long Latin word or web address may not leave
      a justified line short.

**Content**
- [ ] The text from a public-domain Chinese source (zh.wikisource, Project Gutenberg), cited
      with its edition; both editions (`en`, `es`) carry the Chinese text, and the chrome,
      captions and any translation change with the edition.
- [ ] The recipe's write-up names the Latin-script recipe it pairs with (the same technique
      in a European book), so a reader can compare.

Korean has no rules of its own yet (gap `korean-rules`): a Korean page follows the Chinese
bar, with its words spaced.

### Japanese pages

A recipe set in Japanese meets the bar above with these changes, taken from JLReq (W3C
*Requirements for Japanese Text Layout*), JIS X 4051 and Japanese publishers' bunko and
tankōbon. Hyphenation, italics, drop caps and the Spanish conventions do not apply to the
Japanese text; most of what follows is what `locale: 'ja'` does by itself.

**Page and grid**
- [ ] `config.locale: 'ja'` written out, never `LANG` or a Chinese tag (the lint fails kana
      under `zh-*` or `ko`; gotcha `ja-locale-tag`).
- [ ] A trim from Japanese practice: 文庫 (bunko) A6 105 × 148 mm, 新書 105 × 173–182,
      四六判 127 × 188, A5 148 × 210 for textbooks; the head margin larger than the foot.
- [ ] The type area in characters (`cjk.grid`): a bunko 38–42 characters × 15–18 lines, a
      四六判 novel about 42 × 17, a horizontal textbook 30–40 per line; a whole number of
      ems in every case.
- [ ] Novels vertical (`layout.writingMode: 'vertical-rl'`, bound on the right), shown with
      `showBook`; technical and school books horizontal.

**Typography**
- [ ] Mincho for the text (Noto Serif JP, or Shippori Mincho B1 for a bunko look), gothic
      for heads, labels and emphasis (Noto Sans JP), each loaded with `loadCjkFonts` with the
      text it sets; never an SC or TC face for Japanese (gotcha `ja-fonts-kana`).
- [ ] Body 8.5–10 pt (9–9.25 pt in a bunko), line pitch about 1.75 × the size, so a ruby
      line at half size fits between the lines.
- [ ] Justified, with a 1-character first-line indent and no space between paragraphs; no
      space between Japanese words.
- [ ] Japanese punctuation: 、。 and 「」, 『』 for titles and quotes inside quotes; ―― and ……
      in pairs; 〜 for ranges; no Western quotes in vertical text. Leave the spacing to the
      engine (yakumono) unless the recipe teaches it.
- [ ] Emphasis with sesame marks (`*…*` or `:dots[…]`) or a side line, never italics;
      bold only in a gothic face.
- [ ] Furigana only where a reader needs them (rare kanji, names, a children's book), as
      jukugo `{漢字|かん|じ}` or group `{夕方|ゆうがた}` readings; leading wide enough for them.
- [ ] Chapter numbers and dates in kanji numerals in vertical text (第一章, 二〇二六年),
      Arabic digits in horizontal text; two-digit numbers set tate-chū-yoko.
- [ ] Headings that take a whole number of lines (行取り) so the grid holds across a
      heading.
- [ ] No `cjkLooseLine` in the capture (C24); no paragraph ending in a one-character line.

**Content**
- [ ] The text from a public-domain Japanese source (Aozora Bunko, converted with the
      skill's `aozora.py`; gotcha `aozora-cp932`), cited with its 底本 (base edition), or
      original Japanese prose; both editions (`en`, `es`) carry the Japanese text, and the
      chrome, captions and any translation change with the edition.
- [ ] Modern kana: Fontsource's Japanese files have no hentaigana (the lint warns).
- [ ] Rōmaji with macrons (ō ū) in a Latin face: `cjkPdfProvider` embeds the face's
      latin-ext file for them. Shippori Mincho has no ō or ū; Noto Serif JP has them.
- [ ] The write-up names the Latin-script or Chinese recipe it pairs with, and says where
      the Japanese rule differs from the Chinese one.

### Arabic pages

A recipe set in Arabic meets the bar above with these changes, taken from alreq, the Bulaq and
Cairo printing tradition and modern Arab publishers. Hyphenation, italics, drop caps and the
Spanish conventions do not apply to the Arabic text.

**Page and binding**
- [ ] `config.locale` written out, never `LANG`: `'ar'` (or a Mashriq region, `'ar-EG'`,
      `'ar-SA'`) for Arabic-Indic digits, `'ar-MA'`, `'ar-DZ'` or `'ar-TN'` for a Maghreb
      edition with European ones. The tag sets the text right to left (`direction: 'auto'`),
      binds the book on the right and picks the digits; set `direction` or `numerals` only to
      say something the tag does not.
- [ ] Shown with `showBook` (the `book` block); `capture.hero` in reading order, `[2, 3]`,
      which the card lays out as `[3 | 2]`.
- [ ] `left` and `right` in the body flow mean the start and the end of the line; running
      heads, folios and page-level design slots stay physical, so check them on both sides.
- [ ] A trim from Arab practice: 14 × 21 cm or 17 × 24 cm for books.

**Typography**
- [ ] A Naskh text face: Amiri for classical and Bulaq-style books, Noto Naskh Arabic or
      Markazi Text for modern ones, Scheherazade New for fully vocalised text. Kufi (Noto
      Kufi Arabic, Reem Kufi) or Ruqʿa (Aref Ruqaa) for display, a bold Naskh for labels.
- [ ] Body 12–15 pt: Naskh sets smaller than a Latin face at the same size. Leading 1.55–1.7 ×
      the size for unvocalised prose, 1.7–1.85 × for partly vocalised text, 1.9–2.1 × for
      verse and the Qurʾān; Markazi Text's own line gap is 1.2 em, so give it the leading.
- [ ] Justified, a first-line indent of 1–2 em on the start side, no space between paragraphs;
      no hyphenation, no letter-spacing, no drop caps.
- [ ] Emphasis in bold, colour or « », never a slanted Arabic face; the Latin words of a mixed
      line from the face's own Latin (Amiri's, Markazi's) or a companion at about 0.8 × size.
- [ ] Arabic punctuation (، ؛ ؟) and « » quotation marks; ﴿ ﴾ around Qurʾān quotations.

**Content**
- [ ] The text from a public-domain or CC BY Arabic source (ar.wikisource, Hindawi), cited
      with its edition, or original Arabic prose; both editions (`en`, `es`) carry the Arabic
      text, and the chrome, captions and any translation change with the edition.
- [ ] Every face in `FONTS` that sets Arabic loaded with `loadArabicFonts`, each weight the
      pages use listed; the PDF from `arabicPdfProvider`.
- [ ] A Latin page that quotes Arabic sets the quotation in an Arabic face (a paragraph style
      or `{dir=rtl}` on its container) and keeps its own `locale`.

## 7. Never the default skin

The engine's defaults exist so that a first `buildDocument` shows something. Nobody chose
them for print, and readers copy what a recipe shows. The default look is: a
17 × 24 cm page with unmirrored margins, EB Garamond at 8 pt, Open Sans headings in
`#295AA3` blue, bold and italic in the same blue, a blue running head over a 1 pt blue rule,
a grey `#f4f4f4` box for callouts and a spreadsheet grid for tables.

**Every recipe sets at least:** page geometry (mirrored for books); body family, size and
leading; bold, italic and reference colours back to ink; `headings` (the H1 keeps its break
to a recto unless the recipe changes it); `header` and `footer`; a semantic `colorPalette`
with every colour linked; and callout, table and caption styles whenever the recipe uses them.

The lint fails a config without `bodyText`, `header`, `footer` or `colorPalette`. The capture
(check C17) fails on any of: body text in EB Garamond 8 pt; a heading level in Open Sans
`#295AA3`; no `header` or `footer` in the config; bold, italic or reference colour left at
`#295AA3`; a callout in the grey default box without a stripe; a table with the default grid
and grey header; no palette.

Two habits make it hard to get wrong:
- **Point `main-color` at your accent.** The engine's defaults are linked to the palette id
  `main-color`; adding `{ id: 'main-color', value: <your accent> }` to the palette recolours
  every default you forgot to restate (the template does this).
- **Style what you use as soon as you use it.** The template already carries a callout, a
  table and a caption style in the house palette.

The only exception is a recipe *about* the defaults, which declares what it shows on
purpose in `capture.expect.defaultSkin`.

## 8. Content and licences

**Code** is MIT. **Your own prose** is MIT or CC BY 4.0 (`license.content`).

**Sample text**, in order of preference:
1. Original prose written for the recipe, bilingual, in a realistic genre voice.
2. Public-domain literature (Project Gutenberg: credit the eBook number, strip the licence
   boilerplate).
3. CC BY texts (ESO and NOIRLab releases, OpenStax Spanish and first editions) with an
   in-page source line.
4. CC BY-SA text (Wikipedia) only with the article and revision cited; `CC-BY-SA-4.0` is
   allowed in `credits.text` only.

**Never NC or ND** licences, and never "all rights reserved" sources. The validator rejects
them. OpenStax English 2e books are NC-SA: unusable.

**Pictures**, in order of preference: SVG generated in code (seeded, paths instead of
markers, the page's palette), then CC0 or public-domain images (Met, NGA and Cleveland open
access; Wikimedia Commons with a checked licence), then CC BY with the full credit line.
**The hero page and the card use only original, CC0 or public-domain imagery**, because
thumbnails travel without their credits. Host downscaled copies in `assets/`; never hotlink.

**Fonts**: SIL OFL or Apache families served by Fontsource. Every family in `FONTS` needs a
`credits.fonts` entry, and families differ in what they ship (Outfit and Bricolage Grotesque
have no italic; Alegreya SC has no 600). Chinese, Japanese and Korean families are the
exception to "the same static files": Fontsource splits each weight into about a hundred
unicode-range files, so a recipe lists them in `FONTS` as usual and loads them through the
`cjk` kit block (`loadCjkFonts`, `cjkPdfProvider`), which fetch only the files the text
needs. They ship no italic. Arabic families keep their letters in a file of their own, the
`arabic` subset: list them in `FONTS` and load that file through the `arabic` block
(`loadArabicFonts`, `arabicPdfProvider`).

**Credits in three places:** `recipe.json` `credits` (text, every asset with its `file`,
fonts), a `note` under every picture whose licence requires attribution, and a one-line
colophon inside the sample document:
*"Set in Newsreader, Archivo and Chivo (SIL OFL) · Text: ESO, CC BY 4.0"*.

## 9. The write-up

`en.mdx` and `es.mdx` hold YAML frontmatter and only the **authored** sections. The page
generates the others and interleaves them, so the order cannot drift:

| # | English | Spanish | Source |
|---|---|---|---|
| 1 | What you'll build | Lo que vas a componer | MDX, required: 60–150 words in an art director's voice. The page appends "This recipe answers". |
| 2 | The short answer | La respuesta corta | Generated from `#region answer`. |
| 3 | Ingredients | Ingredientes | Generated: features, fonts, assets, APIs, with docs links. |
| 4 | Method | Elaboración | MDX, required: 3–7 steps (`### 1 · Title`), each opening with `<Excerpt region="…" />`, then 1–3 sentences on *why*. |
| 5 | The whole recipe | La receta completa | Generated: the composed files, content and kit folded. |
| 6 | Variations | Variantes | MDX, optional: 1–4 × (`### Imperative title`, one sentence, a `diff` or a sibling link). |
| 7 | Pitfalls | Errores frecuentes | Generated from `gotchas` and `explainsWarnings`, plus optional MDX lines. |
| 8 | Credits | Créditos | Generated from `credits`. |

Write the H2 headings exactly as in the table; nothing may come before the first H2.

**Frontmatter** (every value quoted):

```yaml
---
title: "Magazine opener on a full-bleed photo"      # ≤ 60 characters: an outcome
summary: "A heading style whose opener is a bleed photo plus kicker, headline and standfirst taken from heading attributes."   # 60–160
description: "…"          # optional, 120–160: the meta description
question: "…"             # optional, ≤ 110: rephrases answers[0] for this page
aliases: ["article opener", "hero image", "entradilla"]   # search-only synonyms
pageNotes: { "3": "…" }   # optional extra alt text per captured page
shots: ["…", "…"]         # developer recipes with capture.shots: one caption per picture, no pageNotes
---
```

**Components.** `<Excerpt region="photo" highlight="4-7" />` (a region of the composed script
with its real line numbers; `highlight` counts from the excerpt's first line), `<PageRef page={3}>…</PageRef>`, `<PageShot page={3} crop="0,.55,1,.45" caption="…" />`,
`<Gotcha id="…" />`, `<Feature id="…">…</Feature>`, `<RecipeLink slug="…">…</RecipeLink>`
and `<Note>…</Note>`. Every id and slug must exist, and `en.mdx` and `es.mdx` show the same
excerpt regions in the same order. Links into the docs use the page's own locale prefix
(`/es/docs/…` in `es.mdx`) and must resolve.

**Voice.** Short sentences, present tense, the reader as "you" (*tú* in Spanish). Explain
decisions, not syntax: the code is right there. No marketing adjectives.

**Write like an editor, not like a chatbot.** The owner does not want the stock phrases and
turns that make text read as machine-written, in the write-ups *or* in the sample documents
you write yourself (quoted public-domain text stays as its author wrote it). `pnpm cookbook
lint` enforces the clearest ones (lint FAIL) and flags the rest (WARN; fix them unless the
word is literal, like a real journey on foot). The rules live in
`apps/web/src/lib/cookbook/style.ts`. Chinese prose you write yourself (a caption, a
colophon, an editorial note) is checked against a Chinese list in either write-up: 值得一提的是,
众所周知, 不言而喻, 总而言之, 综上所述, 在当今…时代 and 赋能 fail; 至关重要, 随着…的发展 and 打造
warn. Japanese prose (any sentence with kana) is checked against a Japanese list instead:
と言えるでしょう, と言っても過言ではありません, することが重要です, 重要な役割を果たす, の世界へようこそ,
いかがでしたか, まとめると、, 一緒に見ていきましょう, シームレス and 徹底解説 fail; まさに, 革新的な,
魅力的な, 唯一無二, を実現します and ではないでしょうか warn. Quoted classical text is left as its
author wrote it.

- **Stock phrases (FAIL).** English: *delve, tapestry, a testament to, in today's … world,
  ever-evolving, seamless(ly), unlock/unleash the power/potential, game-changer, look no
  further, let's dive in, dive into, embark on, harness the power, a symphony/treasure
  trove/masterclass of, whether you're a … or …, picture this, in the realm of, navigate the
  complexities, plays a crucial role, in conclusion, empower, effortless(ly), nestled, stands
  as a, it's not just…, elevate your*. Spanish: *sumérgete, adentrémonos, en el vertiginoso
  mundo, en el mundo actual, en constante evolución, sin fisuras, desbloquear, un testimonio
  de, juega un papel crucial/clave, cabe destacar, es importante señalar, en resumen, en
  conclusión, en definitiva, toda una experiencia, una auténtica joya, llevar al siguiente
  nivel, un sinfín de, un abanico de posibilidades, aprovechar al máximo*.
- **Tells (WARN).** English: *vibrant, bustling, breathtaking, stunning, captivating,
  intricate, meticulous, crucial, pivotal, robust, leverage, cutting-edge, Moreover,
  Furthermore, Additionally, Notably, in essence, at its core, it's worth noting, not only …
  but also, the art/magic of, journey, realm*, and the reveal *"The result? …"*, *"Here's
  why"*. Spanish: *fascinante, apasionante, vibrante, impresionante, cautivador, meticuloso,
  crucial, robusto, de vanguardia, sin lugar a dudas, no solo … sino también, en el corazón
  de, el arte de, la magia de, un viaje, de manera fluida, descubre cómo, no es solo un,
  potenciar tu*, the reveal *"¿El resultado? …"* and a sentence opening with *Imagina…*.
- **Shapes to avoid** even without those words: three adjectives or three clauses in a row
  for rhythm (*clear, elegant and precise*); "it's not X, it's Y" and "X isn't just Y";
  rhetorical questions answered in the next sentence; a colon or dash before a punchline;
  sentences that restate the heading; a closing line that sums up what was just said;
  em dashes where a comma, colon, parenthesis or full stop would do (the lint warns above one
  per 90 words in write-ups; Spanish uses the *raya* for dialogue and incisos, sparingly);
  hedges and filler (*simply, just, basically, actually, really, very*); anthropomorphised
  engines (*Postext knows…, understands…, cares about…*).
- **Say the concrete thing.** Name the setting, the number and the consequence: *"The band is
  100 mm deep, so the text starts on the same grid line in every chapter"*, not *"a striking
  band that seamlessly anchors the page"*. In Spanish: *"La banda mide 100 mm, así que el
  texto empieza en la misma línea en todos los capítulos"*, no *"una banda impactante que
  aporta un toque de elegancia"*.
- **Sample prose** is a real publication's voice: a magazine writer, a textbook author, a
  catalogue editor. It must read as if a person with that job wrote it, with facts, names,
  places and numbers, and without the phrases above.

**Write the Spanish natively.** Do not translate the English sentence by sentence, and use
the site's vocabulary so search and the docs agree:

| English | Spanish | English | Spanish |
|---|---|---|---|
| callout, box | recuadro | running head | cabecera |
| opener | apertura | folio | folio |
| heading | título | kicker | antetítulo |
| standfirst, lead | entradilla | drop cap | capitular |
| baseline grid | rejilla base | gutter | medianil |
| column rule | filete de columna | column and a half | columna y media |
| side column | columna lateral | float | flotante |
| caption | pie | bleed | sangre, sangrado |
| crop marks | marcas de corte | front matter | preliminares |
| part divider page | portadilla de parte | table of contents | índice |
| hyphenation | separación silábica | widow, orphan | viuda, huérfana |
| chip | chip | swatch | muestra de color |
| spread | pliego, doble página | recto, verso | página impar, par |
| design slot | ranura (de elementos) | free slot (for floats) | hueco (libre) |

The docs name their sections with *encabezado* ("Estilos de encabezado"); the Cookbook says
*título*, which never clashes with *cabecera*, the running head. The `heading-*` features list
the docs' wording among their Spanish aliases, so both find them.

Spanish typography applies: `¿…?`, `¡…!`, « » quotation marks, the em dash (—) for
dialogue, the decimal comma.

## 10. Registries

`cookbook/_registry/*.json` hold the bilingual vocabularies the site, the CLI and the tests
share. Each file starts with a `"$comment"` that explains it; the loader ignores `$` keys.

| File | Holds | Keyed by |
|---|---|---|
| `taxonomy.json` | parts, chapters, genres, outputs, levels, the write-up headings | fixed ids |
| `features.json` | about 150 user-facing features: label, definition, search aliases, group, docs anchor, research ids, optional detect rules | kebab-case id |
| `apis.json` | exported engine symbols → docs section | symbol name |
| `config.json` | top-level config keys → docs section | key |
| `questions.json` | the reader questions Q01–Q185, how/why, index form, theme, gap | `Qnn` |
| `gaps.json` | what Postext does not do, with aliases and the workaround; a gap the engine closes keeps its entry with `fixedIn` (the version), so the questions and the older-pinned recipes that name it still resolve, but the site no longer offers it as a gap or gives its recipes the Workaround badge; a recipe that pins that version or a later one takes the id out of its `gaps` (the lint fails it) | kebab-case id |
| `warnings.json` | every engine, parse and Sandbox warning: label, cause, fix | warning kind |
| `gotchas.json` | shared pitfalls, tied to a feature and to the engine follow-up that would retire them; one the engine fixes keeps its entry with `fixedIn` (the version) and a body that tells the old behaviour as past: a recipe that pins an older engine still lists it, under a "fixed in postext X" kicker, and a recipe that pins that version or a later one no longer shows it nor is found by it | kebab-case id |
| `collections.json` | featured recipes and curated reading paths | kebab-case id |

**Rules.** Ids are permanent: never rename one a recipe uses. Every text field has non-empty
`en` and `es`. A `docs` anchor names a doc slug and the exact text of one of its h1–h3
headings in each language; the registry test resolves it with the docs' own slugger and
fails when a heading is renamed. A new Sandbox warning kind fails the test until
`warnings.json` explains it. Use the ids that exist before adding one; when a recipe
needs a new feature or pitfall, add it in the same pull request, in both languages.

Run `pnpm exec vitest run src/lib/cookbook` from `apps/web` after any registry change.

## 11. Capture and checks

`pnpm cookbook capture` composes each edition, serves it with an import map that pins the
released engine, opens it in Chrome (below), waits for
the module to settle and the fonts to load, verifies, then paints every page with the
engine's own renderer and writes the files atomically. A failure writes nothing to the site
(`--preview-dir` still gets its PNGs, so you can see what failed). Each edition runs in a
browser window of its own, and every step of the run is named: one that never answers fails
within the recipe's timeout as `harness step <name> of <slug> <lang>`.

**WOFF2 on an older engine.** postext-pdf up to 1.49 decodes WOFF2 through esm.sh's wawoff2,
whose decoder no longer answers in a page (#1092). The import map also sends that module to a
shim over the decoder postext-pdf 1.50 ships (`WAWOFF2_IMPORTS` in `scripts/cookbook/shim.ts`,
#1093), so `--engine npm@x.y.z` and `--sandbox-only` (which runs each recipe on the release its
capture records) finish their PDFs on any release a recipe uses. `COOKBOOK_ESM_CHECK=1 npx vitest
run src/lib/cookbook/shim.test.ts` asks esm.sh how each of those releases imports wawoff2 and
fails when the map misses one.

**The Chrome of a capture.** The pages are what a reader's browser lays out, so the capture and
the Sandbox check run on a current Chrome: `COOKBOOK_CHROME` when set, else the newest Chrome for
Testing in Puppeteer's cache when it is 152 or newer, else the Chrome installed on the machine
(`apps/web/scripts/cookbook/chrome.ts`). An older one is refused. Chrome does not shape text
alike from one release to another, and the engine measures with the browser's shaping: since a
canvas has a language (`ctx.lang`, Chrome 136) a run of digits is shaped in a script and a
language where it had none, and Google's cuts of the Noto CJK families answer with other glyphs
(`locl`: in Noto Serif SC and JP the digits go from 471–562 units to 550 each and the ellipsis
from 1000 to 900, as Latin text of a language the font has no forms for); Fira Sans lost the
kerning of a digit before a full stop, a comma or a hyphen between Chrome 131 and 152. The
recipes captured on the Chrome for Testing 131 that had sat in the cache laid out on 152 and 154
with ten editions broken at other words and eleven set to other widths, on every machine (#746).
`capture.json` records the release (`chrome`), and a run on another one says so. Two limits of the
engine remain, and a recipe cannot route around them: a pen measures in its page's language
(`<html lang>`, the edition's) and the Sandbox's layout worker in none, so a Chinese or Japanese
page (`zh`, `ja`) of a recipe set in Noto Serif SC or JP measures its digits, quotes and dashes
otherwise than the Sandbox does; and the PDF shapes Chinese in the font's default forms.

**One version of a font package.** The kit and the Sandbox ask jsDelivr for
`@fontsource/<family>@5/…`, a name that moves: jsDelivr resolves it for each URL on its own and
keeps each answer for days, so after a release of a package the style sheet and the files of one
family come from two or three versions. @fontsource/noto-sans-tc 5.3.1 (2026-10-11) cut the
family anew (102 of its 105 files with another `unicode-range`), and a 5.3.0 style sheet beside
5.3.1 files left characters of the headings and running heads of ten recipes in no file: a font of the system set
them, with every other check green, since a line is as long in any CJK face. The capture and the
Sandbox check fetch each such URL from one exact version of the package, the one its range names
when first asked (`pinnedFontsourceUrl` in `apps/web/scripts/cookbook/net.ts`; `--refresh-net`
asks again). A reader's browser still gets what jsDelivr answers.

**What a recapture keeps.** With the same sources (the source hash), each kind of file is
judged on its own, whatever release the run used:

- **Pages, card and social image** stay when the layout hash and the file names are the same
  and every published page is within rendering noise of its committed image. Equal bytes pass
  at once; otherwise both images are decoded and compared in cells of 8 × 8 px, and the page
  stays when no cell's mean difference in a channel is over 12 of 255 (`PAGE_DIFFERENCE` in
  `apps/web/scripts/cookbook/lib/probe.js`, with the measurements it was set on: another
  Chrome's glyph edges stay under it, a word painted one pixel bolder does not).
- **The PDF** stays when its bytes are the same. The capture dates a PDF the day its recipe
  was written (`created` in `recipe.json`, at 00:00 UTC, through `renderToPdf`'s `date`), so
  the same pages give the same file; a pen that sets a `date` of its own keeps it, and a run
  on a postext-pdf before 1.28.0 (`--engine npm@1.27.1`), which has no such option, gets a new
  PDF every time.
- **The bundle** stays when its bytes are the same, or when a run on another release than the
  recorded one reads the committed bundle back as the pen's documents (the C33 comparison, on
  the committed bytes).

`engine`, `chrome`, `capturedAt`, `hash8` and the timings in `capture.json` name the run that
wrote files and change only when one is written; the run's line says which (`PDF written,
images and bundle kept`). On the recorded release the rest of `capture.json` (detection,
diagnostics, alt text) still follows the tooling.

**The bundle in the Sandbox (`pnpm cookbook sandbox`).** C33 reads a bundle back with the
pen's engine and the pen's fonts. The Sandbox does not have the pen's fonts: it asks Google
Fonts and Fontsource for each family by name and sends the files to a layout worker. Four
defects lived on that path with every capture check green (a bold drawn by the browser, one
family's failed request costing every family its faces, a bundle keeping one configuration
of several, a configuration that changed when stripped), and each showed as a warning the
Sandbox raised and the pen did not. So the `sandbox` entry of `capture.json` also records
what the Sandbox may give back: `chapters`, each chapter's pages, layout hash (`hash`, the
one C33 compares: every line with its box, to half a pixel) and lines hash (`lines`: the
pages, the blocks and the text of every line in their order, with no box) as the bundle
reads back, and `warnings`, the warnings of the pen's builds the bundle holds, kind and what
each names, left out when there are none. `--sandbox-only` writes them without touching a
picture.

The two hashes are there because the Sandbox did not measure with the files a pen measures
with. The kit loads the static cuts Fontsource serves (`<family>-latin-400-normal.woff2`);
up to #757 the Sandbox's loader asked Google Fonts for the whole weight axis and got the
variable file. At a master of the family the two give the same advances; between masters the
static cut has them rounded to the font's units and the variable file does not (Nunito Sans
400: 64 of 74 glyphs up to half a unit apart; Source Serif 4 at 600: up to 1.2). A line of
body text came out a few hundredths to a few tenths of a pixel wider or narrower, the layout
hash rounds every box to half a pixel, and a width near the half fell on either side. On the
334 editions captured on 1.28.1 the Sandbox gave another layout hash for 134: 127 with every
line the same, 7 (five recipes) with two to eight lines broken at another word. Since #757
the loader declares Fontsource's static cuts, in the order the kit declares them, and the
334 editions come back with the recorded layout hash. The lines hash stays for a family the
loader still takes from Google's style sheet (one Fontsource has no files for, a weight
between two cuts of a variable family): it tells a line set to another width from one broken
elsewhere.

`pnpm cookbook sandbox` lays the bundle out with the Sandbox package's own functions
(`packages/postext-sandbox/src/headless/layOutBundle.ts`: the bundle read as a project
import reads it, the font steps of a preview, every chapter through the layout service and
its worker, each continuing the one before) and compares:

- **Failures**: the bundle does not open, the layout throws, the page or the worker reports
  an error, nothing comes within the timeout, or the Sandbox raises a warning that is not in
  `sandbox.warnings`. For a `fontFallback` the line names the family's faces on the page and
  in the worker, which is where the four defects were read.
- **Warnings, failures with `--strict`**: another chapter count, another page count, or, on
  the release `capture.json` records, other lines than `sandbox.chapters` (`lines`): a line
  broken at another word, a line more or fewer, a block on another page. A pull request that
  moves lines on purpose cannot capture the recipe again before its release, so on the
  working tree these only warn; on a site (`--site`) they fail.
- **Notes**: the recorded lines under another layout hash, which is the same page set with
  another build of its faces. The line names the families the Sandbox took from a variable
  file (since #757 only those it has no static cuts for).
- A chapter recorded with no `lines` (a capture from before them) and another layout hash
  warns, strict or not, and says to capture with `--sandbox-only`: the layout hash alone
  cannot tell a line that moved from one set to another width.
- An edition whose `capture.json` has no `sandbox.chapters` yet is compared on its page
  total, and its warnings are printed as notes.

The network goes through the capture's cache (`apps/web/.cache/cookbook-net/`), with Google
Fonts allowed for this command only: pens stay barred from it. Two workflows run it:
`cookbook-sandbox.yml` on pull requests that touch the Sandbox, the engine or the Cookbook,
and `sandbox-probe.yml` on the deployed site after each release.

**Tested with.** A run on a newer release that finds every edition of a recipe unchanged
writes one record, `verified: { postext, postextPdf?, chrome, at }`, and nothing else: the
newest release on which the committed pages, PDF and bundle are still what the pen gives. The
site prints it as the release the recipe was tested with (`lib/cookbook/tested.ts`); the
tombstone under the pages keeps `engine`, the release that laid out what is pictured. A run
that writes a file removes the record (the files then say it themselves), and so does
`--sandbox-only` when it rewrites a bundle; a run on a release that is not newer, a run of
some of the editions and a local-engine run leave it alone. `--verify` writes these records
and no file.

The capture also writes the document it pictured as a `.postext` bundle, `<slug>.postext`
in each edition's folder, which the recipe page's Open in Sandbox button loads. The button
opens the page's own edition (the Chinese page reads `zh/<slug>.postext`); from a language the
recipe has no edition in, the Sandbox falls back on English and Spanish, Spanish first for
Catalan. The pen's
own engine writes it with `createBundle`: the markdown (or the chapters of a `buildBundle`
book), the configuration, the resources and the files they name, and the card as its
thumbnail. Drawings go in as SVG; photos keep the bytes they were decoded from; font files
go in only when the pen built its faces from bytes (Fontsource families travel by name).
The build's `continuation` (an excerpt that opens on page 58, a verso, in chapter 4) travels
as the bundle's `start` (#695), so the Sandbox opens on the same page side, folio and chapter
number. A pen on an engine that writes no `start` keeps its page numbering (moved into
`page.pageNumbering`) and loses its page offset and heading counters; pin a release that
writes it. The bundle's locale is the edition's language, unless the document names a
language of its own that names the built-in resource types otherwise ("Figure 3.1" on the
English page of a document whose `config.locale` is `ar-MA`): then it is the document's. The
bundle's configuration names the document's language: a pen that names none (neither `locale`
nor `bodyText.hyphenation.locale`), or only the default patterns, which `createBundle` drops,
gets the language its pages were set in written as `locale` (`en-us`), since the Sandbox reads a
document without one in the reader's interface language and would hyphenate an English text with
Spanish patterns. The run notes it; a recipe does better to name its language itself, in each
edition (`locale: t({ en: 'en-us', es: 'es' })`). Some things cannot travel:
a print master handed only to `renderToPdf` stays behind, and an interactive recipe gives the
Sandbox its document without its controls. The run lists each of these as a `sandbox` note. Files in the
bundle carry a fixed date, so the same input always gives the same bytes. A bundle that
cannot be written (a resource whose file the pen never registered) fails the edition.

**A recipe in several languages is one book.** Once every edition has its bundle, the
capture puts them together with the working tree's engine (`scripts/cookbook/editions.ts`,
#1209): the settings every edition shares, `locale` aside, become the book's general settings
(`createBundle`'s `sharedConfig`, the engine's `commonConfig`), and each edition keeps only the
fields it sets otherwise, merged over them field by field when read. Each edition's folder
gets that book with its own language first, so `#recipe=<slug>&lang=<lang>` opens it in
`<lang>` and the Sandbox's Design panel offers "All languages" or that language alone. Every
edition of the book is read back and compared with the bundle the pen wrote for it
(chapters, configuration without its defaults, resources by the bytes of their files, start,
title); one that differs stays out of the book and the run notes it. That happens to an
edition whose resources differ in more than their wording or artwork (a map whose labels
are mirrored for Arabic), and to editions whose bundles name the same language (the English
and Spanish pages of a novel set in Arabic both write `ar`): of those, the edition whose page
is in that language stays. A book of one edition is the pen's bundle as written.

**A bundle carries one configuration.** A capture whose `capture.doc` lists several builds
chained with `continuation` (the articles of one publication) makes a book of them, a chapter
per build, and the Sandbox lays every chapter out with the book's configuration. Builds set
with different configurations (the Japanese original of a manga beside this edition's
lettering, one text in four citation styles) therefore do not share a bundle: it holds the
builds whose configuration equals the kept build's, compared as a bundle stores it (the
engine's `stripConfigDefaults`, keys in any order, functions aside). `capture.sandbox` names
the kept build: `first`, `last` or an index from 0 into the `capture.doc` list. Left unset it
is the first, and the run warns of every build it left out; set, the run only notes them.
Pick the build the recipe is about (a re-lettered comic keeps its lettering, `"last"`), and
set it too when the first is the right one, so the warning does not stay. The pages, the card
and the PDF still show every build. The `sandbox` entry of `capture.json` records the choice
(`keep`) and, when the bundle holds fewer pages than the capture counts, how many (`pages`);
the field is not part of the source hash, so changing it takes `--sandbox-only`.

**The bundle is read back (C33).** Once written, the same bytes are opened by the pen's
engine (`openBundle`) and laid out as the Sandbox lays a book out (`buildBundle`: the
bundle's own configuration, each chapter after the one before it, the faces the pen loaded).
Each chapter is compared with the document the pen built from the same source: its page
count, its layout (every block, line and running head with its place on the page, pages
counted from the document's first) and its warnings. Any difference fails the edition and
names the first line that differs, so what Open in Sandbox shows is what the recipe page
shows. The failure also names its cause when laying the chapter out once more finds it:
with the build's own `continuation`, which a bundle written by an engine without `start`
does not carry (a chapter number that restarts, a first page that changes side under
mirrored margins, a blank page added before a spread), or with the configuration as the pen
wrote it, and then the top-level keys the
bundle stores otherwise (a value `stripConfigDefaults` drops where it is not a default, or
`resourceTypes` in the bundle's language instead of the document's). Neither comes from the
pen's own code: report the failure, and never edit a bundle by hand.

The read-back compares the language too, which the layout cannot show: the pen's engine sets a
bundle that names no language in English, as it set the pen's document, while the Sandbox fills
in the interface language. C33 fails a bundle whose configuration names no language, and one
that divides its words with other patterns than the pen, or with hyphenation switched the other
way.

After a tooling change, `--sandbox-only` rewrites the bundles without recapturing the pages:
it runs each pen on the engine its `capture.json` records and warns when the layout no
longer matches the published pages.

**Failures** block the write: script errors or timeouts (C1), console errors not listed in
`expect.console` (C2), failed or disallowed network requests (C3), nothing built (C4), layout
warnings not in `expect.warnings` (C5; with the index's warnings and the content warnings on how
the text is set: `arabicMarksExceedLeading`, `unbreakableWordOverflow`, `joiningScriptLetterSpacing`, a side box or float set on a page after the text or on no page (`afterText`, `unplaced`), a `:::columns` group too narrow or with an unknown `flow` (`columnsTooNarrow`, `columnsFlowUnknown`), a face measured in a fallback or synthesized (`fontFallback`), and every comic warning
but `comicUnknownSpeaker`: `comicPanelLetterbox`, `comicBalloonOverflow`, `comicPanelCount`…), a layout that did not converge (C6), parse issues
(C7), unknown directives (C8), unknown style ids (C9), unknown references that print "?"
(C10), unregistered images (C11), faces used but not loaded, or a CJK face setting characters
whose files were not loaded when the layout ran (C12; an Arabic face counts the same way, so a weight the arabic block did not load fails it),
characters that no loaded file of their family holds (C36, below),
PDF errors (C14), a tainted canvas (C15), "undefined" or "NaN" printed (C16), the default
skin (C17), empty pages (C18), missing credits (C19), over budget (C20), a build over
4 s (C21; the one build of `buildDocumentWithFonts` starts with nothing measured), and, for an `epub` output, no EPUB written before the module settled, or a file
that `readEpub` cannot read back in its own layout (C30; the writer's `missingFont` and
`missingImage` reports are warnings), for a `scorm` output, no SCORM package written before
the module settled, or a package an LMS could not import as written (C42: the zip has no
`imsmanifest.xml`, declares another SCORM version than the pen asked for, has no SCO, lacks the
launch page of a SCO or a file the manifest names; the writer's reports are warnings), and a config value the engine could not use as written
(C31, from `doc.configWarnings`): a character grid or a side column cut to what the page holds
(`cjkGridClamped`, `sideColumnPercentClamped`), a numbering format or `numerals` value it does
not know (`unknownNumberFormat`, `unknownNumerals`), a value outside a setting's choices
(`unknownConfigValue`) and a key no heading setting or paragraph style has (`unknownConfigKey`).
Each sets a page other than the one the config claims; a recipe that shows one on purpose lists
its kind in `expect.warnings`. A design text that keeps the book's text instead of placeholders
(`contentInConfig`, #849) is a warning: move the text into the Markdown, or list a title, a journal
name or a brand line in the config's `checks.contentInConfig.allow`. A formula the maths engine could not set fails too (C32): it prints as
a small red box and takes the room of one, so the pages after it are not the recipe's. The line
names the formula, its page and MathJax's message, one line per message. A Sandbox bundle that
does not lay out as the pen's documents fails as well (C33, above): another page count,
another layout, a warning the pen's builds did not raise, another hyphenation language, or no
language named. A justified line set ragged fails too (C34): where the word spaces of a line
would stretch past 3× their width the engine leaves the line short and raises a `raggedLine`
warning, and the check names up to five of them with their page and the stretch they would have
needed (`p. 3 4.1× “Marrow Mutual will pay”`). Reword the copy or give the line a break it can
take; a recipe that means the line accepts a count with `capture.expect.raggedLines` (part of
the source hash, so the recipe is captured again). `capture.json` records the count as
`diagnostics.raggedLines`.

**The weight of a book of paintings (C20).** The pages a visitor sees are the rendered webp of each
page, so an illustrated book weighs what its pictures cost on the page, however small the asset
files are cut: nine pages of a children's textbook whose map, openers and photo strips are
paintings come to 1.3 MB, and the map spread alone to 370 KB, against a default of 0.9 MB for nine
pages. The default stays for every other recipe (a warning at 0.9 MB, 0.1 MB more for each page
past nine, a failure at 1.4 MB) because a dense text page weighs about 100 KB whatever it says.
A recipe whose pages are paintings states the weight it means to publish, in megabytes, as
`capture.expect.imageMb` (above 0.9, at most 2): the capture then raises no warning up to that
figure, fails past it, and says so when the figure is not needed (the edition is inside the default
budget) or is more than 15 % above the weight. The cards work the same way: `card.webp` and `og.jpg`
aim for 90 KB, `card.480.webp` for 35 KB, and a recipe whose card is a painted spread states what it
means to ship with `capture.expect.cardKb` (`{ "card": 110 }`, each figure above the aim; a failure
past it). Both keys are part of the source hash, so the recipe is captured again when they change.
The figure is the largest of the sample editions, since one value serves them all. A budget that
counted the pictured area of each page was left out: the area a page paints is not what the webp
costs (a flat colour wash is cheap, a watercolour of the same size is not), so only the bytes of the
render say what the page weighs.

**No character from a font of the system (C36).** A character that no loaded file of its family
holds is set by the browser in a font of the reader's machine: another on macOS, Windows and
Linux, with other widths, so the lines a reader gets are not the published ones, and the PDF
draws the font's `.notdef` glyph in its place (postext-pdf's `missingGlyph` warning, C25). The engine's `fontFallback` warning is raised for a face that did not load, not
for a character its files lack, and a file's `unicode-range` says what the file may be asked for,
not what it holds, so the capture asks the browser: every character of the pages is measured in
its face followed by a blank font built for the purpose (`blankFont` in
`apps/web/scripts/cookbook/lib/probe.js`: every code point, one empty glyph of a known advance),
twice, with two advances. A character whose width follows the blank font is in no file of the
family; a combining mark is measured on the letter it stands on; a character of emoji
presentation is counted when the system's colour font takes it whatever the family holds. The
check names the face, the characters with their code points and where the first one stands
(`Source Serif 4 400 sets → U+2192 (p2 paragraph)`). Load the
file of the family that holds the character (`kitSubsetsFor` adds latin-ext and greek, `loadCjkFonts`
and `loadArabicFonts` the files of a script), set it in a family that has it, or write another
character: a list bullet `▪` or `■` becomes `•`, `km²` becomes `km^2^`. One case is accepted,
with `capture.expect.systemFont` (a string of marks, part of the source hash): a mark the engine
sets by itself and no text face holds, which today is the task box `☐` of a `- [ ]` item. The
recipe's write-up then says, among its pitfalls, that the box is drawn by the reader's system. A space other than the word space (no-break, thin, ideographic) that a face lacks is
no failure: the browser sets it from the face's own space.

**Composed pages (C37–C41, `pnpm cookbook bench`).** A recipe whose Markdown declares a
composed page (`::::page{template=…}`) is held to more than the checks above, in every sample
edition, before it is published:

- **C37, the warnings it may not raise.** No `frameOverflow` (content cut at a frame's foot),
  no `tocGroupSplit` (a contents block cut between columns), no `contentInConfig` (the book's
  text kept in a design), none of the composed pages' source warnings (`templateUnknown`,
  `slotUnknown`, `slotEmpty`, `pageFenceLength`) and none of the page templates'
  configuration warnings (`frameStyleUnknown`, `frameAnchorUnknown`, `frameChainLoop`…). Each
  fails, whatever `expect.warnings` says, and the line names the frame, the template, the page
  and the proposals of the warning (`to fit: let its text shrink to 85 %; or raise maxHeight
  to 62 mm`). On a recipe without composed pages a `tocGroupSplit` is a warning, and
  `contentInConfig` stays C31's.
- **C38, the stress test** (`--stress <factor>`, 1.3 in the bench). Each edition is laid out
  again with every paragraph, heading and list item made longer by the factor
  (`apps/web/src/lib/cookbook/bench.ts` `stretchMarkdown`): its own plain words repeated next
  to themselves and spread along it (`familia familia`, `这是一个例子这是一个例子`), never inside a
  fence line, an attribute block, an inline directive (`:chip[…]{…}`), a link, a reference,
  code, maths, HTML, a table, front matter or a comic's raw body, so the markup and the language
  stay as they were. A note per composed page says what it did, from its reflow log: `p. 1
  (tema-cajas) rearranged: dinero grew 8.7 mm; gasto moved down 8.7 mm`, `goes on: continues
  texto → resto of seguido on p. 2 (cp0:resto)`, `fits as it was`. Where the log is silent (a
  frame with an `auto` height and no `minHeight` declares no height, so it never grows in the log
  and what is anchored to it never moves), the note compares each frame's box with the same page
  of the run on the text as written: `entradilla 6.2 mm taller than as written; col-1 moved down
  6.2 mm from where it was as written`. A frame the longer text pushed off the page fails too,
  where the template had it inside: past the foot, the head, the left or the right edge of the
  type area (`frame "row" was pushed 3.2 mm past the right edge of the type area`), or, on an
  edge where the template already put it outside the area, past the bleed. On a spread the limits
  are those of the sheet of two pages, so a band across the spine is judged against the outer
  edges and not against its own page. A warning the longer text raises fails, except a
  `frameOverflow` whose proposals carry values, which is a warning that names them (the
  copy-fitter's next move); one with no such proposal fails. A stretched run that throws, does
  not converge or builds nothing fails too. The first note says how much longer the text came
  out (`33.5 % longer, 1198 → 1599 characters`).
- **C39, the approved pages** (`--compare`; the bench always compares). The approved
  reference is the committed capture of the same sources. The run's layout hash is compared
  with the recorded one, and every published page is decoded beside its committed image and
  compared in cells of 8 × 8 px, as a recapture judges them: a page with a cell whose mean
  difference in a channel is over `--max-diff` (12 of 255 by default) differs. A difference
  fails on the engine `capture.json` records, or with `--strict`; on another engine (the
  working tree, a newer release) it warns, since a layout moved on purpose is captured again
  after its release. `--no-pixels` compares the layout hash alone: Chrome on Linux paints
  glyph edges otherwise than on the machine the captures were made on, while the layout comes
  out the same. With no capture of these sources, a note.
- **C40, the source map.** On an engine with the source map (`sourceAt`, `elementsForSource`,
  #857), every element a composed page's fence laid out (frames, blocks, lines, labels, the
  design text that shows a page attribute) is clicked inside, and `sourceAt` must bring back
  the same element, or one of its level whose Markdown range holds its text. Each element not
  found fails, named with its page, level, id and first words. Clipped elements, the facing
  half of a spread and turned frames are passed over. On an engine without it, a note: the
  check starts when the pinned engine has it.
- **C41, the configuration.** Under 1 MB of JSON, for every recipe: it is what the Sandbox
  loads and what a reader copies. `--hash-warn` turns a layout hash that differs into a warning: CI runs the bench on Linux, whose Chrome measures text by fractions of a pixel differently from the machine the captures are made on, so only the capture machine fails on it.

`pnpm cookbook bench` runs all of it: with no slug, every recipe whose Markdown declares
composed pages; each edition run and checked as a capture checks it (C1–C36), then C37, C40,
C41, the comparison (C39) and the stress test (C38). It writes nothing. The bundle in the
Sandbox stays `pnpm cookbook sandbox`'s (C33, above). `cookbook-sandbox.yml` runs the bench on
every pull request that touches the engine, the Sandbox or the Cookbook, on the working tree's
engine and with `--no-pixels`, first on the published recipes and then on the bench's own
fixture: a topic page of three tabbed boxes in Spanish, English and Catalan
(`apps/web/src/lib/cookbook/fixtures/recipes/composed-bench`, set with the stand-in template
for page 8 of a school book that the engine's tests use, `COOKBOOK_RECIPES_DIR` pointing at its
folder). A recipe that breaks any of these checks fails the pull request. After each release,
`sandbox-probe.yml` runs the bench again on the engine just published.

**Sample languages.** A recipe may have an edition in any of the ten site languages
(`sample.locales`, a `content.<lang>.md` for each); the comics have all ten. The lint wants a
content file for every listed language and composes and lints each edition, the capture runs
each one, and the site shows each language its own edition, Spanish for Catalan when there is no
Catalan one, English for Portuguese, French, German and Italian, else the first listed.

**Notes** are printed and kept for whoever fits the copy. C35 lists the paragraphs the engine
set one line shorter to take up a runt with negative tracking (`VDTBlock.runtFix`), most
tracked first, with their page, the amount and their first words:
`2 paragraphs set a line short with tracking (worst −10‰, the cap): p. 4 −10‰ “…”`. A paragraph
at the cap (`bodyText.maxRuntTracking`) reads tight beside its neighbours: cut or add a few
words there and it sets without tracking. `capture.json` records `diagnostics.runtFixes`
(`count`, `tracked`, `worst`) when a paragraph was fixed.

**Warnings** go into `capture.json` for the reviewer: blank-page cascades (C22), near-empty
pages not listed in `expect.nearEmptyPages` (C23), loose lines over 2 % (C24; a Chinese,
Japanese or Korean line is loose when it needed more than half an em between its characters
and ends short, `cjkLoose`, and one is enough), characters a PDF recipe's faces cannot set
(C25: outside Fontsource latin and not covered by a CJK face the `cjk` block loaded, an
Arabic face the `arabic` block completed, or the latin-ext or greek file the kit loaded for
the face that sets them; or reported missing by postext-pdf), a hero with too little picture or display type (C26), a
primary feature whose detect rule did not fire (C27), a level two steps from the suggested
one (C28), a page count outside `expect.pages` (C29), a `fontFamily` written as a CSS font stack,
which the engine sets in its first family (C31, `fontFamilyStack`), a config warning of a
kind the capture does not know yet (C31), and builds of another configuration left out of the
Sandbox bundle by a recipe that names none in `capture.sandbox` (`sandbox`).

A right-bound book (`doc.binding: 'right'`: `page.binding: 'right'`, or a binding left to
`'auto'` in a document whose text runs right to left or is vertical) records
`binding: "right"` in `capture.json`: the card, the light table, its lightbox and the contact
sheet lay each spread out mirrored, and ← turns to the next spread. The binding is read off
the document the pen built, so an Arabic book needs no setting beyond its `locale`; its
resolved direction counts as the `direction` key for feature detection, as its binding counts
as `page.binding`.

Treat warnings as questions the reviewer will ask. Fix them, or explain in the pull request
why they are right.

## 12. Review

1. **Start from a request or the roadmap.** Open a *Recipe request* issue, or pick an
   uncovered question or planned recipe from `pnpm cookbook coverage`.
2. **Scaffold and iterate.** `pnpm cookbook new <slug> --chapter <id>`, then
   `pnpm cookbook dev <slug>` beside your editor.
3. **Get to green.** `pnpm cookbook lint <slug>` silent; `pnpm cookbook capture <slug>`
   without failures; `pnpm exec vitest run src/lib/cookbook` (from `apps/web`) passing.
4. **Look.** Open the captured pages at full size and the card at card size
   (`--preview-dir`), in both editions. Read both write-ups aloud once.
5. **Open a pull request** with the recipe folder and its generated
   `apps/web/public/cookbook/<slug>/`, the card and one spread as images, the questions it
   answers, and any capture warning you kept, with the reason.
6. **Reviewers check four things:** the pages against the design bar (§6); the code (the
   answer region is the technique, comments say why, own lines within limits); both
   write-ups (native language, the template, *why* over *what*); licences and credits.
7. **Publication.** The reviewer sets `"status": "published"`; the curator adds the recipe
   to collections (`featured`, reading paths). A published recipe must be captured against
   the npm release (`capture.engine.source` is `npm`).

When the engine changes behaviour, recipes are recaptured with `--check` first; a changed
page is either a regression to report or a recipe to update (`updated` bumped).

## 13. For AI agents

Follow this procedure exactly; do not skip steps because the output "looks right".

1. **Read** this guide, `cookbook/_template/` and two published recipes of the same chapter.
   Read the docs sections your features link to (`features.json` → `docs`).
2. **Choose ids, never invent them.** Pick `chapter`, `genres`, `outputs`, `features`,
   `answers`, `gotchas` and `explainsWarnings` from the registries. If something is truly
   missing, add a registry entry (both languages, a resolving docs anchor) and say so in the
   pull request.
3. **Plan the pages before the code.** Write down each physical page (page 1 is a recto
   unless `continuation.pageIndexOffset` makes it a verso; a spread is `[verso, verso + 1]`
   with the verso on an even book page), what sits on it, and which page is the hero.
4. **Write the sample** as a real publication, within 2,500 words per file, in every sample
   language. Quote the frontmatter. Credit anything you did not write.
5. **Write the pen** from the template: keep the banner, the section order and the markers;
   put the technique in `#region answer` (10–40 lines); keep own code within the level's budget (120 / 180 / 250 lines; generated artwork goes in a `#region art` and does not count);
   cite gotchas in comments; list every face in `FONTS`.
6. **Run** `pnpm cookbook lint <slug>` and `pnpm cookbook capture <slug> --preview-dir <dir>`
   and **look at every page image**. Iterate until there are no failures and every warning
   is fixed or justified.
7. **Write `en.mdx` and `es.mdx`** last, from what the pages show; same excerpt
   regions in the same order; native Spanish with the vocabulary in §9.
8. **Self-review** against §6 box by box, and against §7.
9. **A Chinese, Japanese or Korean recipe** also lists the `cjk` kit block, loads its faces
   with `loadCjkFonts` after `loadFonts` (the text face with the sample, each other voice
   with the text it sets: headings, quotations), gives `renderToPdf`
   `cjkPdfProvider`, writes `config.locale` out (`'zh-Hans'`, `'zh-Hant'`, `'ja'`), shows
   a right-bound book with `showBook`, and meets §6's Chinese or Japanese variant. The lint
   fails a Japanese text (mostly sentences with kana) under a Chinese or Korean tag. When it needs an unreleased feature it is a preview draft
   (§3): `pnpm cookbook lint <slug> --engine local`, `pnpm cookbook dev <slug> --engine local`.
10. **An Arabic recipe** lists the `arabic` and `book` kit blocks, loads its faces with
    `loadArabicFonts(FONTS, markdown)` after `loadFonts` (every weight the pages set in Arabic
    listed in `FONTS`), gives `renderToPdf` `arabicPdfProvider`, writes `config.locale` out
    (`'ar'`, `'ar-EG'`, `'ar-MA'`…), shows the book with `showBook`, and meets §6's Arabic
    variant. The lint fails Arabic text with no Arabic face loaded, a mostly Arabic sample
    whose `locale` is not an Arabic-script tag, and a PDF without `arabicPdfProvider`; a
    Latin recipe that quotes Arabic lists `arabic` and keeps its own `locale`.
11. **A recipe with composed pages** (`::::page{template=…}`) also passes
    `pnpm cookbook bench <slug>` (§11, C37–C41) in every sample edition: no `frameOverflow`,
    `tocGroupSplit` or `contentInConfig`; with the text 30 % longer each page rearranges or
    goes on, and any warning carries a proposal with a value. Read the per-page notes of C38
    and fix the template (`fit`, `maxHeight`, `next`), never the stress factor.
12. **A developer recipe** (chapter `cms`) follows §1 *Developer recipes*: one technique of the
    integration API, a real document laid out in a design of its own, `capture.card:
    "screenshot"` on the tool's container, no bundle. Look at the card PNG: it must show the
    tool with real pages in it, not an empty or half-painted container.

**Never:** leave the default skin; pin engine versions; fetch from hosts outside the
allowlist; use NC/ND content or unlicensed pictures; use `Math.random()` or the clock; put
a text-only page on the card; claim a feature works when the recipe shows a workaround;
change another recipe's `number` or slug; edit generated files by hand.
