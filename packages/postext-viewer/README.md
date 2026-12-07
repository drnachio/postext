# postext-viewer

An embeddable page viewer for [Postext](https://postext.dev/) documents, for hosts such as content management, editorial and review systems.

It shows a laid-out document's pages in a scrolling column, painted on canvas. It reports what the reader selects and presses in terms of the Markdown the document was laid out from, draws annotation marks over the text (highlight, underline, strike, replacement, insertion, note, box), and gives the host its own layers over each page.

The viewer keeps no records and knows nothing about people, roles or states. The host owns its annotations and decides what a selection or a press means.

```sh
npm install postext postext-viewer
```

```js
import { buildDocument } from 'postext';
import { createViewer } from 'postext-viewer';

const markdown = '# The apiary\n\nThe keeper walked the hives at dawn.';
const doc = buildDocument({ markdown }, config);
const viewer = createViewer(document.getElementById('pages'), { document: doc, markdown });

viewer.on('select', ({ range, text }) => {
  // range: { start, end } in the Markdown
  viewer.setAnnotations([...viewer.annotations, { id: crypto.randomUUID(), kind: 'highlight', range }]);
});
viewer.on('annotationclick', ({ annotation }) => openThread(annotation.id));
```

React:

```jsx
import { PostextViewer } from 'postext-viewer/react';

<PostextViewer document={doc} markdown={markdown} annotations={marks} onSelect={(e) => setDraft(e.range)} style={{ height: '80vh' }} />
```

- **Selection.** Drag to select, double click for a word, Shift + press to extend, Shift + arrow to move the end, Escape to clear. Copying puts the Markdown on the clipboard. `selectionchange` and `select` carry the range, its text and its rectangles on the pages.
- **A selection the host holds.** `selectionrequest` tells what the person asks for (anchor, focus, `source: 'pointer' | 'keyboard'`) before anything changes, and `preventDefault()` refuses it. With `controlledSelection: true` the viewer changes nothing itself: the host answers with `setSelection({ anchor, focus, affinity }, { silent: true })`, and the viewer never shows a selection the host did not set. `selectionchange`, `select` and `caretchange` say what caused them (`source`, with `'api'` for the host's own calls) and give the range with its direction. `pointerdown` and `dblclick` come before the viewer acts and can be refused; `click` fires only for a press released where it was made; a pointer event off the text gives `nearestOffset`. A press on what a layer mounted is the layer's, unless the layer sets `passPointer`.
- **Options and layers on a live viewer.** `viewer.setOptions({ … })` changes `selectable`, `caret`, `editable`, `composition`, `controlledSelection`, `clickDistance`, `render`, `paintPage`, `labels`, `geometry`, `marks`, `trim`, `gap`, `overscan`, `copyText`, `minZoom`, `maxZoom`, `pageAttributes`, `landmark`, `focusable`, `zoomKeys`, `zoomWheel` and `spread` without making the viewer again, and does only what the change needs (the React component passes its props through it). `viewer.repaint(pageIndex?)` paints a page or the painted window again. A page whose painting throws is left blank and told through `error`; the other pages are painted. A layer's `mount` gets an element of its own over the page, in page px or, with `space: 'screen'`, in screen px; `--pv-zoom` is set on it. A layer with `update(element, info)` is mounted once per page: a zoom, new marks, a new layout and `refreshLayers()` call `update`, so an input in it keeps its text and the focus. The viewer sets `pointer-events` on the mount alone, and a layer may draw past the page's edge.
- **Inside a host's interface.** `labels.page` takes `{label}`, the label printed on the page, or is a function of the page. `pageAttributes(page, index)` gives attributes and classes the viewer keeps on a page's element across documents; a die-cut page carries `data-cut` and has no box behind it. `landmark: false` leaves the viewer's element without a role and a name, `focusable: false` out of the tab order. `revealRange`, `revealAnnotation` and `revealOffset(offset)` take `block` and `inline` (`'nearest'`, `'start'`, `'center'`): `'nearest'` scrolls only when the place is out of view. `scrollPosition` reads and sets how far the view is scrolled as a page and a fraction of it, the same at any zoom; `scroll` tells of every scroll, and `scrollElement` is the element that scrolls. `zoomKeys: false` leaves Ctrl or Cmd with +, − and = to the page, `zoomWheel: true` zooms about the pointer, and `zoomchange` says what caused it (`source`). The stylesheet is also the file `postext-viewer/styles.css` and the export `viewerStyles`, for `injectStyles: false`; `nonce` goes on the element the viewer adds.
- **Facing pages.** `spread: 'facing'` shows the book by its openings: the two facing pages side by side with no space at the spine, the first page alone on its side as the book is bound (in a book bound on its right edge the pairs stand the other way) and where the document starts in its book (`pageIndexOffset`), a last page without a partner alone. `'fit-width'` and `'fit-page'` fit an opening, Page Up and Page Down go by openings, each page's element carries `data-side`, and the selection, the caret, `goToPage`, the reveal calls and the coordinates work by page as in a column. `setOptions({ spread })` changes it on the live viewer.
- **Caret.** With `caret: true` a click places a caret and the keys move it as in a text field of the platform: by character, by word, to the edges of the line and of the text, a line up or down keeping its position along the line, a view at a time; Shift extends the selection, a double click takes a word and a triple click a paragraph, and their drags go on by words and by paragraphs. The moves follow what is seen, across columns and pages, on right-to-left lines and on vertical pages. `viewer.caret` answers `{ anchor, focus, affinity }`, `setCaret` and `setSelection(range, { direction })` place it, `caretchange` reports each move with the caret's line, and the view scrolls no more than it takes to keep the caret in sight. The caret is drawn in `--pv-caret`, `--pv-caret-width` wide. The viewer still changes no text: the host does that from the offsets.
- **Writing on the page.** With `editable: true` the pages take text: the viewer holds the keyboard's focus in an input surface placed at the caret (an `EditContext` where the browser has one, an editable element out of sight elsewhere), and tells what the person does as `edit` events named as the Input Events specification names them (`insertText`, `insertParagraph`, `deleteContentBackward`, `insertFromPaste`, `deleteByCut`, `formatBold`, `historyUndo`…), each with the range of the Markdown it replaces. The viewer changes no text: the host applies the edit and answers with `setDocument(doc, { markdown, caret })`. A composition (an IME, a dead key) is told state by state with `composing: true` and underlined on the page, or, with `composition: 'commit'`, drawn at the caret and told once at its end. A host whose layout takes longer than a key says so with `setPendingSelection(selection)`: edits are then told against its selection, and the keys that move the caret wait for the pages. Copy puts the text as it reads (`text/plain`) and its Markdown (`text/markdown`) on the clipboard; `preventDefault()` on an edit refuses it.
- **Edits into Markdown.** `applyEdit(markdown, edit)` of `postext-viewer/markdown` writes an `edit` event into a chapter's Markdown and answers the new text, the caret and the map of the old offsets to the new ones (for `mapOffset` of `postext/annotate`). Typed and pasted text is escaped where Markdown would read it as syntax: marks, brackets, a directive's colon, a line's marker and the backslash itself (`escapeText` writes a piece of a line that way and `escapeLine` a paragraph of its own, for a host that puts Markdown together itself); Enter cuts a paragraph, opens the next list item or leaves an empty one; Backspace at a block's start turns a list item, a heading or a quotation into a paragraph, then joins it to the block before; bold and italic go on and off the range. It is a pure function and needs no browser.
- **The page editor.** `createPageEditor(element, { markdown, config })` of `postext-viewer/editor` is the whole loop for a host that keeps Markdown: a viewer with `editable`, a layout worker, `applyEdit`, and a history in which typing in one go is one step of undo. `change` gives the Markdown after each edit with its map, `setMarkdown` and `setConfig` replace the text and the design, `onEdit` hears each edit first and may refuse it. `fonts` takes what `prepareFonts` of `postext` takes (a `resolve` for the files of the faces): the editor loads them on the page, sends them to its worker, and does so again when a character is typed whose file was not needed before. A key that leaves its paragraph on the same lines is laid out on the page and shown within the frame, and the worker's layout confirms it (`ahead: false` makes every key wait for the worker). In React, `<PageEditor markdown={…} config={…} onChange={…} />` of `postext-viewer/editor/react`.
- **New layouts.** After an edit, `setDocument(doc, { markdown, selection, annotations })` shows the new layout in one pass. The pages that did not change keep their box, their painting, their marks and the host's mounts; the others are painted aside and swapped in, so no page is seen blank; the scroll keeps the same point of the same page under the same pixel. `documentchange` lists the pages kept, repainted, added and removed. A layout worker given a `tapesKey` answers with the unchanged pages as the same objects; a host that builds whole documents has its pages compared by content.
- **Presses.** `click` and `hover` give the page, the point in page px, the Markdown offset under it, the block, and the marks there.
- **Marks.** `setAnnotations` takes the marks of `postext/annotate`. Each mark is also a labelled keyboard stop, and `annotationclick` fires for a pointer or a key.
- **Layers.** A layer paints on a canvas in page coordinates (`paint`) or mounts DOM over the page (`mount`).
- **Coordinates.** `pageToClient`, `clientToPage`, `rangeRects`, `pageElement`, `revealRange`, `revealAnnotation`, `goToPage`.
- **Look.** Custom properties on `.postext-viewer`: `--pv-background`, `--pv-page-background`, `--pv-page-shadow`, `--pv-selection`, `--pv-focus`, `--pv-caret`, `--pv-caret-width`. `labels` translates what is announced.

Load the document's fonts and register its images before the viewer paints, as for `renderPage`.

Documentation: <https://postext.dev/docs/integration> opens the developer guide. Start with <https://postext.dev/docs/integration-quick-start>; the viewer is described in <https://postext.dev/docs/integration-viewer> and every option, event and type in <https://postext.dev/docs/integration-viewer-reference>; writing on the page in <https://postext.dev/docs/integration-editing> and <https://postext.dev/docs/integration-page-editor>.

MIT licence.
