// Enter, and the Backspace or Delete that joins two paragraphs again, in
// the page editor (#1803), measured in Chrome with real key events: from
// each keydown to the pages painted with the text after it, and to the
// frame that carries them to the screen. Nothing here asks for a frame
// while a key waits: on a page that runs one every tick the browser holds
// the worker's answer back until the frame after the key is done, and the
// pages are painted a frame later. `frames=1` makes this page such a one.
//   keysBreaks.html?book=…&chapter=…&locale=…[&ahead=0][&frames=1][&writes=change|layout]
import { caretRect, type VDTDocument } from 'postext';
import type { LayoutWorkerHandle } from 'postext/worker';
import { createPageEditor } from '../src/editor/index.js';
import { config, markdown, query, resources, wholeParagraphs, worker } from './keysBook.js';

/** `tapes`: where each pass started and rejoined the pass before, or why it did not. */
interface TapeStats { startedAt?: (number | undefined)[]; rejoinedAt?: (number | undefined)[]; apartAt?: (string | undefined)[] }
const tapesOf = (t: TapeStats | undefined): string | undefined => (t ? `started ${(t.startedAt ?? []).join(',')} rejoined ${Array.from(t.rejoinedAt ?? [], (b) => b ?? '').join(',')} ${Array.from(t.apartAt ?? [], (a) => a ?? '').filter(Boolean).join(' | ')}` : undefined);
interface Built { workerMs: number; passes: number; pagesSent: number | undefined; tapes?: string; posted: number; back: number }
const builds: Built[] = [];
const timed: LayoutWorkerHandle = Object.create(worker) as LayoutWorkerHandle;
timed.build = (content, cfg, options) => {
  const posted = performance.now();
  let stats: Omit<Built, 'posted' | 'back'> | undefined;
  const built = worker.build(content, cfg, {
    ...options,
    onStats: (told) => { stats = { workerMs: told.totalMs, passes: told.passes.length, pagesSent: (told as { pagesSent?: number }).pagesSent, tapes: tapesOf((told as { tapes?: TapeStats }).tapes) }; },
  });
  // The document is in the page's hands: before the editor's own turn.
  void built.then(() => { if (stats) builds.push({ ...stats, posted, back: performance.now() }); }, () => undefined);
  return built;
};

/** The ms between two frames of this screen. */
const interval = await new Promise<number>((resolve) => {
  const at: number[] = [];
  const next = (t: number) => {
    at.push(t);
    if (at.length < 30) requestAnimationFrame(next);
    else resolve((at[29]! - at[9]!) / 20);
  };
  requestAnimationFrame(next);
});

const editor = await createPageEditor(document.getElementById('viewer')!, {
  markdown,
  config,
  resources,
  worker: timed,
  ...(query.get('ahead') === '0' ? { ahead: false } : {}),
});
const viewer = editor.viewer;

type Where = 'middle' | 'end' | 'last';

/** A paragraph of four lines or more that no column cuts, on the page
 *  nearest `share` of the way through the chapter that has one. */
function paragraphNear(doc: VDTDocument, share: number): VDTDocument['blocks'][number] {
  const target = Math.min(doc.pages.length - 1, Math.floor(doc.pages.length * share));
  const order = doc.pages.map((_, i) => i).sort((a, b) => Math.abs(a - target) - Math.abs(b - target));
  for (const pageIndex of order) {
    const [block] = wholeParagraphs(doc, pageIndex);
    if (block) return block;
  }
  throw new Error('no paragraph to write in');
}

/** The offset the caret is put at: before a word of a paragraph's
 *  second line, at a paragraph's end, or at the end of the chapter's last
 *  paragraph. */
function placeOf(where: Where, share: number): number {
  const doc = viewer.document;
  if (where === 'last') {
    const texts = doc.blocks.filter((b) => b.type === 'paragraph' && b.sourceMap !== undefined && b.footnoteNote === undefined);
    // Outside every box; in a document of composed pages, in its frames.
    const paragraphs = texts.some((b) => !b.containerId) ? texts.filter((b) => !b.containerId) : texts;
    return paragraphs[paragraphs.length - 1]!.sourceEnd!;
  }
  const block = paragraphNear(doc, share);
  if (where === 'end') return block.sourceEnd!;
  const line = block.lines[1]!;
  // A space with a letter after it: before a marker (the backtick of
  // inline code) the caret has no place, and goes past it.
  const from = (line.sourceStart ?? block.sourceStart!) + 8;
  const found = editor.markdown.slice(from).search(/ \p{L}/u);
  const space = found < 0 ? -1 : from + found;
  if (space < 0 || space + 1 >= (line.sourceEnd ?? 0)) throw new Error('no space to break at');
  // After the space: Enter before it would drop it, as the indentation of
  // the paragraph it opens, and the join would not give the text back.
  return space + 1;
}

