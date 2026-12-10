# Geometry, anchors, marks, and on-page editing {#geometria-edicion lead="Mapping a Markdown range to exact page pixels—and walking back from a pointer click or keystroke—unlocks highlighting, margin notes, revision-resilient anchors, and live typing straight onto a typeset book." summary="Geometry API, revision-resilient anchors, seven editorial marks, and direct on-page editing"}

:index{term="integration!geometry and anchors"}One defining design principle of Postext is that the engine never forgets where every character came from. Every line inside a `VDTDocument` keeps its exact link back to UTF-16 offsets in the chapter Markdown. Built on that memory, four independent, composable layers—geometry, anchors, marks, and editing—turn static typeset sheets into rich interactive surfaces inside `postext-viewer` or your own custom renderer, without ever duplicating layout logic.

## Translating between Markdown and page pixels

The six core geometry functions export from both `postext` and `postext/geometry`. They are pure read-only queries that never trigger re-layout and share the exact coordinate maths used by the Canvas, HTML, and PDF renderers. Consequently they work seamlessly across justified prose, soft hyphens, bidirectional text, vertical CJK pages, drop caps, rotated composed frames, and comic balloons, as :ref{id="dev-geometry-anchors"} illustrates.

### From a range to page boxes: `rangeRects` and `caretRect`

Calling `rangeRects()` returns one `TextRect` fragment for every contiguous line slice covered by the range, sorted by page and logical reading order. If a selection spans a page break or mixes Arabic and English on one line, you receive strictly the real visual runs. Each fragment supplies:

- **`rect`:** the axis-aligned bounding box in spread pixels—all you need on upright horizontal pages.
- **`quad`:** the exact four-corner polygon following the line's orientation. Drawing this polygon ensures pixel accuracy in vertical writing, rotated composed frames, and angled comic balloons.
- **`baseline` and `fontSize`:** the exact baseline segment (ideal for underlines) and rendered size in pixels for that run.

To draw a caret between two characters, calling `caretRect()` returns an oriented `CaretLine` (`from` and `to`) aligned to the surrounding frame and writing mode. At a soft line wrap—or a bidirectional boundary—one offset maps to two distinct visual positions: the end of one line and the start of the next. The `affinity` field (`'upstream'` or `'downstream'`) disambiguates which side the caret hugs. Persisting `affinity` beside the offset stops the caret from jumping lines on repaint.

### From a page point back to text: `caretAt`, `wordAt`, and `blockAt`

In the opposite direction, three hit-testing queries answer at increasing granularity from spread pixel coordinates `(x, y)`:

- **`caretAt()`** finds the nearest character boundary to the click together with its `affinity` and `blockId`. Clicking in empty margins returns `null`; if you always want the nearest valid text stop even outside the column, call `caretNear()`.
- **`wordAt()`** expands that hit into the whole word via `Intl.Segmenter` in the document locale (including Chinese and Japanese), clamped inside the block and stripping adjacent Markdown syntax markers such as `**` or `_`.
- **`blockAt()`** returns the entire source range of the paragraph or block clicked—even when split across columns or pages—ideal for paragraph-level review threads.

All hit-tests respect real typographic nuances: clicking the left or right half of a drop cap places the caret before or after it, CJK hanging punctuation resolves behind the mark, and in overlapping frames the topmost frame wins.

:::callout{type="syntax" title="Highlight the clicked word on a custom canvas"}
```js
import { wordAt, rangeRects }
  from 'postext';

const r = canvas.getBoundingClientRect();
const sx = doc.pages[0].width / r.width;
const sy = doc.pages[0].height / r.height;
const x = (e.clientX - r.left) * sx;
const y = (e.clientY - r.top) * sy;

const w = wordAt(doc, 0, x, y, markdown);
if (w) {
  const boxes = rangeRects(doc, w);
  paintBoxes(ctx, boxes);
}
```
:::

### Caret stops and multi-chapter spreads

Every geometry helper obeys one unified model of valid caret stops: it honours glyph-by-glyph *kerning*, spans full height beside a drop cap, steps inside `:chip[…]` pills, traverses exercise prompts and choices, and rotates inside band titles or comic balloons. By contrast, table cells, *ruby* glosses, and automatic exercise numbers are skipped as non-editable chrome.

When a composed spread pulls content from another chapter, pass `ownChapter` and `chapter` options so ranges stay tagged with their true source file. For fully custom keyboard carets adapted to RTL or vertical layouts, `postext/geometry` also exports low-level primitives including `moveCaret()` and `blockFrameMatrix()`.

## Anchors that survive manuscript revisions

