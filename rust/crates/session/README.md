# Postext sessions for C, Python, Node and WebAssembly

Use [postext-engine](../engine/README.md) or the [Rust SDK](../../../packages/postext-rust/README.md)
for borrowed native data, cancellation tokens, custom providers and progress.
This crate translates a small set of commands for callers that cannot borrow Rust
types. Each handle owns a document, its current composition and its caches. No
layout rule lives in a binding. The session interface is opt-in during migration.
The defaults of the JavaScript packages and of the Python command client are unchanged.
`postext` can also [lay out with a session](#pages-for-the-renderers-of-postext) when
a program asks for it.

With `capabilities().unknownConfigKeys`, call
`session.unknownConfigKeys(config)` from TypeScript or
`session.unknown_config_keys(config)` from Python to inspect a proposed
configuration before loading fonts. Omit the argument after opening to
query the selected edition. Both calls leave the current revision intact.
The check is limited to keys with a known vocabulary. See
[the Rust contract](../engine/README.md#review-settings-in-memory) for
path formats. A composed document also reports these messages through
`diagnostics` and content preflight. The isolated check does not alter
either report.

## Build from this checkout

From `rust/`, using the pinned toolchain and lockfile, build just the artifact
you need. The C and WASM builds use the default `ffi` feature.

```sh
cargo build --locked --release -p postext-session --target wasm32-unknown-unknown
cargo build --locked --release -p postext-native --features session
cp target/release/libpostext_native.so /tmp/postext-session.node
cargo build --locked --release -p postext-session
```

Linux produces `target/release/libpostext_session.so`. Use `.dylib` on macOS and
`postext_session.dll` on Windows. The N-API binary has the same platform naming
rules with `native` in place of `session`. Copy it to a file ending in `.node`.
The WASM file is `target/wasm32-unknown-unknown/release/postext_session.wasm`.
It imports nothing. Compile it once and instantiate it on each worker. A worker
owns its own sessions and can pass copies of pages or binary results back to the UI.

For a module to publish, use the script. It takes the pinned toolchain only
and leaves the names of local folders out. With `--repeat` it builds two
copies of the sources from nothing and fails when the bytes differ.

```sh
node rust/scripts/session-wasm.mjs postext_session.wasm --features idml-import --repeat
```

For a composition-only session, run
`node rust/scripts/session-wasm.mjs editor.wasm --layout` from the repository
root. For the API and layout worker in the 2.x package use
`node rust/scripts/session-wasm.mjs postext.wasm --web` with Binaryen
133 (`wasm-opt` and `wasm-split` on PATH). It produces `postext.wasm`
and `postext.wasm.writers.wasm`. Install the two files from the same
build together. The npm build names the latter `postext-writers.wasm`.

Use `await SessionLibrary.fromPackage()` to reuse the installed instance.
Once per instance, `await session.loadWriters()` attaches publication
code to the existing memory and function table. A host that supplies the
two files can pass its matching writer bytes or compiled module instead.
Use only trusted modules. The build identifier detects a stale pair and
does not authenticate its origin. Before attachment `writersPending` is
true and `formats` is empty. A failed transfer can be retried. Reading
pages or editing during the transfer needs no new session. Fully linked
publication builds accept the same call as a no-op. A layout-only build
rejects it with `unsupported`.

`raster` adds CPU image codecs, `course` adds SCORM, `bundled-fonts` embeds
offline faces and `press-profiles` embeds the ICC catalog. `session-full` opts
into these on the add-on. The default artifacts include no automatic font
search. Use project faces from an archive or register font bytes explicitly.
Query `capabilities` on the module you actually load. Shipping, version selection
and trust of shared libraries belong to the embedding application.

## TypeScript

The independent `postext/session` entry accepts either an in-memory WASM
module or a session-enabled N-API add-on. The caller chooses how to load it.

```ts
import { SessionLibrary } from 'postext/session';

async function read(module: WebAssembly.Module, book: Uint8Array) {
  const library = await SessionLibrary.fromWasm(module);
  const session = library.session();
  try {
    session.open(book);
    const {pages} = session.compose();
    const first = session.page(0, true);
    const html = session.export('html');
    return {pages, first, html};
  } finally {
    session.close();
  }
}
```

For Node, use `new SessionLibrary(require('/absolute/path/postext-session.node'))`
instead of the WASM constructor. For Markdown, call
`session.registerFont(bytes, {family: 'EB Garamond'})` before `open`.
Use `openProject` for virtual paths including `preset.json` and all resources.
The [types](../../../packages/postext/src/session/types.ts) describe the public
projections. `request` also exposes protocol operations without convenience methods.

## Python

Use `postext.session` with an explicit path. This optional adapter loads the
library via the standard library's `ctypes`. It never invokes a command.

```py
from postext.session import Library

def edit(path, roman):
    library = Library(path)
    with library.session() as session:
        session.register_font(roman, family="EB Garamond")
        session.open("One word here.", config={"layout": {"layoutType": "single"}})
        initial = session.compose()
        change = session.edit(0, 0, 3, "Two", revision=initial["revision"])
        return change["damage"], session.line(0, 0, 0), session.export("epub")
```

A `SessionError` has a stable `code` and explanatory text. Always close
on the creating thread using a context manager or `finally`.

## C, ownership and protocol 1

Use the [C header](include/postext.h) and [complete example](examples/session.c).
Build the following from the repository root on Linux or macOS.

```sh
cc -std=c11 -Irust/crates/session/include rust/crates/session/examples/session.c \
  -Lrust/target/release -lpostext_session -Wl,-rpath,"$PWD/rust/target/release" -o /tmp/read-postext
PATH="" /tmp/read-postext docs/examples/open-bundle/lantern.postext
```

1. Require `px_version() == 1`. Call `px_new()` on the owning thread. Zero
   signals failure. A nonzero handle is local to this library instance, thread
   and, for Node, execution environment. Never pass a handle across them.
2. Encode a UTF-8 JSON object such as `{"version":1,"op":"open"}`. Append
   any binary payload with no separator, length prefix, encoding or terminator.
   A control header may contain up to 16 MiB. Total input and output limits are
   512 MiB each. Project, decoder and export budgets apply independently.
3. Call `px_prepare(handle, total_bytes)`. Check for null, initialize all
   requested bytes and stop using the input pointer before dispatch. The
   library owns all allocations. No untrusted address or destructor crosses
   into Rust.
4. Call `px_call(handle, header_bytes)` exactly once per preparation.
   Zero returns UTF-8 JSON, 1 returns binary data, 2 returns JSON with `code`
   and `message`, and 3 means no active request. On 3, discard the response.
   Codes are machine-readable. Messages are for diagnosis and may change.
5. Borrow `px_len(handle)` bytes from `px_data(handle)` only until the next
   prepare, dispatch or close on that handle. Length zero is valid, including
   for an empty source slice. JS adapters use offsets and must reacquire
   `memory.buffer` after a call that could grow it, even on another handle.
   Both high-level adapters copy binary results so they survive later calls.
6. Call `px_close(handle)` to release everything on the owning thread. It
   returns 1 for a live handle. Further requests cannot revive that handle.

Protocol 1 preserves operation names, required fields, units and status codes.
Clients must ignore additive fields and discover optional formats at runtime.
A breaking change requires a new protocol number. This interface is distinct
from the PVDT archive and from the internal kernel ABI. Calls are synchronous
and non-reentrant. Use a worker for long work. Revision guards prevent stale
commits. They cannot interrupt a running call. The native Rust API exposes
cooperative cancellation and progress while composing or exporting.

### Cancel a long job

Protocol 1 has no command to cancel. Give each job that may be cancelled a
worker of its own, and end the worker.

```ts
const worker = new Worker(jobUrl, { type: 'module' }); // opens, composes, posts the result
cancelButton.onclick = () => worker.terminate();
```

| Host | What ends a job | When |
| --- | --- | --- |
| WASM in a browser or a Node worker | `worker.terminate()` | At once, in the middle of the call |
| Node add-on in a worker | `worker.terminate()` | When the call returns. No result is delivered, and other threads are not held up |
| Python, C | End the process of the job. A thread cannot be ended | At once |
| Rust | A `CancellationToken` given to `compose_with` of the [engine](../engine/README.md) | At the next check |

The sessions of the worker, their fonts and their memory go with it.
Sessions of other workers and of the page are not touched, even of the
same module. A cancelled job leaves nothing to continue from: start another
worker. Keep a session that a reader edits out of the workers that you may
end. To check a build of either kind:

```sh
node --expose-gc rust/migration/session-cancel.mjs postext_session.wasm --browser
cc -shared -fPIC -o trim.so rust/migration/trim.c   # Linux with glibc
LD_PRELOAD=$PWD/trim.so node --expose-gc rust/migration/session-cancel.mjs postext-session.node --trim
node --expose-gc rust/migration/session-cancel.mjs postext-session.node --pools
```

### Memory of a long session

Edits do not add to the memory of a session, and closing it gives all of
it back. WebAssembly memory never gets smaller, but the next session uses
what a closed one left. The caches that new text fills have limits. The
largest keeps the widths of 262,144 words at most: with a new word in each
of 1,000,000 edits the module stays under 90 MiB. `session-memory.mjs` checks
both.

```sh
node --expose-gc rust/migration/session-memory.mjs postext_session.wasm
node --expose-gc rust/migration/session-memory.mjs postext_session.wasm 1000000 --new-words
```

A native host frees everything too, but its allocator can keep the pages. The
engine composes long books on several threads, and glibc and macOS hold the
pages that those threads leave empty for the next job. After eight cancelled jobs of
5,000 pages on macOS, 22 MB were allocated in a process that showed 4.4 GB.
More jobs use the same pages. A server on glibc that needs them back at once
can call `malloc_trim(0)`. `MALLOC_ARENA_MAX=1` does not give them back.

### Retained compact archives

A library reporting `compactVdt: 1` accepts a saved PVDT v1 document
whether or not a source document is open. The archive has an independent
lifetime. Opening validates the full frame and indexes the pages, blocks
and fields. It requires the two top-level arrays. It does not interpret
custom properties or verify every editorial reference. The archive keeps
one private copy of the input because the request buffer is writable.
Default compact budgets apply, including 256 MiB of input, 16,777,216
logical values and nesting depth 96.

```ts
import type { NativeSession } from 'postext/session';
import { decodeCompactValue } from 'postext';

function savedPage(session: NativeSession, data: Uint8Array, page: number): unknown {
  if (session.capabilities().compactVdt !== 1) throw Error('PVDT unavailable');
  const { archive } = session.openCompact(data);
  try {
    return decodeCompactValue(session.compactPage(page, archive));
  } finally {
    session.closeCompact(archive);
  }
}
```

In Python call `info = session.open_compact(data)`, then
`page = session.compact_page(0, info["archive"])` for the binary value.
Release it with `session.close_compact(info["archive"])`. A new successful
open replaces the previous archive. A failed one leaves it usable. The
session-local archive number is required even for close. Check it on any
delayed work. It is independent of the source revision. Closing the
session also discards its archive.

| Command | Arguments | Result |
| --- | --- | --- |
| `openCompact` | Raw document payload | JSON archive number, version, checksum flag, byte length, counts of pages, blocks, strings, floats and delta integers |
| `compactInfo` | `archive` | The same statistics |
| `compactPage`, `compactBlock` | `archive` and zero-based `page` or `block` | One PVDT v1 value with its own pools and checksum |
| `compactField` | `archive`, `field` | One top-level PVDT v1 value, including extensions |
| `compactDocument` | `archive` | Entire document rebuilt as checksummed PVDT v1 |
| `closeCompact` | `archive` | JSON null |

Use `decodeCompactVdt` for the rebuilt document and `decodeCompactValue`
for a selection. The latter returns `unknown`. Check its shape before use.
A page can reference blocks in the original document. Request those blocks
with the same token. An expired token, absent entry or invalid archive
returns the `archive` error code. Insufficient decode budget returns `limit`.
The first `compactDocument` call rebuilds the tree and checksummed
encoding. Repeated calls copy that immutable result. A byte-identical
input needs no second retained buffer. Requests for individual entries
do not force this rebuild. The raw `postext/session` entry remains independent of the JavaScript
document builder. Only the optional value decoder above imports `postext`.

### Pages for the renderers of `postext`

A library reporting `documentTree: true` writes the composed book as the
`VDTDocument` that the canvas, HTML, PDF and EPUB renderers of `postext`
read. The configuration is not in it. Give it to `nativeDocument`.

```ts
import type { NativeSession } from 'postext/session';
import { nativeDocument, renderToHtml, type PostextConfig } from 'postext';

function html(session: NativeSession, config: PostextConfig): string {
  session.compose();
  return renderToHtml(nativeDocument(session.documentTree(), config));
}
```

| Command | Arguments | Result |
| --- | --- | --- |
| `documentTree` | Optional `revision` and, with `pageDocument`, a zero-based `page` | The book as one PVDT v1 value. For a selected page, its document header and just that page, with its original number and coordinates. Does not advance `treeChanges` |
| `pageTree` | Zero-based `page`, optional `revision` | One page as a PVDT v1 value |
| `treeChanges` | Optional `since`, optional `revision` | The book as `documentTree` writes it, where each page that is as in revision `since` is only its number |

In Python call `session.document_tree()`, `session.page_tree(0)` and
`session.tree_changes(since)`.

`treeChanges` is for a reader that keeps the document between edits. The
first call has no `since` and gives the whole tree. A later call gives the
revision of the last reading. The answer then has `moves`, a list of
`{at, delta}`: in the pages kept, a place in the source from `at` on, in
UTF-16 units, is now `delta` further, for each move in order. An answer
without `moves` is a whole tree. That happens after an edit of a fence, of
attributes or of the number of blocks, in a book of several chapters,
after more than 1,024 edits, and when `since` is not the last revision
read.

`NativeLayout` of `postext` does all of this from the arguments of
`buildDocument`. It keeps its fonts from one document to the next, and
sends a new state of the same document as an edit. It reads the changes of
the tree and keeps the pages that they leave out.

```ts
import { SessionLibrary } from 'postext/session';
import { NativeLayout, nativeObstacle } from 'postext';

const layout = new NativeLayout(await SessionLibrary.fromWasm(bytes));
layout.registerFont(font, { family: 'EB Garamond', weight: 400 });
if (!nativeObstacle(content)) draw(layout.document(content, config));
```

The layout worker of `postext` does the same out of the page:

```ts
import { createLayoutWorker } from 'postext/worker';

const worker = createLayoutWorker();
await worker.registerFonts(faces);
const doc = await worker.build(content, config, { onStats: (s) => console.log(s.engine, s.engineReason) });
```

In the 2.x distribution this loads the packaged module automatically.
In a 1.x reference build, pass
`{ engine: 'native', sessionWasm: '/postext_session.wasm' }` to compare
against the checkout engine. The worker can use TypeScript as a fallback
only in that checkout. Its `engineReason` then identifies the refusal.
The installed engine reports an unsupported document or a module failure
to the caller. It can substitute a bundled font if a face is missing.
Register the actual font files for matching layout. Scores need the music
engine, which the worker starts by itself (`initMusicEngine` for a
`NativeLayout`). See the [outstanding cases](../../migration/STATUS.md#in-the-layout-worker).

A library reporting `closeDocument: true` can open one document after
another. `session.closeDocument()` keeps the registered fonts. The
`metadata` of `open` has the fields that the front matter leaves out.

### Editing a page

When `capabilities().editingLayout` is true, pass `editing: true` to `open`
or `openProject`. In Rust, use `Document::into_editing(true)` before composing.
This is a view of the same manuscript. It retains typed spaces and blank
lines without adding them to the printed measure. Each line's optional
`hangingSpaces` gives the number of unprinted spaces and their advance.
The line's source map includes those spaces. Shuffled exercise answers
keep their original positions in the chapter.

Open the document again to switch views. The option belongs to the session
and is never written to the project. Omitting it selects normal publication
layout. A caller using an older module can check the capability first.

### A chapter of a longer book

A host that lays out a book one chapter at a time opens each chapter as a
project. The manifest has its `start`, and the file `book.json` has what
the rest of the book gives to it. A library reporting `bookContext: true`
reads this file from the staged files of a `project`. The name is reserved:
the file is not a part of the project, and `bundle` leaves it out. A
document opened without it takes all of this from its own chapters.

```json
{
  "outline": [
    {"kind": "heading", "level": 1, "title": "Bees", "number": "1", "numbered": true,
     "listed": true, "anchorId": "bees", "headingSource": 0,
     "pageIndex": 6, "pageLabel": "3", "pageFormat": "decimal"}
  ],
  "citations": {
    "items": [{"id": "ada", "type": "book", "title": "On clocks"}],
    "nocite": [], "issues": [],
    "clusters": [{"items": [{"id": "ada"}], "mode": "parenthetical", "noteIndex": 1}],
    "local": [0], "placed": false, "last": true
  },
  "glossary": {"entries": [{"id": "pdf", "term": "PDF"}], "used": ["pdf"]}
}
```

Each member has the form that `postext` gives to a chapter, and a member that
is absent is read from the document. Unknown fields are ignored.

| Member | Type of `postext` | What it gives |
| --- | --- | --- |
| `outline` | `OutlineEntry[]`, all the chapters in order | The rows of `:::toc`, of lists of figures and of `:::index`, `:::solutions{scope=book}` and the names of references. An entry has `kind`: `heading`, `part`, `resource`, `anchor`, `indexMark` or `exercise`. `pageIndex` is the page of the book, from zero, and is absent when it is not known yet |
| `citations` | `CitationContext` | The works and the citations of the whole book in their order. `local` and `captions` say which are of this document. The list of works goes after it when it is `last` and no chapter has placed it |
| `glossary` | `GlossaryCarry` | The entries of the book, and in `used` those that an earlier chapter introduced. `marginFootnotes` is not read |
| `laterPageIds` | `Record<string, number>` | A named page and the zero-based number of the next chapter that has it |
| `storyJumps` | Continuations from the same build | The sender's `pendingJumps` with the host's chapter numbers and a staged file per entry |

With `storyJumps: true` a host can take a tree's `pendingJumps` and open
another session for the receiving chapter. Set `fromChapter` to the sender's
number and set `chapter` to that number only if absent. Move `native.source`
to a separate chapter file after the receiving chapter, in array order.
Keep the other fields intact. Stage the same fonts and resources. The extra
files supply measurement context only. A call to `placeInBook` cannot change
the staged files. Open a new document when a transfer changes. The receiving
tree reports the original `sourceChapter` on each transferred fragment and
lists the places of entries under `carriedOutline`. Never persist these
transient files as extra chapters of the user's book.

The contents of a longer book point at pages that the document does not have.
Those rows have a null `target` in `contents`, and `bookPage`. EPUB, Word and
the other manuscript formats take the outline and the citations of the document
itself, and the glossary of the book.

`placeInBook` changes the start and the context of an open document, with a
library reporting `placeInBook: true`. It takes the current `revision` and
an optional `start` as the manifest has it, and its payload is a new
`book.json`. An absent `start` or an empty payload removes the one before. The
reply is a summary with `composed`. When nothing that the chapter prints is
another, as after an edit that only moves the titles of other chapters
in their text, `composed` is false and all the pages are the same. The revision
is one more, or the same if the document already had that place. A failure
leaves the document as it was. Ask for `treeChanges` after it as after an
edit.

```ts
session.request({ op: 'placeInBook', revision, start }, new TextEncoder().encode(JSON.stringify(book)));
```

### Requests

All indexes start at zero. End positions are exclusive. A `position` contains
`chapter` and either `utf8` (bytes) or `utf16` (code units), measured in the
original chapter. An offset splitting a scalar is an error. When both forms are
supplied they must agree. Coordinates are physical page pixels at the document
DPI with an upper-left origin. Rectangles are `[x,y,width,height]`. A run's
`bytes` indexes UTF-8 in the displayed line. A glyph's cluster indexes UTF-16
in that line. Its source offsets are UTF-16 relative to the owning block.
Glyph origins are relative to the line origin. Use `caret` and `select` for
source geometry, including visual reordering.

| Operation | Inputs and result |
| --- | --- |
| `capabilities` | Version, compiled formats, limits, font and profile features. `build` names the sources and the features that the library was compiled from, in 16 hexadecimal digits: two libraries with the same `build` lay out the same |
| `font`, `bundledFonts` | Register a font payload and optional family, style, face index, axes and `unicodeRange`: files of one weight and slant that are split by a CSS range are one face, and a character takes the last file given that has it (capability `fontRanges`). Load bundled faces first if enabled |
| `bundledFallbacks` on open | When the capability of the same name is true, fill missing families with the embedded fonts for this document. Registered families take precedence regardless of case. Closing it retains only the host's registrations. |
| `idmlMembers` | With IDML import enabled, list `documents`, `indd` and `fonts` for the supplied archive bytes |
| `file`, `open` | Stage a virtual file under `name`. Open once using `kind` of `project`, `bundle`, `markdown` or optional `idml`. ZIP bundles and Markdown payloads are detected automatically. Optional `locale` and `config` select the edition and base configuration |
| `formatCsl` | With `style` (catalog ID or XML), `locale` and optional `localeXml`, describe the processor kind, numbering and terms. With `items` and `clusters` in book context form, format all citations, numbers and the bibliography. Optional `ids` restricts the list. Supports `collapseRanges` and `unnumberedNotes`. No open document required. |\n| `wordListBreaks` | Takes UTF-8 text in the payload and returns UTF-16 break offsets. Optional `scripts` preloads ICU lists for `thai`, `lao`, `khmer` or `myanmar`. An empty payload only warms the tables. |
| `formula` | With the `formula` capability, send `tex`, `format` and optional `display`. A [standalone query](#standalone-formulas) returns drawing data, MathML or editable Office Math, without changing a document. |
| `measureParagraph` | With the matching capability, measure literal `text` or parsed `spans` before or after opening a book. Supply `font` (`families`, `px`, optional weight, italic and three emphasis variants), `widths`, `lineHeight` and optional `indents` and `options` as in [ParagraphRequest](../../../packages/postext/src/session/paragraph.ts). Widths include the indent. The last width and indent repeat. Returns lines, their segments, total height and any reusable break positions. The session shares registered faces, discards the measurement cache on font registration and leaves the book and its revision alone. |
| `usesCjkCells` | With the matching capability, pass a UTF-8 payload and optional `vertical` for the page design text classifier. Returns a boolean. |
| `setHyphenationRules` | With the `hyphenate` capability, replace the `settings` for standalone word and paragraph queries. Accepts the hyphenation limits, capital handling and exceptions of a paragraph, plus optional `names` to protect. Pass `{}` to reset. This does not change document styles. |
| `hyphenate` | Pass `locale` and a UTF-8 payload before or after opening a document. Returns a string with discretionary breaks. Set `dictionaryOnly` to ignore overrides and keep the configured limits. |
| `citedNames` | After composition, return the distinct family and literal names in the active reference data, for independent text measurements that keep names whole. |
| `printedExerciseStyles` | After composition, `styles` lists first-use style ids for print, excludes overlays, and is empty for a solutions directive alone. A null value means no added styles. |
| `diagramParse` | Send UTF-8 source with `format` set to `mermaid`, `dot`, `d2` or `plantuml`. Receive `{ok: true, diagram}` or `{ok: false, error, type?, line?}`. An incomplete source can be read before registering any fonts or opening a document. |
| `diagramRender` | Draw a standalone diagram before opening a document. Send a UTF-8 JSON payload with `source`, `format`, `width` in layout pixels, `book`, `diagrams` and optionally `theme`, `lang`, `nudge` and `widths`. Omit `widths` to use registered faces. To measure externally, start with `widths: []`. For each reply `{measure: [{text, face}]}`, append the requested entries with a numeric `width` and repeat until the result is a drawing. No callback runs inside the session. |
| `diagramPreview` | With the matching capability, pass a diagram resource as a UTF-8 JSON payload, a positive `width` in layout pixels, optional `fit` (default true) and optional `revision`. Returns the figure's score and warnings without editing or replacing the current snapshot. |
| `unknownConfigKeys` | When advertised, supply an isolated `config` object, or query the current edition after opening with optional `revision`. Returns ordered `{path, key, suggestion}` records with null for no suggestion |
| `contentInConfig` | With the matching capability, review supplied `config` and optional `metadata` or read the findings of a composed revision |
| `markupNotices` | With the matching capability, read [literal source lines](#literal-source-lines) for the retained revision |
| `lineNotices`, `nameNotices`, `writtenNotices`, `contentsNotices`, `settingNotices` | With `textNotices`, read the [findings of the text and the settings](#findings-of-the-text-and-the-settings) for the retained revision |
| `columnNotices` | With `columnGroups`, read [column group notices](#column-group-notices) for the retained revision |
| `sliceNotices` | With the matching capability, read the nine-slice pictures whose insets do not fit in the retained revision: `element`, `resourceId`, `axis`, `insetsMm`, `availableMm` and `page` |
| `furnitureNotices` | With the matching capability, read the composed pages without a folio or a running head that most pages of their template and side draw: `template`, `elementId`, `slot`, `folio`, `side`, `drawnOn`, `siblings`, `source` and `page` |
| `overlapNotices` | With the matching capability, read the frames of composed pages that cover each other (`frameCovered`) or run past what holds them (`frameOutsideArea`), and the template decoration over their words (`decorationOverlap`) or over other elements it was asked to avoid (`decorationPairOverlap`). `proposals` has the changes that clear the first two |
| `contentNotices` | With the matching capability, read [conversions and empty captions](#content-notices) for the retained revision |
| `mediaNotices` | With the matching capability, read [media findings](#media-notices) for the retained revision |
| `pageDesign` | With `pageDesigns`, read the [page design](#page-designs-and-reading-roles) by `page`, optional `revision` and `glyphs`. A `page` query with `designs: true` includes the same projection |
| `compose`, `summary` | Compose or inspect the retained revision. Return work counters, page and spread counts without walking the entire VDT |
| `spread`, `page`, `fragment`, `line` | Supply the corresponding indexes and any enclosing page and fragment. Set `glyphs: true` for positioned glyphs and runs |
| `readings` | With `rubyReadings`, supply `page`, `fragment`, `line` and optional `revision` to read [one line’s pronunciations](#reading-a-pronunciation) |
| `tabs` | With `tabStops`, supply `page`, `fragment`, `line` and optional `revision` to read [one line’s aligned fields](#reading-aligned-fields) |
| `opening` | With `paragraphOpenings`, supply `page`, `fragment` and optional `revision` to read [an initial or a notice](#reading-or-editing-a-paragraph-initial) |
| `frameTextAt` | With `frameText`, supply `page`, frame `name`, `x`, `y` and optional `revision` to read the fitted lettering under a point |
| `module` | Supply `page`, `name` and optionally `revision` to find a placed or waiting instance |
| `video` | Supply `page`, `fragment` and optionally `revision`. Returns a single video's targets and controls or null on a different kind of fragment |
| `equation` | Supply `page`, `fragment`, `line`, `run` and optionally `revision`. Returns the retained equation and its presentation MathML |
| `block`, `target`, `fonts` | Resolve `chapter` and `block` to source and placements, a destination `key` to a target, or fetch face descriptors. The instances of variable faces come after the registered faces, with their `axes` |
| `hit`, `nearest` | Query `page`, `x`, `y` for an element or the closest text caret |
| `offset`, `caret`, `carets`, `move` | Convert a position, get a caret with optional `affinity`, list a line's stops or navigate with `motion` and an optional goal |
| `select`, `annotation` | Supply up to 4,096 `selections` with `anchor` and `focus`, or `chapter`, `block` and `annotation`. Use `fromPage` and `toPage` to restrict visible geometry |
| `preview`, `edit` | Supply `revision`, `chapter`, `unit`, `start`, `end` and raw UTF-8 replacement text. Preview may return null. Select [positioned glyphs](#preview-positioned-glyphs) with `glyphs: true`. An edit returns a new summary, affected rectangles, removed pages and source changes |
| `placeInBook` | With the matching capability, supply `revision`, an optional `start` and the payload of a `book.json` to put the document in [another place of its book](#a-chapter-of-a-longer-book). Returns a new summary with `composed` |
| `source`, `bundle` | Fetch a chapter's original bytes, optionally sliced by byte `start` and `end`, or save the current book to memory |
| `diagnostic` | Read one finding by zero-based `index`, optionally checking `revision`. Requires `wordDivisions` |
| `caretAt` | Read a text insertion point at `page`, `x`, `y`, optionally checking `revision`. Requires `caretAt` |
| `scores` | When `musicScores` is advertised, list the music scores that wait for their notes: `{format, source, width, staffSize, musicFont, textFont, spacing, barNumbers}`, lengths in pixels of the page |
| `scoreSystem` | When supported, send one Verovio SVG as UTF-8 bytes with `width` in layout pixels, `textFont` and optionally `numbered` (default true) and `items` (default false). Receive `{height, left, svg}` and the requested `items`, or null for an unreadable system. A negative `left` is an overhang. Reads the open book's fonts, or the registered faces before opening a book. Requires no publication module. |
| `engrave` | Supply `scores`, each with `format`, `source`, `width`, `staffSize`, optional `title` and `composer`, and `systems` of `{width, height, svg}`. Compose again to set them |
| `printChecks` | With the matching capability, read findings for the composed revision without returning a tree. Pass `scope` as `office` (only printer margins), `press` (including press checks) or `cmyk` (including separations and optionally a project `profileFile`). The reply has `issues` with chapter UTF-16 offsets when known, `pageIndexOffset` and `pageNumbers`. For each issue use `pageNumbers[issue.pageIndex - pageIndexOffset]` for the printed number. |
| `diagnostics`, `preflight`, `review` | Read layout findings, print suitability, contrast, reference and reading-order checks |
| `exportDiagnostics` | Read publishing diagnostics for the last successful export of the current revision. A failed operation preserves them, a successful edit clears them |
| `epubReport` | When supported, read the weight and delivery report for the last successful EPUB export. Returns null for a different format or no publication |
| `wordScores` | List score requests for the open manuscript before writing an editable document |
| `wordDocument` | Write an editable DOCX with editor chapter and resource identities |
| `wordMap` | Rebuild the private review map and XML parts without writing a ZIP |
| `wordReviewStatus` | Send DOCX bytes to distinguish `"embedded"`, `"lost"` and `"absent"`. This check can run before opening a book |
| `wordRebuild` | Send the returned DOCX with the `wordMap` settings for the original manuscript. Receive rebuilt review data or `null` |
| `wordReview` | Send DOCX bytes and `ids` in chapter order against the current book. Receive proposed updates, comments and edit outcomes. To use a recovered map, supply `review/rebuilt.json` and set `rebuilt` to `true` |
| `wordPrepare` | Hold an editable document and return the preview dimensions and SVG companions |
| `wordPreview` | Supply one PNG payload by zero-based `index` |
| `wordFinish` | Consume the prepared document and return the DOCX bytes |
| `scholarlyFigures` | Prepare the open manuscript and list referenced figure ids in first-use order |
| `scholarlyFigure` | Supply original bytes or RGBA pixels for a zero-based `index` in the prepared list |
| `scholarlyRecord` | Write `jats` or `bits` and return the structured record and companion media |
| `brailleText` | Translate `pieces` using `code` and `grade`. Requires `capabilities.brailleText` |
| `brailleNormalize` | Normalize `text` before translation. Returns a string |
| `brailleWrap` | Wrap `text` with `width`, `first`, `runover` and `hyphen`. Returns an array of rows |
| `braillePages` | Read the logical Braille edition. Requires `capabilities.braillePages`. Supply `pef` for XML, omit it for editable rows and BRF |
| `export`, `companions`, `companion` | Export a `format`, optionally restricting `page` and `region` for page formats. List sidecars by name, MIME type and size or read one by `index` until the next edit or successful export |

An `edit` reply names the changed physical pages in `damage` and gives
a half-open pair `removedPages` for the old pages to discard. For
example, after a book shrinks from 501 to 500 pages, `[500, 501]`
evicts the old last page. `reflow: "publication"` can describe a
change confined to the end of a long book. Consult `statistics` for
the amount of reuse. Source offsets in an unchanged page can still
move. Obtain them from the new revision.

Use `capabilities.manuscriptFormats` when available to discover exports
that work immediately after opening the document. For example, request
`{"op":"export","format":"pef","braille":{"code":"ueb","grade":2,"duplex":true},"metadata":{"date":"2026-03-01"}}`.
The corresponding TypeScript and Python queries are
`exportDiagnostics()` and `export_diagnostics()`. Always surface warnings
about unavailable grades, unsupported symbols and formulas that require
transcription. The BRF and PEF encoders receive explicit dates only.

When `capabilities().epubReport` is true, the `epub` and `epub-fixed`
formats accept an `epub` option. Set `coverFile` to a file staged in this
project and `kindlePanelView` to request Kindle panel navigation in a
fixed-layout comic. With `epubCoverData`, pass `epub.cover` as a
`Uint8Array` to supply a new image after composing. At the protocol
level set `epub.coverData` to true and supply the image in the binary
payload. The image applies only to this export and cannot be combined
with `coverFile`. Omitting both keeps the project thumbnail when
present. When the supplied image is a rendering of page one, set
`coverShowsFirstPage` to true. A fixed EPUB keeps that catalogue image
and links to page one without adding another reading page. A reflowable
book keeps a separate cover. A missing explicit file is an error.
Read `epubReport()`
after export for the compressed size by file type, largest entries,
image changes and delivery estimate. The settings come from
`epubGeneration` in the open project. Its report has the same lifetime
as `exportDiagnostics()`.

```ts
// 'pictures/front.jpg' was included in session.openProject().
const file = session.export('epub', { epub: { coverFile: 'pictures/front.jpg' } });
const report = session.epubReport();
console.log(file.byteLength, report?.byKind.image, report?.delivery.fee);
```

For a switchable HTML file, check `capabilities().htmlVersions`, then
open a project with an ordered list of at least two distinct, declared
variants. The first opens in the reader. Compose the current version,
engrave its scores if needed, then advance. A sequence is read-only.
The session retains its snapshots until `closeDocument()` or `close()`.
An incomplete sequence cannot be exported.

```ts
await session.loadWriters();
session.openProject(files, { htmlVersions: ['teacher', 'student'] });
try {
  session.compose();
  session.nextHtmlVersion();
  session.compose();
  const fixed = session.export('html', { html: { sideBySide: true } });
  const fluid = session.export('html-flow');
} finally {
  session.closeDocument();
}
```

For one HTML version, omit `htmlVersions`. The current composition
supplies the content and the page has no version switcher.

For SCORM, check `capabilities().courseOptions` after `loadWriters()`.
The session takes the selected organization in order. Pass the original
chapter index (starting at zero) and optional half-open UTF-16 range,
including front matter. Omit `end` to take the rest of the chapter.
A nonempty group has only a title and children. Omitting `items` takes
one unit per chapter. An empty selection is an error. The passing score
is a percentage. Zero disables it.

```ts
const course = session.export('scorm', {
  scorm: {
    version: '1.2', layout: 'fixed', passingScore: 60,
    items: [{ title: 'Plants', children: [{ title: 'Roots', doc: 0 }] }],
  },
});
```

SCORM 1.2 limits each menu label to 200 Unicode characters. The writer
shortens longer labels at a grapheme boundary and adds an ellipsis. The
launch data retains the original title. SCORM 2004 keeps both intact.

When `capabilities.brailleText` is true, the three standalone braille
queries work before `open`, without fonts or deferred writers. For example,
`{"op":"brailleText","code":"es","grade":1,"pieces":[{"text":"234a"},{"text":"e"}]}`
returns `{"cells":"⠼⠃⠉⠙⠐⠁⠐⠑","events":[]}`. Codes are `ueb`, `es` and `fr`.
Grades are 1 and 2. The latter uses standing-alone wordsigns in UEB.
A run has either `text` with optional `bold` and `italic` flags, or `cells`
for a pre-transcribed span. A supplied `table` has the `BrailleTable` shape
and applies only to this request. Set `report` to true for ordered pairs of
kind (`untranslated`, `borrowed` or `accent`) and character. Repeated events
are retained. The starting columns in `brailleWrap` are one-based.

The web module also accepts `{"op":"braillePages","lang":"es","braille":{"grade":1}}`
on an open document, with no fonts or print composition. Use the same
command with `"pef":{"identifier":"volume-1","date":"2026-03-01","duplex":true}`
for embosser XML. Both return `title`, `lang`, `settings` and `warnings`.
The first returns `pages` (arrays of Unicode Braille rows) and `brf`.
The second returns `pef` and `pageCount`. Supply `sourceId` to identify an
untitled chapter independently of its temporary file name. Hosts that have
prepared a book-wide citation context in `book.json` can opt into it with
`suppliedCitations: true`. Missing context then produces a configuration
error. Neither variant replaces the sidecars of a prior `export`.

With the publication writers loaded, `{"op":"scholarlyRecord","format":"jats"}`
returns `xml`, `metadata`, `abstractText`, `references`, `warnings` and
`assetIds`. Read the corresponding files by companion index. Use
`"format":"bits"` for books. Both work before composition. `lang`
overrides the language and `omitImplicitTitle` suppresses the title
inferred from a temporary project name. Use `scholarly` for export
settings, as with `export`.

To supply figures from host storage, first call `scholarlyFigures`.
Use `suppliedCitations` on this call if supplying a citation context.
For each available file send `{"op":"scholarlyFigure","index":0,"format":"svg"}`
with the correct index, format and original bytes. For a host rasterization
also set `width` and `height` and send four bytes per pixel in RGBA order.
Finish with `"hostFigures":true` on `scholarlyRecord`. This consumes the
prepared manuscript. Prepare again after editing or opening another book.

IDML consumes the most recent composition. A host that needs all
conditional text should check `capabilities().idmlConditions` and set
`idmlConditions: 'all'` on `openProject` **before** composition. This
applies the same transformation as the native command. Omit the
setting or use `'active'` for the current edition. Combining this
setting with `htmlVersions` fails at open time.

To keep the measured line endings and thread the stories, use
`{"op":"export","format":"idml","idml":{"lineBreaks":"keep","text":"thread"}}`.
The alternative values are `reflow` and `frames`. Set `spreads` to
`auto`, `single` or `facing` and `images` to `embed` or `link`. Other
optional settings are `forms`, `originals`, `inlineObjects` and a
`styleNames` mapping from role to style name. IDML font collection
requires top-level `embedFonts: true`, permission in the descriptor and
editable embedding rights. Use `companions` and `companion` for the
resulting `Links/` and `Document fonts/` files. Unknown settings or
unrecognized values fail before writing. A failed operation retains
the companions of the last successful export. An edit clears them.

Word exports use `docx` for book styles, `docx-semantic` for neutral
styles and `docx-facsimile` for composed pages. The two flow designs
work before composition. By default **the file includes the original
Markdown** for review. Set `word.includeSource` to false for distribution.
For example, send `{"op":"export","format":"docx","word":{"includeSource":false}}`.
This omits the private review data, not the visible content or metadata.
An optional `word.exportId` identifies a review copy. The native writer
derives a deterministic identifier if omitted. The session rejects
unknown Word options and misplaced privacy flags. Check `formats` before
using an older library. All three designs return raw package bytes.

For an editor with its own chapter identities, use `wordDocument` or
`wordMap` after opening the manuscript and loading the writers. For example,
to write one chapter with a persistent id, send

```json
{
  "op": "wordDocument",
  "format": "docx",
  "word": {
    "chapters": [{"id": "desk/one", "title": "Light"}],
    "createdAt": "2026-03-08T10:12:34.125Z"
  },
  "metadata": {"modified": "2026-03-08T10:12:34Z"}
}
```

Use `docx-semantic` for the plain design. Supply one id per chapter.
If present, `createdAt` must agree with the UTC metadata to the second.
For a project with opaque media handles, list them in `word.files` and
stage the corresponding bytes as `word-art/0`, `word-art/1` and so on.
A `word.fonts` plan can include `bindings` (family, weight, italic and
their Word aliases) and `faces` (family, slot and redistribution permission).
Stage prepared TrueType bytes under `word-fonts/0.ttf` and so on. See the
[package adapter](../../../packages/postext/src/word/semantic/index.native.ts)
for the complete exchange, including optional host engraving. Keep the
result of `wordMap` private. Its JSON holds the source snapshot, body,
styles, notes, media count and first fragment index of each chapter.

Applications can also submit the same settings to `wordPrepare`. Read
the SVG companions in the order of the returned `[width, height]` pixel
sizes. An optional `{"op":"wordPreview","index":0}` with a PNG payload
supplies that preview. The session rejects duplicate or malformed PNGs.
Send `{"op":"wordFinish"}` once. The native renderer handles any previews
left open. Prepare again after a document change.

The book and facsimile designs use the session's resolved fonts. The
top-level `"embedFonts":false` option leaves references to installed
families only. The neutral design ignores the embedding option. A face
must allow both redistribution and editable outline embedding. Check
the returned diagnostics before sharing a file.

Review commands can stream a UTF-8 main story of up to 512 MiB and
24 million XML nodes, including a facsimile with many short runs.
Each XML batch still has a 32 MiB limit. A paragraph or table must
fit in one batch. Other archive members retain the ordinary limits.
Status detection alone cannot establish that every story is readable.
Wait for the complete `wordReview` result before applying updates.

The `jats` and `bits` formats work with a manuscript or snapshot. The
optional `scholarly` object accepts `version`, `math`, `references`,
`figureFormat`, `citationStyle` and `assetDir`. `citationStyle: "configured"`
uses the edition's CSL style, citation locators and bibliography order.
The default `"numbered"` preserves the initial session output.
JATS also accepts `tagSet` and `profile`.
Use `companions` and `companion` for figures alongside the XML. Set
`package` to `zip`, `pmc` or `meca` and optionally `packageName` for
a single archive instead. One JATS request can also include a
`scholarly.crossref` object with `name`, `email`, `registrant`, `timestamp`,
`resourceUrl` and optional `batchId`. This yields a local `crossref.xml`
companion even when the main output is a package. No data leaves the process.

TypeScript edits default to UTF-16, Python edits to UTF-8. Both send explicit
units. A failed edit leaves the previous snapshot available. For deferred
edits always send the revision used to prepare the edit. The lower-level
protocol accepts a revision guard on other document queries as well.

The [cross-runtime suite](../../migration/session-diff.mjs) and
[performance results](../../migration/BENCHMARKS.md) describe tested scope
and outstanding compatibility gates.

### Standalone formulas

The `formula` command takes its TeX in the JSON request, up to 65,536
UTF-8 bytes. `display` defaults to false. No document, page, font payload
or earlier label is required. Queries are independent, including two
requests that use the same label. Expand document-specific macros before
calling. A document retains its own settings, revision and label scope.

```json
{"op":"formula","format":"drawing","tex":"x+\\text{ecuación}","em":16,"lineBoxPx":20}
```

- `drawing` takes `em` in pixels from 1e-12 to 1e6. Optional `lineBoxPx`
  and `containerWidthPx` are in [0, 1e8]. The result includes a standalone
  `svg`, the `viewBox`, `paths`, optional `fallbackText`, `widthPx`,
  `heightPx`, `ascentPx`, `depthPx` and `scale`. A letter's `beforePath`
  counts the outlines that precede it. Its `x`, `y` baseline and `em`
  are in view box units. Preserve order for letters at the same index.
  The last index may equal the number of paths, including zero.
- `mathml` returns `mathml` with the source annotation, `labels`,
  `unknownMacros` and `unsupported`. Check these fields before publishing.
  Drawing and markup previews can also supply `error` for incomplete
  syntax. They keep the source visible while the user is typing.
- `omml` requires `formulaOmml` (the `web` or `publication` feature).
  The result is a JSON string containing Office Math. `font` and integer
  `size` are optional. The latter is in half-points from 2 through 3276.
  The font name is limited to 65,535 UTF-8 bytes, with a 16 MiB budget
  for repeated formatting that includes it. The writer rejects a formula
  it cannot represent. The JavaScript compatibility call returns `null`
  on conversion failure.

### Following a named destination

`{"op":"target","key":"fig:map"}` returns the logical block, title,
number and label, or `null` for an unknown name. When the capabilities record
includes `referencePlacement: true`, add `"placement":true` to
also receive `location` as a zero-based `[page, fragment]` and
`pageLabel` as printed. Both are null for a known unplaced target.
Supply `revision` to reject stale lookups. A placed figure can share
its block with a paragraph, so use the returned fragment for jumps.
The [engine guide](../engine/README.md#following-a-reference)
explains label selection and target priority.

### Compact project media

With `capabilities().bundleMedia`, send `"bundleMedia":true` on
`open` in bundle or project mode to apply the compact preset contract.
A missing bitmap or SVG fails with code `resource`. Fix the staged
files and try opening again before composing. Missing files of an
explicit video produce diagnostics. The original preset remains
available for saving. The default continues to accept expanded
editor objects and deferred files.

### Literal source lines

When `capabilities().markupNotices` is true, call `markupNotices` with
the current revision after composition. Each result contains `kind`
(`unknownDirective` or `malformedEmbed`), `name` without punctuation,
`source` (chapter and trimmed line offsets in both encodings) and `page`
(zero-based or null). A stale revision fails. A repair can remove a
notice without changing any media.

### Findings of the text and the settings

With `capabilities().textNotices`, five queries read what an editor
checks before the press. Each takes an optional `revision` and fails for
a stale one. `page` counts from zero, and `source` has both encodings.

- `lineNotices`: `stack`, `citationBreak`, `operatorBreak`, `wordTie`,
  `hyphenLadder` and `lastWordDivided`, with the text of the `lines` and
  `text` or `word`. `edge` is `start` or `end`, and `max` the hyphens in
  a row that the settings allow. Words of a figure or a table add
  `resourceId` and `part` (`caption`, `note` or the `row` and `column`).
- `nameNotices`: a `name` that the book does not declare (figure, style
  or note), a note without a call and captions that a list of figures
  misses. `within` is the figure or table whose words have the name.
- `writtenNotices`: forms that were converted (`sectionBreak`,
  `autolink`, `referenceLink`) and marks of code listings without their
  item (`missingItem`, `orphanItem`, `noList`, `mixedNumbering`,
  `outOfOrder`, `lineOutOfRange`), with `language` and `number` or
  `line`.
- `contentsNotices`: groups of the contents parted between `columns`,
  with the `title` of the group.
- `settingNotices`: settings that the layout reads in another way:
  `kind`, `path`, `value`, the value `used` and, for a misspelt word, a
  `suggestion`.

### Column group notices

Check `capabilities().columnGroups` before calling
`session.columnNotices(revision)` in TypeScript or
`session.column_notices(revision=revision)` in Python. A stale
revision fails. The response is an array of opening fence ranges
(`source` in both encodings) with a zero-based `page` or null.
`columnsFlowUnknown` includes the supplied `value`.
`columnsTooNarrow` includes `columns` and the available `widthPx`
per slot. A continued group is checked once. These checks are
independent of the resource inventory.

### Content notices

When `capabilities().contentNotices` is true, the revision-checked
`contentNotices` request returns conversions of a Markdown table
or picture and empty numbered captions. Each item contains `page`,
`source` in both encodings and `resourceId`. A `gfmConverted` item
has `construct` set to `table` or `image`. An `emptyCaption` item
has `label` with the normalized printed words. It is also present
in `mediaNotices`. Request either inventory for that check.

When `capabilities().calloutOverflow` is true, an unsplittable
callout in running text can produce a `calloutOverflow` finding.
Its `source` covers the whole box. Its `page`, `columnIndex` and
`overflowPx` locate the last fragment and its excess in layout
pixels. This is part of `diagnostic`, `diagnostics` and the
`content` requested with preflight. The content inventory above
remains a separate query. An earlier build may report only
`frame-overflow` or move part of the box onto another page.

### Media notices

When `capabilities().mediaNotices` is true, the revision-checked
`mediaNotices` operation returns an ordered list. No media file,
page JSON or full VDT is transferred. A missing capability means
that a client cannot query the list on that build.

~~~ts
if (session.capabilities().mediaNotices) {
  for (const item of session.mediaNotices()) {
    if (item.kind === 'resourceMoved') {
      const printed = session.target(item.resourceId, true)
      console.log(item.page, item.emptyMm, printed?.location)
    }
  }
}
~~~

Every record has `kind`, `resourceId`, `source` and `page`. The
source has a zero-based chapter with half-open UTF-8 and UTF-16
ranges. Page numbers here are zero-based. The first mention can
be a reference or the resource line itself. A tail without a body
destination can have a null page.

| Kind | Where to inspect | Extra values |
| --- | --- | --- |
| `rotateIgnoredVertical` | First mention in vertical text | |
| `videoWithoutPoster`, `videoWithoutUrl` | First mention | |
| `videoUrlInvalid` | First mention | `url` preserves spelling |
| `emptyCaption` | Printed caption | `label` |
| `resourceMoved` | Column the inline object left | `emptyPx` and `emptyMm` |

A single resource can have both an address problem and no poster.
Use the media list once for all six kinds. Two of these kinds
can also appear as vertical layout diagnostics. In Python the
method is `session.media_notices(revision=...)`. The default
revision in each client is the last one committed by the session.
A stale revision fails with `stale-revision`.

### Word divisions and interactive review

When `capabilities.wordDivisions` is true, the lines returned by
`page`, `fragment`, `line` and `preview` can carry `wordDivided`
(`syllable` or `character`), `hardHyphen`, `wordOverflow` and
`numberOverflow`. Absent flags are omitted. These are available
without glyph data. A hyphenated line can finish at a free slash
with no division warning. Only an emergency division reports the
kind. A number can exceed the measure without a division.

A summary reports the current count without resolving all the
findings. For a virtualized review use `diagnostic` with `index`
and `revision`. The item has the same code, severity, message,
source and page as the corresponding entry in `diagnostics`.
The extra `line` is either `{page, fragment, line}` or null for a
finding that has no associated line. The result is null past the
end of the list. An edit may replace the item at the same index.
Repeat delayed queries against the new revision. For a full
report request `preflight` with `includeContent: true`. The extra
`content` array is exactly the current `diagnostics` response.
Print diagnostics, issues and the critical flag retain their
usual meaning. A consumer of an older engine can still request
`preflight` and `diagnostics` separately.

Use `caretAt` when its capability is present to choose the
insertion point inside a text block. It returns null outside
editable blocks. The physical page coordinates include frame
rotation. In the space beside a short line, `hit` may return the
fragment, `caretAt` selects the edge on that row and `nearest`
can return a different line. Use the latter to drag a selection
beyond the bounds of the text.

### Folios and page ids

Use `index` for a physical address, `number` for the logical value and
`label` for the printed string. An empty label is valid. The optional
`numberFormat` records the effective series. A directive with a new
starting value sets `numberingRestart` on the first occupied sheet.
A composed opening sheet can have an authored `id`. A literal label
sets `explicitPageLabel`, even when it happens to equal the running
number. Clients reading older protocol 1 modules can use `label` and
leave these extra fields unspecified.

An inserted page carries either `blankForForce: true` (a separator
after the preceding material) or `blankForParity: true` (alignment of
the following page). A page can have no text and neither flag. Read
the resolved lines of `decorations` for the running title or number.
They can change on an earlier alignment page when a title is edited.

### Composed sheets and views

On a composed sheet the `page` response includes `composed`. Read
`template`, `configPath`, `first`, `last`, `attrs` and `attrSources`
for the authored design and exact chapter coordinates. `index` is
the fence ordinal in the chapter. `continuation` counts the extra
sheets for that fence. The zero-based physical page is still
`page.index`. A two-page spread has `half` and `facingPage`.

`frames` retains empty slots as well as occupied ones. `paintOrder`
and `readingOrder` are indices in that array. To read each story
once, skip frames whose `ownerPage` differs from `page.index`.
`continuedFrom` and `continuesTo` contain both the chapter and
the local ID, or null. IDs belong to one revision.

Use `rect` for an unturned frame and `bounds` for its rotated
envelope in the requested page. The surface paths and the label
and title in `panel` use `transform`. For text in the owner's
fragment range, apply the fragment's own transform followed by
`offset`. This translation is zero on the original. Clip the result
to the requested page's `bleed`. `contentTransform` is the frame's
mapping including the fit scale. Avoid applying it a second time
to a transformed fragment.

`columns` and `fragments` are half-open ranges in `ownerPage`.
A repeat shares its owner's content. It can be inspected with a
single fragment request. In TypeScript, with a composed session and
a visible page number, the following loads just one fragment.

```ts
const sheet = session.page(pageIndex);
const frame = sheet.composed?.frames.find(f => f.name === 'band');
if (frame && frame.fragments[0] < frame.fragments[1]) {
  const ink = session.fragment(frame.ownerPage, frame.fragments[0], true);
  console.log(ink.lines[0]?.text, frame.offset);
}
```

Hits and windowed selections on the repeat carry `ownerPage` in
addition to the visible `page`. Use the owner to resolve a fragment
or a caret. Apply the visible frame's translation to draw its
caret. A run's `chip.kind` distinguishes a label from a swatch.
These fields are additive in protocol 1. Consumers of older modules
should allow absent frame metadata and chip kinds.

### Hit test a label or a title

Check `capabilities().frameText` before using `frameTextAt` with
a protocol 1 module. Pass the page point after the screen or canvas
transform has been removed. The engine deals with the frame's turn
and the text fit. The query checks one named frame. An empty corner
of a rotated advance box, absent frame or empty page returns null.
An invalid page or stale revision raises an error. Read the stored
frame order if several frames overlap.

```ts
if (session.capabilities().frameText) {
  const hit = session.frameTextAt(pageIndex, 'body', x, y, session.revision);
  if (hit) {
    drawOutline(hit.bounds);
    if (hit.source) {
      const { chapter, start, end } = hit.source;
      selectSource(chapter, start.utf16, end.utf16);
    }
  }
}
```

`field` is `label` or `title`. The label has line index 0. Title
indices begin at 0 and can change on each revision. All lines in a
title refer to the whole attribute value without quotes. Its source
range is null if the design supplies the text. In Python the lookup
is `session.frame_text_at(page, "body", x, y, revision=revision)`.
Use `start["utf8"]` and `end["utf8"]` on encoded chapter bytes for
an edit in byte units. A client can issue this request without
transferring any page or glyph arrays.

For the protocol 1 `page` reply the tab, title and surface are
already fitted. Multiply each by `frame.transform` once. The native
Rust API borrows unscaled panel lines and uses
`frame.content_transform` for their lettering. The two paths map
the same physical positions.

### Read an instance or continuation mark

Check `capabilities().composedModules` when a client may load older
protocol 1 builds. On a composed page, `modules` lists only the
instances assigned to this sheet. `pendingModules` counts the ones
waiting for a later row. Treat both fields as empty when absent.
Ask for one instance by effective name using `module`. This works
for a waiting row as well as a visible one. A name already consumed
on a previous sheet returns null. A page outside the document returns
`invalid-position`.

```ts
const card = session.module(pageIndex, 'card[2]', session.revision);
if (card) {
  console.log(card.source, card.attrSources.tab);
  if (card.rect) console.log(card.rect);
}
```

`source` spans the module fence and its contents. Attribute ranges
exclude quotation marks. Each range gives the original chapter and
both byte and UTF-16 offsets. `rect` is physical and page-local.
`flowRect` is the logical rectangle of the design, shared across
both sides of a spread. The two rectangles are null for a waiting
instance. In Python the equivalent call is
`session.module(page_index, "card[2]", revision=session.revision)`.

On a frame, `markBoxes` groups the generated `marks` lines into
incoming and outgoing notices. Each box gives an `incoming` flag,
its original `bounds` and the half-open `lines` range. The final
printed label can change the number of lines. Paint at the returned
origins and baselines using the owner's `contentTransform` and any
facing offset. These marks have no editable source range.

### Following a contents entry

With `capabilities().contentsEntries`, the `page` and `fragment`
operations include an optional `contents` record on a navigation
fragment. To identify a generated item within a revision use
its block, generated kind and ordinal together. A continuation
shares that identity. The three addresses serve different purposes.

- `fragment.block` and `fragment.source` identify the authored
  directive. A divider can map to an insertion point.
- `contents.target` and `contents.source` identify the heading
  or part that supplied the entry. Both offset units are available.
- `contents.destination` gives the placed block, page and fragment,
  or `null` when the target is absent. A part with no separate
  opening page can direct the reader to a subsequent block.

```ts
const item = session.fragment(page, index);
const to = item.contents?.destination;
if (to) {
  const heading = session.fragment(to.page, to.fragment);
  // Read heading.bounds and apply heading.transform on the target page.
}
```

Read all addresses on the same revision. After committing an
edit, query the row again before navigating. `level` is zero for
parts. The number, title, optional subtitle and label are separate
strings. With glyph detail a run with `leader: true` repeats the
decorative pattern from the composition. Paint these glyphs.
Their byte range and clusters are empty in logical text, so never
insert a string of repeated characters into the reading layer.

### Query one video

When `capabilities().videoArtwork` is true, use
`session.video(page, fragment, revision)` in TypeScript or
`session.video(page, fragment, revision=revision)` in Python.
Both wrappers default to the current revision. Retain the revision
of the page from which the fragment index came to reject stale
queries. A different kind of fragment returns null. An invalid
location returns `invalid-position`.

The reply matches `VDTResourceVideo`. It includes player policy,
optional play mark and printable symbol and, when available, the
landing address, the service embed address and a local playback
file ID. The image file on the regular fragment remains the poster.
Overlay rectangles are relative to the visible poster, and matrix
rows contain no quiet zone. This single-object query is the only
one that expands a video's QR into row strings. Reading it never
invokes a media service or decodes the movie.

### Reading equations and tables

Check `capabilities().equations` before using this extension with older
protocol 1 binaries. A summary or edit reply never includes the glyph
array or the presentation trees. Use the line or a visible page.

```ts
const page = session.page(0, true);
for (const [f, fragment] of page.fragments.entries()) {
  for (const [l, line] of fragment.lines.entries()) {
    for (const [r, run] of (line.runs ?? []).entries()) {
      if (!run.equation) continue;
      const { tex, source, mathml } = session.equation(0, f, l, r, page.revision);
      console.log(tex, source, mathml);
    }
  }
}
```

In Python the equivalent call is
`session.equation(0, f, l, r, revision=page["revision"])`. An invalid
address, including an ordinary text run, yields `invalid-position`.
Recording the page revision prevents a delayed query from selecting a
different equation after an edit.

`run.equation` includes the resolved TeX, labels, diagnostics, display
flag, intrinsic width, height, ascent, depth and scale. The six-element
transform maps the view box into the current drawing group. Apply the
enclosing fragment transform once. Read the actual advance from the run.
Where the equation belongs to a source paragraph, `source` includes both
delimiters. A generated line or a resource field has no such chapter
range. Use the local glyph offsets and the owning object there. Only
the explicit equation request materializes MathML.

A drawn task marker has a `taskBox` with RGBA color, outer bounds,
outline centerline, stroke width and an optional three-point tick.
Apply the enclosing fragment transform and the facing-page offset.
The line carries the checkbox character as text and has no glyphs.
Explicit character markers have ordinary glyph runs. A protocol 1
client can still read the text from older binaries.

`letterSpacing` is separate from justification tracking. On table lines,
`cell` holds the logical row and column. The table retains its stroke,
stroke width and rule pattern. Booktabs rectangles are in paint order.
The cell's zero-based `sourceColumn` addresses the original row array
and may differ from the logical column after a span. Generated cells
have no source column. Read `image` for a positioned cell picture,
including its crop and alternative text.

### Native PDF and combined delivery

The default session and Node `session` include `pdf`. Use
`--no-default-features --features ffi` for the smaller library without PDF.
Use `pdf-variations` for instanced fonts and `raster` for images.
`session-full` includes both. Check `capabilities.formats` at runtime.
Open the project or supply face bytes, compose, then request
`{"op":"export","format":"pdf","pdf":{"conformance":["pdfa-2u","pdfua-1"],"viewerActions":false}}`.
The payload is the finished PDF. The `pdf` object can also specify
`accessible`, `outlines`, `colorSpace`, `pageNegative` and a `profileFile`
inside the document. For BITS or JATS, `scholarly.withPdf` requires a
composed snapshot. It places that PDF inside the requested archive or
returns it as a sidecar. Inspect `exportDiagnostics` after success.
No binding evaluates a PDF action or looks up files in the OS.

An editor printing derived input can supply `pdf.archiveSources` with
`markdown` (an ordered array of `{name, text}`), `config` (the author's
settings) and `resources` (table resources in project format). These
are in-memory values for this export only. They never enable an
attachment. The configured PDF target and `pdfGeneration.archive.attach`
still decide which kinds can be included. If an override is present,
a requested kind with no supplied source is reported as
`pdfaAttachmentMissing`. Omit the override to use the opened project.

Page responses include `bounds`, `trim` and `bleed` in the same physical
coordinate system, plus `cropMarks` as pairs of points. These additions
leave the protocol 1 command header and all source position units intact.

### Opening IDML directly

Build with `--features idml-import` on `postext-session`, or
`--features session-idml` on `postext-native`. The latter also comes
with `session-full`. These additive requests use the same ABI 1
entry points. Check `capabilities.idmlImport` on each loaded artifact.
Default builds keep the separate reader out of the binary.

```ts
import type { NativeSession } from 'postext/session';

function admit(session: NativeSession, zip: Uint8Array, selected: string,
               image: Uint8Array) {
  if (!session.capabilities().idmlImport) throw Error('IDML import unavailable');
  const members = session.idmlMembers(zip);
  if (!members.documents.includes(selected)) throw Error('Select an IDML member');
  return session.openIdml(zip, {document: selected, layout: 'auto'},
                          [['links/sea.png', image]]);
}
```

The catalogue request is independent and can run while a document is
open. It lists normalized paths for documents, native INDD files and font
files. A bare IDML lists the empty path. If the member is known, omit the
catalogue query to transfer the archive only once. An archive containing
several documents requires an exact `document` name. For Python use
`session.idml_members(data)` and
`session.open_idml(data, document=name, files={"links/sea.png": image})`.
A successful open returns the ordinary document summary plus `idml` with
the layout, reason, report, font usage, missing links and optional package
selection. Check `idml.report.verdict` and review the findings before
publishing. Register faces before opening if composition needs them.
A session with its own fonts can query the source, compose and edit
immediately. Call `bundle` only when a saved project is wanted.

At the protocol level send the input bytes after an `open` header
with `kind: "idml"`. Normal ZIP detection still assumes a .postext.
The additional options are `document`, `name`, `layout` (auto, pages or
flow), `conditions` (when, all or visible), `changes` (accept or reject)
and the switches `hiddenLayers`, `hiddenObjects`, `pasteboard`,
`nonPrinting` and `masters`. The initial values preserve visible print
content, conditional markup and master items and accept tracked changes.
Supply authorized bytes through `file` operations before opening.
Use `links/<basename>` for preferred pictures and `fonts/<basename>`
for font candidates, sorted by virtual path. No directory,
network or system font search is performed. A failed selection leaves
staged files available for a retry. Close the handle to discard all
staged data. Maximum declared expansion per archive is 512 MiB with
256 MiB per file. Use a smaller input budget in constrained hosts.

### Reading a pronunciation

A Japanese reader can draw or inspect the ruby attached to a word
without fetching a whole page. Ask for the zero-based line on the
revision the user sees. Here the application selects the authored
base, excluding delimiters and the pronunciation.

```js
function baseSelection(session, page, fragment, line, index, revision) {
  if (!session.capabilities().rubyReadings) return;
  const mark = session.readings(page, fragment, line, revision)[index];
  if (!mark?.source) return;
  const { chapter, start, end } = mark.source;
  return { chapter, start: start.utf8, end: end.utf8, unit: 'utf8', revision };
}
```

An unannotated line returns `[]`. A stale revision yields
`stale-revision` and a missing line yields `invalid-position`.
With `glyphs: true`, a line containing ruby has the same `readings`
array. Each corresponding base run has a zero-based `readingIndex`.
One reading can cover several runs if a fallback face supplied some
of the base. Compact lines omit both additions.

- `base` is a half-open UTF-16 range in the displayed paragraph.
  `source` gives the chapter range in both encodings when available.
  Paired cells can share an `id`, a one-based ordinal within the
  paragraph. Use the line index into `readings` to distinguish them.
- `start`, `width`, `inset` and `tracking` describe allocation on the
  inline axis. `baseWidth` is the natural advance. `exchangeBaseWidth`
  preserves 1.x line-edge adjustments. `readingWidth` measures the
  pronunciation. `position` is `over`, `under` or `right`.
- `text` preserves the original pronunciation. Each member of `parts`
  carries its rendered text, including any kana substitution, plus
  the shaped runs and glyphs. Their offsets refer to that part alone.
  No extra caret stops are inserted into the base.
- Distances are document pixels. The optional `ink` rectangle and
  each part's `origin` are physical coordinates relative to the
  aligned line origin. Add both origins to a local glyph position,
  then apply the frame transform. The signed `dx` and `dy` describe
  the inline and baseline offsets already reflected in `origin`.
  Applying them twice would shift the pronunciation.

An eligible paragraph preview can supply `readings` with `source: null`.
Committing an edit can change the layout and the indices. Request
the committed line again. A null preview calls for normal composition.
A Rust consumer can instead borrow `Line::readings()` and resolve
the base with `Snapshot::reading_source` without a wire projection.

### Reading aligned fields

Use the zero-based address of a placed text line. For example, a
toolbar can offer to change the first tab without loading the complete
page. Pass the revision of the displayed line so an obsolete choice
cannot refer to a different paragraph.

```js
function firstField(session, page, fragment, line, revision) {
  if (!session.capabilities().tabStops) return;
  const [field] = session.tabs(page, fragment, line, revision);
  if (!field?.source) return;
  const { chapter, start, end } = field.source;
  return { chapter, start: start.utf16, end: end.utf16, unit: 'utf16', revision };
}
```

An empty array means no aligned fields. A stale revision and an absent
line return `stale-revision` and `invalid-position` respectively.
Detailed lines requested with `glyphs: true` include the same `tabs`
array when nonempty. Compact lines omit it. In a paragraph preview,
the predicted lines can include `tabs` with `source: null`. Re-read
the placement after the edit.

- `at` includes indentation. `align` is `start`, `end`, `center` or
  `decimal`. The gap runs from `start` to `end` in logical order.
- `x` is the gap’s physical left edge relative to the line origin.
  The width is `end - start`. Add the origin and apply the fragment
  transform to reach the page. All distances are document pixels.
- `leader` is null, a `rule` with empty text, or `text` with the fitted
  repetitions. Both forms carry `kind`, `text`, `start`, `x` and
  `width`. Decorative ink has no extra reading-order characters.
- `offset` counts UTF-16 units from the start of the displayed
  paragraph. `source` addresses the authored span in both encodings.
  Several stops can share a span. Treat null as unavailable.

### Choosing a static weight

If `capabilities().fontMatching` is set, pass `fontMatching: 'css'`
with the open request for the publication CLI's static face order.
The default is `'nearest'`. For equally distant 500 and 700 in that
registration order, a request for 600 picks 500 under the default
and 700 under CSS. The selected policy applies to document faces,
added fonts, fallback and later edits until the next open. An
unrecognized policy fails the request.

### Reading or editing a paragraph initial

Check `capabilities().paragraphOpenings`. At open time, choose
`fontFallback: 'declared'` to limit fallback candidates to the
families declared by the document, including its symbol family.
The default `'registered'` also considers other registered faces.
When `capabilities().requestedFonts` is set, `fontFallback: 'requested'`
limits individual glyphs to the named stack whenever at least one
requested text family is available. If none is present, the registered
faces can still supply an automatic substitute. The symbol family is
eligible in both cases. This lets a proof use a late-bound family without
changing the advances of missing glyphs in a family already supplied.
Use `strictFonts` independently to turn unavailable families and
missing glyphs into errors.

```ts
import type { NativeSession } from 'postext/session';

function firstLetter(s: NativeSession, page: number, fragment: number) {
  if (!s.capabilities().paragraphOpenings) return;
  const revision = s.summary().revision;
  const opening = s.opening(page, fragment, revision);
  if (!opening?.initial) return opening?.notice;
  const cap = opening.initial;
  const letter = s.line(page, fragment, cap.letter, true);
  return { word: cap.word, source: letter.source, origin: letter.origin, runs: letter.runs };
}
```

`opening` returns null for an ordinary fragment or a continuation.
An opening can have a notice and no detached initial. The notice
reports `reason`, optional short-paragraph `handling` and the
effective number of lines after shrinking. A placed letter and its
optional hanging punctuation refer to the current fragment's `lines`
by zero-based index. Their roles are `initial` and `hanging`.
`source` on the initial covers the consumed prefix, including any
hanging punctuation. Use `source` on the letter line to edit the
grapheme alone. `plain` is a half-open UTF-16 range in the original
paragraph. `word` includes the detached prefix and `wordRest` counts
UTF-16 units of that word still in the body.

`sink` counts from one. `reserve` counts the body lines to protect,
`room` is the inline width to leave beside the opening and `rise` the
extra height above the body. The latter two use document pixels before
frame transforms. When `preview` can predict an isolated edit, its
optional opening contains unplaced letter and punctuation metrics in
place of line indices. Its source is null. A successful edit changes
the revision. Read the opening again before acting on its positions.
For Python use `s.opening(page, fragment, revision=revision)` and
`s.preview(chapter, start, end, text)`. Python edits default to bytes,
JavaScript to UTF-16 code units.

### Page designs and reading roles

With `capabilities().pageDesigns`, `session.pageDesign(page, glyphs,
revision)` loads design metadata alone. Supply the revision that owns
previously retained page geometry. A stale query returns
`stale-revision`. Use `session.page(page, glyphs, true)` for both
in one request. The ordinary page projection is unchanged.

`design.role` gives the effective role used by the `pages` filter,
including a custom template name. Older modules may omit this
property. Use `running[].ordinal` and `running[].path` for the
original slot and element after filtering. A blank design can
belong to an ordinary empty page or a physical separator.
Only an explicit `plate` filter selects running elements on an edge plate.

For a dedicated picture, `design.plate` supplies the placement
`area` (`content`, `trim` or `bleed`), zero-based `fragment` index,
reserved `frame`, final `image`, total `scale` relative to the
width-fitted picture and a nullable caption `band` with `bounds` and
`color`. The image's `bounds` are already scaled. The optional
`image.crop` uses fractions of the original file. A content plate
can have the role `body`. The property is absent on older engines,
ordinary pages and templates with a role but no dedicated picture.

For example,
after `compose()` on an open document the following code walks
the content of an independent lesson page with its actual paint.

```ts
if (session.capabilities().pageDesigns) {
  const page = session.page(0, true, true);
  for (const element of page.design?.running ?? []) {
    if (!element.content) continue;
    const [start, end] = element.decorations;
    const ink = page.decorations.slice(start, end);
    console.log(element.path, element.content, element.bounds, ink.length);
  }
}
```

The result includes the active `section`, any `hidden` heading fragments,
the current `part` and its `partBand` if it opens here. A part title
has a source range in both UTF-8 bytes and UTF-16 units. Band elements
use the owning fragment's coordinates. Their text ranges index
`page.fragments[fragment].lines`. A designed contents row instead
has its own `contents[i].lines` for visible ink. Keep its original
fragment for links, source and reserved space. A leader's `at`
is a UTF-8 byte offset into the logical line, at the single space that
stands for the decorative fill. All intervals are half-open.

Running elements have sheet coordinates and an original configuration
pointer. Their ranges index the page's `decorations`. Repeated furniture
and ornamental ink have null `content`. When present, read the non-null
entries in order in place of the single hidden heading. Their span
offsets refer to the displayed design string in UTF-16. Validate link
targets before following them. See the [native VDT guide](../engine/README.md#standalone-lesson-pages)
for the recognition limits.

When `capabilities().contentInConfig` is true,
`session.contentInConfig(config, metadata)` reviews supplied settings
even before opening a file. Omit both arguments after composition to
read the cached results for that revision. The metadata argument belongs
to the explicit configuration only. A record includes the original
1.x kind, owner path, optional owner ID, sample, counts and up to
twenty flagged paths. No binding implements the editorial test.

### Preview positioned glyphs

Applications using protocol 1 can test `capabilities().previewGlyphs`.
Call `session.preview(change, true)` in TypeScript or
`session.preview(chapter, start, end, replacement, unit="utf8", glyphs=True)`
in Python. In a raw `preview` request send `glyphs: true` with the normal
revision and edit coordinates. Older hosts may ignore an unfamiliar
option. The unadorned call still returns metrics and text. Both calls
can return null when a change needs a wider document pass.

```ts
const edit = {chapter: 0, start: 2, end: 4, text: '？！'};
// The session contains 本の！？本12本 in vertical text.
if (session.capabilities().previewGlyphs) {
  const trial = session.preview(edit, true);
  if (trial) {
    for (const line of trial.lines) {
      for (const run of line.runs ?? []) {
        if (run.combined) {
          const [start, end] = run.glyphs;
          const cell = line.glyphs!.slice(start, end);
          console.log(run.bytes, cell);
        }
      }
    }
  }
}
```

The prediction leaves the current page, source and revision intact.
Use `preservesFlow` to decide whether surrounding content can stay in
place. Re-read the committed line after the edit. The current frame
may have moved, and an initial or hanging punctuation mark can occupy
a separate line. A preview of such a mark carries its own local detail
under `opening.initial`.

* In a prediction, `offset` starts the line before alignment. Add
  `alignment` along its inline axis to position its glyphs. In a
  committed line, `origin` already includes that displacement.
* Each glyph's position is relative to the aligned line origin. Its
  cluster indices are UTF-16 offsets in the displayed line. Its source
  indices are UTF-16 offsets in the logical block. Run `bytes` address
  the line's UTF-8 text. All ranges have exclusive ends. Do not combine
  the proposed offsets with a previous revision's chapter positions.
* Vertical `baseline` is the central axis. With glyph detail,
  `alphabeticBaseline` gives the regular family's alphabetic baseline.
  Both are local offsets on a prediction and x coordinates in a placed
  fragment. A run with `combined: true` groups horizontal ink in one
  upright cell. Its horizontal scale can equal one.
* `codeBoxes` gives each visible part of inline code in paint order.
  Its `runs` interval includes the spaces. The frame carries the
  background, border and transform. Draw its lettering once from the
  line's runs. A wrapped example has a separate frame on each line.
* The transforms and bounds for code frames and math are local to the
  proposed aligned line. The committed versions already include the
  line translation. Apply the owning fragment's transform to obtain
  page geometry. Source ranges on proposed formulas, tabs, initial
  letters and readings are null.

Only the committed revision has a page index and a stable link to the
chapter. A preview does not grant permission to apply an edit to a
later revision. Pass the original revision on both calls when work
can overlap.

### Read a link before and after an edit

With `capabilities().runLinks`, a positioned run can carry `href`.
This is the authored link target. A URL may be relative, internal
or unsuitable to open. Validate targets using the application's
navigation rules. The shaping engine can assign attached punctuation
to a link's activation area. A space or a different target need not
have that same property.

```ts
// Composition contains "See [prices](https://example.org/cafe)."
const change = {chapter: 0, start: 33, end: 37, text: 'coffee'};
if (session.capabilities().runLinks) {
  const pending = session.preview(change, true);
  const target = pending?.lines[0].runs?.find(run => run.href)?.href;
  console.log(target);
}
```

If `capabilities().accessibleObjects` is true, a detailed line
containing a label, formula or colour sample includes `accessibleText`.
The formula contributes its source TeX.
Every `run.chip` also carries `accessibleName`. Both values come
from the typed native line. They are present in glyph predictions
and positioned output. No extra strings are sent on ordinary
lines or requests that omit glyphs. Read
`line.accessibleText ?? line.text` for speech. Keep `line.text`
for all byte, UTF-16 and cluster lookups. A swatch has no label
glyphs and can still supply an accessible colour.

A run with `smallCaps: true` draws reduced capital glyphs. In literal
code the line still contains the original case for copying. Slice
`line.text` at the reported UTF-8 boundaries and paint the supplied
glyphs. Uppercasing on the client can change those byte offsets.

Read `chip.label`, `chip.field` and `chip.attributes` on proposed
or committed runs. The label is positioned inside the chip. Its
transform is relative to the predicted line or to the committed
fragment. Use `session.line(page, fragment, line, true)` in TypeScript
or `session.line(page, fragment, line, glyphs=True)` in Python.
Re-query after commitment, including when a link edit left the
letters untouched. A change to a standalone field can now produce
a prediction where an earlier library returned null.

### Reserved side slots

With `capabilities().sideColumns`, a page in `oneAndHalf`
layout retains both columns in reading order. A column with
`reservedForFloats: true` occupies physical space and cannot
accept body text. The field is absent from ordinary columns,
including side columns configured for text. Use `bounds`
for the full area, `flow` for the text rectangle after
reservations and `used` for the depth already consumed.

A `sideColumnPercentClamped` diagnostic includes
`sideColumn: { path, value, used }` with the configuration
path and both percentages as strings. Check the same field
on one `diagnostic`, in `diagnostics` or in a preflight
response with `includeContent` enabled. Use a matching
revision for the indexed query.

### Inspect a group of columns

When `capabilities().columnGroups` is true, look for `callout.groups`
on each fragment. This array is present on a transparent group frame
or a box that contains groups. Each entry has the opening `block`, a
nullable `source` covering the passage, `continued`, `parallel`,
`narrow` and an array of `rules` with `bounds` and `color`.
The `columns` array gives slot `bounds` and half-open `children`
intervals in the page fragment array, in flow order. An empty
interval keeps a parallel slot addressable on later pages. Apply
the frame transform once. Refresh ranges and [notices](#column-group-notices)
after an edit.

### Read a callout title or label

When `capabilities().calloutFields` is true, the `callout` on a
fragment includes `backing`, `titleField` and a nullable `label`.
A raised label can sit outside the backing. Apply the fragment's
transform once to all these local rectangles. The indexed children
occupy the half-open `children` interval on this page. Each child
still has its own body lines.

In TypeScript, read the fields of an existing composition without
transferring the rest of the page.

```ts
if (session.capabilities().calloutFields) {
  const box = session.fragment(page, fragment).callout;
  const title = box?.titleField;
  if (title) {
    for (let i = 0; i < title.lineCount; ++i) {
      const row = session.line(page, fragment, title.firstLine + i, true);
      console.log(row.text, row.source);
    }
  }
  if (box?.label) {
    const row = session.line(page, fragment, box.label.line, true);
    console.log(row.text, row.source, box.label.bounds);
  }
}
```

Python uses the same page, fragment and line addresses.

```python
if session.capabilities().get("calloutFields"):
    box = session.fragment(page, fragment).get("callout")
    if box and box["label"]:
        row = session.line(page, fragment, box["label"]["line"], glyphs=True)
        print(row["text"], row["source"], box["label"]["bounds"])
```

The `line`, `carets`, `readings` and `tabs` requests share an
index space with `hit` and `select`. Body lines keep their indices.
The title lines follow them, then the label if present. The
protocol 1 `lines` array still describes the body. The earlier
`header` array is display-only and retains its generated role.
Use `line` for `calloutTitle` and `calloutLabel`. The label's
`placed` member is the same projection at the requested detail.

A field's `source` points to the original attribute and contains
both UTF-8 byte and UTF-16 code unit offsets. A numbered heading
may refer to an authored note even when `direct` is false. Use
the row's source and caret results for editing. A repeated title
or generated number does not grant another editable range. Resolve
the indices again after a revision. The [native example](../engine/README.md#query-an-authored-callout-field)
uses the same addresses without serializing them.

When a run-in statement precedes a non-prose block, the fragment
query returns a separate paragraph with `generated.kind` equal to
`statement` and `generated.before` set. Its lines have role
`generated`. Its source starts and ends at the next block's
boundary. The next fragment can share the same source block id.
Select a line by its physical address in the revision, and test
the generated field before offering text editing.

### Emphasis in placed and predicted lines

With glyph detail enabled, a line can also include `overlines`.
Each entry has a `bounds` rectangle and an RGBA `color`. The
rectangle is the complete painted stroke, including its thickness.
Placed lines use the same frame coordinates as `origin`. Apply
the fragment transform once. Preview lines return local rectangles.
The field is absent if a line has no emphasis rule. It is also
absent on older protocol 1 engines.