let place = 0;
/** Where to press to put the caret at the place, in viewport px. */
function target(where: Where, share: number): { x: number; y: number } {
  place = placeOf(where, share);
  viewer.revealOffset(place, { block: 'center' });
  const r = caretRect(viewer.document, place)!;
  return viewer.pageToClient(r.pageIndex, (r.from.x + r.to.x) / 2, (r.from.y + r.to.y) / 2)!;
}

/** A key, in ms from its keydown: `given`, the pages have the text after
 *  it; `painted`, the frame that paints them is run; `screen`, that frame
 *  is on the screen (its time and one interval). `early`: shown ahead of
 *  its layout. With the build that laid it out: to its request (`toPost`)
 *  and to its answer in the page's hands (`back`). `free`: the page takes
 *  a message again. */
interface Key { key: string; at: number; free: number; given: number; painted: number; screen: number; early: boolean; pages: number; workerMs?: number; passes?: number; pagesSent?: number; tapes?: string; toPost?: number; back?: number }
const keys: Key[] = [];
/** The key that went down and is not painted yet. */
let pending: { key: string; at: number; free?: number; before: string; given?: number; early?: boolean } | null = null;
/** The text the last layout told of. */
let laidOut = markdown;
editor.on('layout', (e) => { laidOut = e.markdown; });
document.addEventListener('keydown', (e) => {
  if (e.key === 'Enter' || e.key === 'Backspace' || e.key === 'Delete' || (e.key.length === 1 && !e.metaKey && !e.ctrlKey)) {
    const k = (pending = { key: e.key, at: e.timeStamp, before: editor.markdown } as NonNullable<typeof pending>);
    // When the page next takes a message after the key's own turn: late
    // when Chrome holds messages back for a frame that waits.
    const port = new MessageChannel();
    port.port1.onmessage = () => { k.free = performance.now() - k.at; port.port1.close(); };
    port.port2.postMessage(0);
  }
}, true);
// The pages are given a text: the first time it is the one after the key,
// the frame that paints it is waited for (the viewer asked for its own
// before this one, so it has painted by then).
const setDocument = viewer.setDocument.bind(viewer);
viewer.setDocument = ((doc: VDTDocument, given?: unknown) => {
  setDocument(doc, given as never);
  const k = pending;
  if (!k || k.given !== undefined || editor.markdown === k.before || viewer.markdown !== editor.markdown) return;
  k.given = performance.now() - k.at;
  // The editor tells of a layout right after it shows it.
  queueMicrotask(() => { k.early = laidOut !== editor.markdown; });
  requestAnimationFrame((frame) => {
    keys.push({ key: k.key, at: k.at, free: k.free ?? 0, given: k.given!, painted: performance.now() - k.at, screen: frame + interval - k.at, early: k.early ?? false, pages: viewer.document.pages.length });
    if (pending === k) pending = null;
  });
}) as typeof viewer.setDocument;

/** Once the key that went down is painted and its layout is back: the
 *  build that laid it out is told with it. */
async function idle(): Promise<boolean> {
  if (pending) return false;
  await editor.settled();
  const last = keys[keys.length - 1];
  const build = builds[builds.length - 1];
  if (last && last.workerMs === undefined && build && build.posted >= last.at) {
    Object.assign(last, { workerMs: build.workerMs, passes: build.passes, pagesSent: build.pagesSent, tapes: build.tapes, toPost: build.posted - last.at, back: build.back - last.at });
  }
  return true;
}

// A page that writes to its own DOM (a word count, a "not saved" mark):
// `writes=change` when the text changes, in the key's turn, where the
// write asks for a frame of its own; `writes=layout` when the layout of
// that text comes, where it is painted in the frame of the pages.
if (query.get('writes')) {
  const count = document.createElement('div');
  count.style.cssText = 'position:fixed;top:0;right:0;font:12px system-ui';
  document.body.append(count);
  let changes = 0;
  editor.on(query.get('writes') === 'layout' ? 'layout' : 'change', () => { count.textContent = String(++changes); });
}
// A page with an animation of its own: a frame asked for on every tick.
if (query.get('frames') === '1') {
  const spin = () => requestAnimationFrame(spin);
  requestAnimationFrame(spin);
}
Object.assign(window, {
  keysBreaks: {
    interval,
    pages: viewer.document.pages.length,
    target,
    idle,
    get keys() { return keys.slice(); },
    get caret() { return viewer.caret?.focus; },
    get place() { return place; },
    get text() { return editor.markdown; },
    original: markdown,
  },
  ready: true,
});
