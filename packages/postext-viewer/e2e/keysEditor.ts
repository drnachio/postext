// Key to paint in the page editor (#1792), measured in Chrome with real
// key events: from each keydown to the pages painted with its letter.
// Nothing here asks for a frame while a key waits (#1803): on a page that
// runs one every tick the browser holds the worker's answer back until
// the frame after the key is done, and the letter is painted a frame late.
//   keysEditor.html?book=…&chapter=…&locale=…[&ahead=0][&lever=1][&where=start]
// `where=start`: the keys go into the first paragraph of the chapter that
// can take them, not into one of its middle page; `where=0.2`: into one of
// the page a fifth of the way into the chapter.
// `ahead=0`: every key waits for its layout (the editor's `ahead: false`).
// `lever=1`: the keys go into a paragraph column balancing set a line
// longer or shorter (#1824), and each key tells whether its paragraph was
// one when it went down.
import { caretRect, type VDTDocument } from 'postext';
import { createPageEditor } from '../src/editor/index.js';
import { config, markdown, query, resources, wholeParagraphs, worker } from './keysBook.js';

const editor = await createPageEditor(document.getElementById('viewer')!, {
  markdown,
  config,
  resources,
  worker,
  ...(query.get('ahead') === '0' ? { ahead: false } : {}),
});
const viewer = editor.viewer;
const lever = query.get('lever') === '1';

/** A place inside a paragraph of four lines or more that no column cuts,
 *  on the page nearest the middle of the chapter that has one. */
function writtenOn(doc: VDTDocument): number {
  const where = query.get('where');
  const share = Number(where);
  const middle = where === 'start' ? 0 : Math.floor(doc.pages.length * (where && share >= 0 && share <= 1 ? share : 0.5));
  const order = doc.pages.map((_, i) => i).sort((a, b) => Math.abs(a - middle) - Math.abs(b - middle));
  for (const pageIndex of order) {
    for (const block of wholeParagraphs(doc, pageIndex)) {
      if (lever && !block.balancing?.extraLines) continue;
      const line = block.lines[1]!;
      const space = markdown.indexOf(' ', (line.sourceStart ?? block.sourceStart!) + 8);
      if (space > 0 && space < (line.sourceEnd ?? 0)) return space;
    }
  }
  throw new Error(lever ? 'no paragraph set by a balancing lever to write in' : 'no paragraph to write in');
}
const place = writtenOn(viewer.document);

/** Where to press to put the caret at the place, in viewport px. */
function target(): { x: number; y: number } {
  viewer.revealOffset(place, { block: 'center' });
  const r = caretRect(viewer.document, place)!;
  return viewer.pageToClient(r.pageIndex, (r.from.x + r.to.x) / 2, (r.from.y + r.to.y) / 2)!;
}

const base = markdown.length;
function displayedLength(): number {
  const text = viewer.markdown;
  if (text === undefined) throw new Error('the page editor has no Markdown for the displayed layout');
  return text.length - base;
}
/** When each key went down, and how long after it the pages were painted
 *  with its letter. */
const downs: number[] = [];
const frames: number[] = [];
/** How long after each key the pages were given its letter (the key
 *  handled and, shown ahead, its paragraph laid out): the frame that
 *  paints it is the first to start after that. */
const givens: number[] = [];
/** How long after each key its event reached the page, and when the frame
 *  that painted its letter began. */
const reached: number[] = [];
const began: number[] = [];
/** Whether each key's letter showed before the layout of its text came
 *  back: laid out ahead. */
const early: boolean[] = [];
/** The letters of the text the last layout told of. */
let laidOut = 0;
/** Frames in which the pages showed the whole text with the caret away
 *  from the last letter typed. */
let caretAway = 0;
let layouts = 0;
/** Whether each key went down in a paragraph a balancing lever had set. */
const levers: boolean[] = [];
function levered(): boolean {
  const at = viewer.caret?.focus;
  return at !== undefined && viewer.document.blocks.some((b) => Boolean(b.balancing?.extraLines) && b.sourceStart !== undefined && b.sourceStart <= at && at <= (b.sourceEnd ?? -1));
}
editor.on('layout', (e) => { layouts++; laidOut = Math.max(laidOut, e.markdown.length - base); });
document.addEventListener('keydown', (e) => { if (e.key.length === 1) { downs.push(e.timeStamp); reached.push(performance.now() - e.timeStamp); levers.push(levered()); } }, true);
/** The frame that paints the pages the viewer was just given. */
function painted(frame: number): void {
  const now = performance.now();
  const shown = displayedLength();
  while (frames.length < Math.min(shown, downs.length)) {
    early.push(laidOut < frames.length + 1);
    began.push(frame - downs[frames.length]!);
    frames.push(now - downs[frames.length]!);
  }
  if (viewer.markdown === editor.markdown && shown > 0 && viewer.caret && viewer.caret.focus !== place + shown) caretAway++;
}
// Each time the pages are given a document: the viewer asked for its
// frame before this one, so it has painted when this runs.
const setDocument = viewer.setDocument.bind(viewer);
viewer.setDocument = ((doc: VDTDocument, given?: unknown) => {
  setDocument(doc, given as never);
  const now = performance.now();
  const shown = displayedLength();
  while (givens.length < Math.min(shown, downs.length)) givens.push(now - downs[givens.length]!);
  requestAnimationFrame(painted);
}) as typeof viewer.setDocument;

/** The pixels of the page written on that differ between its painting as
 *  the keys left it (made over by area, key after key, #1824) and the
 *  same page painted whole. */
function pixelsApart(): number {
  const pageIndex = caretRect(viewer.document, viewer.caret?.focus ?? place)?.pageIndex ?? 0;
  const read = (): Uint8ClampedArray => {
    const canvas = viewer.element.querySelector<HTMLCanvasElement>(`.pv-page[data-page="${pageIndex}"] canvas`)!;
    return canvas.getContext('2d')!.getImageData(0, 0, canvas.width, canvas.height).data;
  };
  const byArea = read();
  // The document it shows, given again: every page is painted whole.
  viewer.setDocument(viewer.document);
  const whole = read();
  if (byArea.length !== whole.length) return Math.max(byArea.length, whole.length) / 4;
  let apart = 0;
  for (let i = 0; i < whole.length; i += 4) if (byArea[i] !== whole[i] || byArea[i + 1] !== whole[i + 1] || byArea[i + 2] !== whole[i + 2] || byArea[i + 3] !== whole[i + 3]) apart++;
  return apart;
}

/** What the run measured, once the pages show the text. */
async function report(typed: string) {
  await editor.settled();
  await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
  const expected = markdown.slice(0, place) + typed + markdown.slice(place);
  return { pixelsApart: pixelsApart(), pages: viewer.document.pages.length, keys: downs.length, frames: frames.slice(), given: givens.slice(), reached: reached.slice(), began: began.slice(), early: early.slice(), levers: levers.slice(), caretAway, layouts, lost: editor.markdown === expected && viewer.markdown === expected ? 0 : 1 };
}

Object.assign(window, { keysEditor: { target, report, get caret() { return viewer.caret?.focus; }, place }, ready: true });