A raw numeric range `{ start, end }` only remains valid while nobody touches a comma earlier in the file. The moment an author inserts two lines at the top of the chapter, every downstream highlight drifts onto the wrong words.

The `postext/annotate` module solves this with pure string functions—zero DOM, zero canvas, identical results across browser, worker, and Node. Instead of storing bare offsets, save a **text anchor** built with `textAnchor()`. That compact JSON object captures the original range, the exact target text, and up to 32 characters of surrounding context (`before` and `after`), trimmed cleanly without splitting UTF-16 surrogate pairs. Empty ranges (`start === end`) work too, anchoring insertion points or bookmarks.

When reopening a chapter after external edits, call `resolveAnchor()`. Matching proceeds deterministically from strictest to loosest: first checking the original offsets; if changed, searching the target plus full context; then halving context progressively (16, 8, and 4 characters per side); and finally searching the target text alone for non-empty ranges. It never guesses blindly on a tie: if multiple matches exist at the active tier, it stops and returns up to 64 `candidates`. :ref{id="dev-anchor-states"} summarises all four return states and how your review UI should handle each.

### Controlled updates: `applyEdits` and `mapOffset`

When your own application edits the text—for example, accepting copyediting suggestions—you do not need to re-search every anchor blindly. `applyEdits()` applies a batch of non-overlapping edits in a single pass, returning the updated Markdown, all shifted anchors (flagging `touched` if an edit overlapped an anchor's own span), and a JSON-serialisable `OffsetMap`.

Using that map, `mapOffset()` translates any external offset—a collaborator's caret, an active selection, or a saved reading spot—onto the new revision, letting you choose whether an insertion point sticks `'before'` or `'after'` inserted text.

In your database, the cleanest schema stores a chapter-revisions table (raw untouched `markdown` plus optional `edit_map`) and links each comment to its chapter-revision pair alongside the anchor JSON and status (`placed`, `touched`, `ambiguous`, or `detached`), preserving complete audit history across every revision and reviewer.

## Seven editorial marks ready to paint

Once your anchors resolve against the current Markdown, `layoutAnnotations()` transforms an annotation list into resolved vector shapes ready to paint on canvas with `paintAnnotations()` or emit as SVG via `annotationsSvg()`, while `annotationAt()` hit-tests which mark sits beneath a click.

:ref{id="dev-annotation-marks"} showcases all seven built-in mark kinds and :ref{id="dev-mark-kinds"} summarises their fields. Every stroke scales proportionally to the marked text's rendered size so marks harmonise across body copy and display headings alike: strikes cross the lowercase optical x-height, underlines sit cleanly below the baseline (or along the right edge in vertical CJK), and default colours enforce at least 3:1 contrast on both white and dark paper stocks.

Better still, `layoutAnnotations()` resolves visual collisions automatically on every page: nudging adjacent replacement or insertion pills forward along the line and stacking margin note flags neatly (`noteSide: 'nearest'`, `'start'`, or `'end'`) so labels never collide or clip outside the sheet.

On RTL and vertical pages, marks follow reading flow automatically: margin flags switch sides and replacement pills rotate with the frame. Optional styling knobs cover `fontFamily`, `highlightOpacity` (0.35 default), `paper` (dark stocks), and `pages` filtering. Recompute `layoutAnnotations()` only when the document or annotations change—never inside every animation frame.

On your own canvas, draw the page first and paint marks over it; when layering SVG over static page images, every mark carries `<g data-annotation="id" data-kind="…">` and `annotationAt()` resolves clicks cleanly.

:::callout{type="syntax" title="Compute and paint marks on canvas or SVG" placement="top"}
```js
import {
  layoutAnnotations,
  paintAnnotations,
  annotationsSvg,
} from 'postext/annotate';

const shapes = layoutAnnotations(doc, [
  { id: 'r1', kind: 'highlight', range },
  { id: 'r2', kind: 'replace',
    range: r2, text: 'final' },
  { id: 'r3', kind: 'note',
    range: r3, label: '1' },
]);
paintAnnotations(ctx, shapes, {
  pageIndex: 0,
  scale: 2,
});
const svg = annotationsSvg(
  shapes, doc.pages[0], { pageIndex: 0 },
);
```
:::

## Typing directly onto the typeset page

:index{term="integration!on-page editing"}Viewing and annotating pages covers reading and review, yet many editorial platforms go one step further: letting authors click straight into a typeset column and type directly on the book like a word processor—watching lines, columns, footnotes, and exercises reflow live without ever leaving the finished layout.

Postext exposes three integration levels depending on how your app models documents:

1. **Turnkey editor:** call `createPageEditor()` or mount `<PageEditor>` when storing Markdown. One call wires the editable viewer, Web Worker, undo history, and Layout Ahead together.
2. **Custom Markdown loop:** enable `editable: true` alongside `applyEdit()` when you already manage your own worker, persistence pipeline, or undo stack across multiple chapters.
3. **Custom document model:** backed by a rich node tree or collaborative CRDT, let the viewer emit raw `edit` events against the rendered Markdown and translate each range cleanly onto your internal document operations without losing caret position, active selections, or remote collaborators' cursors on the same spread.

### Editing layout mode (`editing: true`)

Typesetting for press and typesetting while someone types demand different handling of invisible whitespace. For print, Postext trims trailing spaces at line ends and collapses empty paragraphs; while typing, pressing Space or Enter must visibly advance the caret and open a live line to keep writing.

Passing `editing: true` on `PostextContent` resolves that tension without disturbing book design: it preserves leading and internal spaces, lets trailing spaces hang cleanly (`hangingSpaces`) without distorting justified lines, and gives empty paragraphs and empty exercise slots real caret stops. When exporting PDF or EPUB, simply compile without `editing: true` to strip them cleanly.

### The page editor and Layout Ahead

The `postext-viewer/editor` module weaves these capabilities into effortless typing (:ref{id="dev-editing-loop"}). On every keystroke, `applyEdit()` updates Markdown while escaping accidental syntax (`syntax: 'text'`) and `createHistory()` coalesces rapid bursts into sensible undo steps.

To paint each typed character ahead of the next 60 Hz frame without waiting for the Web Worker, the editor enables `ahead: true` (`createLayoutAhead`): it locally re-lays out the active paragraph in **8.3 ms median** (194 out of 200 keystrokes), while the worker re-typesets the full chapter in the background and `setDocument()` swaps updated pages flicker-free.

### Toolbar control and safe persistence

Wiring formatting toolbars is immediate: `apply()` runs any standard `inputType` (bold, italic, or link insertion), while `undo()` and `redo()` drive undo history and calling `preventDefault()` inside `onEdit` locks approved passages. For external updates use `setMarkdown()`, `setConfig()`, and `settled()`; save text on the synchronous `change` event, and update auxiliary DOM widgets strictly inside `layout`. In React, import `<PageEditor>` via the `postext-viewer/editor/react` entry point (avoiding worker bundle weight when only viewing), while custom models receive every keystroke, paste, and IME event cleanly through `editable: true` `edit` callbacks.

:::callout{type="syntax" title="Mount the full page editor in one call" placement="top"}
```js
import { createPageEditor }
  from 'postext-viewer/editor';

const ed = await createPageEditor(el, {
  markdown,
  config,
  fonts: { resolve: fontFileUrl },
});
ed.on('change', ({ markdown }) => {
  store.save(markdown);
});
ed.on('layout', ({ document }) => {
  updatePageCounter(document);
});
```
:::

### Four rules to check before enabling live editing

Before turning on direct on-page editing in your product, verify four straightforward rules:

- **Keep editing and print distinct:** set `editing: true` strictly during live editing so hanging spaces and blank lines stay reachable; compile PDF, EPUB, and press proofs without that flag.
- **Protect the typing frame:** persist Markdown inside synchronous `change` (debounced to your backend), but update page counters or sidebars exclusively inside `layout`.
- **Reuse the worker across chapters:** pass a shared `createLayoutWorker()` via the `worker` option so switching chapters never reloads fonts, and always call `destroy()` on unmount.
- **Benchmark against real chapters:** profile typing bursts, Enter, and Backspace on your longest production chapters to confirm keystroke latency stays comfortably inside a 60 Hz frame budget.

### Handling IME composition and multi-user sync

Authors writing Chinese, Japanese, or Korean rely on Input Method Editors (IMEs) that compose tentative syllables inline before committing final characters. Both `createPageEditor()` and `editable: true` forward full IME composition ranges without breaking undo grouping or flashing stale marks while the candidate popup is open.

In collaborative editors backed by Yjs, Automerge, or operational transforms, keep the CRDT as the authority and project each chapter's current Markdown into the viewer. Whenever a remote peer edits earlier in the chapter, apply the incoming delta, call `mapOffset()` on the local caret and active annotations, and hand the fresh document to `setDocument()`—preserving uninterrupted focus even while teammates type on the same spread.

With browser geometry, anchors, annotations, and live on-page editing in place, our final chapter moves the same engine onto servers and walks through production checklists for performance, memory, security, and troubleshooting. Even if you keep composition entirely off the client, you will learn how to automate headless proofing, exports, and CI quality gates with Node or the CLI.
