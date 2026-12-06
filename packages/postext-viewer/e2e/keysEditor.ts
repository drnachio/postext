// Key to frame in the page editor (#1792), measured in Chrome with real
// key events: from each keydown to the frame whose pages show its letter.
//   keysEditor.html?book=…&chapter=…&locale=…[&ahead=0]
// `ahead=0`: every key waits for its layout (the editor's `ahead: false`).
import { caretRect, type VDTDocument } from 'postext';
import { createPageEditor } from '../src/editor/index.js';
import { config, markdown, query, resources, worker } from './keysBook.js';

const editor = await createPageEditor(document.getElementById('viewer')!, {
  markdown,
  config,
  resources,
  worker,
  ...(query.get('ahead') === '0' ? { ahead: false } : {}),
});
const viewer = editor.viewer;

/** A place inside a paragraph of four lines or more that no column cuts,
 *  on the page nearest the middle of the chapter that has one. */
function writtenOn(doc: VDTDocument): number {
  const middle = Math.floor(doc.pages.length / 2);
  const order = doc.pages.map((_, i) => i).sort((a, b) => Math.abs(a - middle) - Math.abs(b - middle));
  for (const pageIndex of order) {
    for (const column of doc.pages[pageIndex]!.columns) {
      for (const block of column.blocks) {
        if (block.type !== 'paragraph' || block.lines.length < 4 || block.id.includes('-cont-') || block.containerId || block.sourceMap === undefined) continue;
        if (doc.blocks.some((b) => b.id.startsWith(`${block.id}-cont-`))) continue;
        const line = block.lines[1]!;
        const space = markdown.indexOf(' ', (line.sourceStart ?? block.sourceStart!) + 8);
        if (space > 0 && space < (line.sourceEnd ?? 0)) return space;
      }
    }
  }
  throw new Error('no paragraph to write in');
}
const place = writtenOn(viewer.document);

/** Where to press to put the caret at the place, in viewport px. */
function target(): { x: number; y: number } {
  viewer.revealOffset(place, { block: 'center' });
  const r = caretRect(viewer.document, place)!;
  return viewer.pageToClient(r.pageIndex, (r.from.x + r.to.x) / 2, (r.from.y + r.to.y) / 2)!;
}

const base = markdown.length;
/** When each key went down, and the frame that showed its letter. */
const downs: number[] = [];
const frames: number[] = [];
/** Whether each key's letter showed before the layout of its text came
 *  back: laid out ahead. */
const early: boolean[] = [];
/** The letters of the text the last layout told of. */
let laidOut = 0;
/** Frames in which the pages showed the whole text with the caret away
 *  from the last letter typed. */
let caretAway = 0;
let layouts = 0;
editor.on('layout', (e) => { layouts++; laidOut = Math.max(laidOut, e.markdown.length - base); });
document.addEventListener('keydown', (e) => { if (e.key.length === 1) downs.push(e.timeStamp); }, true);
function tick(t: number): void {
  const shown = viewer.markdown.length - base;
  while (frames.length < Math.min(shown, downs.length)) {
    early.push(laidOut < frames.length + 1);
    frames.push(t - downs[frames.length]!);
  }
  if (viewer.markdown === editor.markdown && shown > 0 && viewer.caret && viewer.caret.focus !== place + shown) caretAway++;
  requestAnimationFrame(tick);
}
requestAnimationFrame(tick);

/** What the run measured, once the pages show the text. */
async function report(typed: string) {
  await editor.settled();
  await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
  const expected = markdown.slice(0, place) + typed + markdown.slice(place);
  return { pages: viewer.document.pages.length, keys: downs.length, frames: frames.slice(), early: early.slice(), caretAway, layouts, lost: editor.markdown === expected && viewer.markdown === expected ? 0 : 1 };
}

Object.assign(window, { keysEditor: { target, report, get caret() { return viewer.caret?.focus; }, place }, ready: true });
