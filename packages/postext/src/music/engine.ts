import type { ScoreFormat, ScoreRender, ScoreRenderOptions, ScoreSystem } from './types.js';
import type { NativeSession } from '../session/index.js';
import { drawSystem, drawingRevision, prepareDrawing } from './system.js';

// ---------------------------------------------------------------------------
// Verovio singleton — lazy init. Verovio (LGPL-3.0) stays its own package,
// loaded with a dynamic import only by documents that hold a score: it is
// ~12 MB of WebAssembly (3.7 MB compressed), and a host can swap in its own
// build. The build with the Humdrum reader, which the plain one lacks: it
// reads ABC, MusicXML and MEI as well.
// ---------------------------------------------------------------------------

interface VerovioToolkit {
  setOptions(options: Record<string, unknown>): void;
  loadData(data: string): boolean;
  getPageCount(): number;
  renderToSVG(page: number): string;
  getLog(): string;
  getMEI(options?: Record<string, unknown>): string;
}

let toolkit: VerovioToolkit | null = null;
let initPromise: Promise<void> | null = null;
const initListeners = new Set<() => void>();
let warnedWithoutEngine = false;

/** Whether the music engine has finished loading. */
export function isMusicReady(): boolean {
  return toolkit !== null;
}

/** Call `fn` when the music engine is ready. Returns the function that
 *  cancels it. */
export function onMusicReady(fn: () => void): () => void {
  if (toolkit !== null) {
    fn();
    return () => {};
  }
  initListeners.add(fn);
  return () => { initListeners.delete(fn); };
}

/**
 * Load Verovio and start the score engraver. Await it before laying out a
 * document with scores on the main thread (the layout worker calls it
 * itself): until it resolves, every score is set as a grey placeholder box.
 * Idempotent; a failed start can be retried.
 */
export async function initMusicEngine(): Promise<void> {
  if (toolkit !== null) return;
  if (initPromise) return initPromise;
  initPromise = (async () => {
    try {
      const [{ default: createVerovioModule }, { VerovioToolkit }] = await Promise.all([
        import('verovio/wasm-hum'),
        import('verovio/esm'),
        prepareDrawing(),
      ]);
      const module = await createVerovioModule();
      toolkit = new VerovioToolkit(module) as unknown as VerovioToolkit;
    } catch (err) {
      initPromise = null;
      const reason = err instanceof Error ? err.message : String(err);
      throw new Error(`[postext] the music engine failed to start: ${reason}`, { cause: err });
    }
    for (const fn of initListeners) fn();
    initListeners.clear();
  })();
  return initPromise;
}

/** Called when the layout sets a score with no engine running. Warns once,
 *  and only when nobody asked for the engine. */
export function noteMusicWithoutEngine(): void {
  if (toolkit !== null || initPromise !== null || warnedWithoutEngine) return;
  warnedWithoutEngine = true;
  console.warn(
    '[postext] This document contains music scores, but the music engine is not running, so every score is laid out as a grey placeholder box. '
    + 'Call `await initMusicEngine()` before `buildDocument` (the layout worker does it for you).',
  );
}

// ---------------------------------------------------------------------------
// LRU cache
// ---------------------------------------------------------------------------

const MAX_CACHE = 512;
const cache = new Map<string, ScoreRender>();

function cacheKey(source: string, format: ScoreFormat, widthPx: number, o: ScoreRenderOptions): string {
  return [
    drawingRevision(), format, widthPx.toFixed(2), o.staffSizePx.toFixed(3), o.font, o.textFont ?? '', o.spacing,
    o.barNumbers, o.systemSpacing, source,
  ].join('|');
}

/** Forget every score engraved so far. */
export function clearMusicCache(): void {
  cache.clear();
}

// ---------------------------------------------------------------------------
// Rendering
// ---------------------------------------------------------------------------

/** Verovio's staff height at scale 100, in px: 4 staff spaces of 18 px. */
const STAFF_PX_AT_100 = 72;

/** The value of the first ABC header line `field:` (`T:` title, `C:`
 *  composer), read line by line. */
function abcField(source: string, field: string): string | undefined {
  for (const line of source.split('\n')) {
    if (line.startsWith(`${field}:`)) {
      const value = line.slice(field.length + 1).trim();
      if (value) return value;
    }
  }
  return undefined;
}

/** The text of the first element whose opening tag starts with one of
 *  `openings` (`<work-title`, `<creator type="composer"`), found with plain
 *  string scans. */
function elementText(source: string, openings: readonly string[]): string | undefined {
  const lower = source.toLowerCase();
  for (const opening of openings) {
    const at = lower.indexOf(opening);
    if (at < 0) continue;
    const next = source[at + opening.length];
    if (next !== '>' && next !== ' ' && next !== '\t' && next !== '\n') continue;
    const open = source.indexOf('>', at);
    const close = open < 0 ? -1 : source.indexOf('<', open + 1);
    if (close < 0) continue;
    const text = source.slice(open + 1, close).trim();
    if (text) return text;
  }
  return undefined;
}

function readMetadata(source: string, format: ScoreFormat): { title?: string; composer?: string } {
  if (format === 'abc') return { title: abcField(source, 'T'), composer: abcField(source, 'C') };
  return {
    title: elementText(source, ['<work-title', '<movement-title', '<title']),
    composer: elementText(source, ['<creator type="composer"', '<persname role="composer"', '<composer']),
  };
}

function verovioOptions(widthPx: number, o: ScoreRenderOptions, leftMarginPx = 0): Record<string, unknown> {
  // Engrave at scale 100 on a page as wide as the measure at that scale; the
  // slices are then scaled to the measure exactly (Verovio's scale is an
  // integer percentage, too coarse for a staff size in px).
  const toScale100 = STAFF_PX_AT_100 / o.staffSizePx;
  return {
    scale: 100,
    pageWidth: Math.max(100, Math.round(widthPx * toScale100)),
    // Room for a brace or bracket left of the staves (see `renderScore`).
    pageMarginLeft: Math.round(leftMarginPx * toScale100),
    // One system per page: each page is one breakable slice of the score.
    pageHeight: 100,
    adjustPageHeight: true,
    breaks: 'auto',
    header: 'none',
    footer: 'none',
    pageMarginTop: 0,
    pageMarginBottom: 0,
    pageMarginRight: 0,
    spacingSystem: o.systemSpacing,
    spacingLinear: 0.25 * o.spacing,
    spacingNonLinear: 0.6,
    mnumInterval: o.barNumbers === 'every' ? 1 : 0,
    // Room between the words of a lyric line: at the engraver's default
    // (1.2) the words of a narrow measure touch ("nigh,sha-").
    lyricWordSpace: 2.5,
    font: o.font,
    svgViewBox: true,
    svgRemoveXlink: true,
    smuflTextFont: 'none',
  };
}

/**
 * Engrave a score at a measure `widthPx` wide. Returns one slice per system;
 * an empty list (with `error`) when the source does not load or the engine
 * is not running.
 */
export function renderScore(
  source: string,
  format: ScoreFormat,
  widthPx: number,
  options: ScoreRenderOptions,
): ScoreRender {
  return renderForSession(undefined, source, format, widthPx, options);
}

/** An active book has its own font library. Its fitted labels must stay
 *  with the book, even if another document asks for the same family. */
export function renderForSession(
  session: NativeSession | undefined,
  source: string,
  format: ScoreFormat,
  widthPx: number,
  options: ScoreRenderOptions,
): ScoreRender {
  const key = session ? undefined : cacheKey(source, format, widthPx, options);
  const hit = key === undefined ? undefined : cache.get(key);
  if (key !== undefined && hit) {
    cache.delete(key);
    cache.set(key, hit);
    return hit;
  }
  const meta = readMetadata(source, format);
  if (toolkit === null) {
    noteMusicWithoutEngine();
    return { systems: [], error: 'music engine not running', ...meta };
  }
  let left = 0;
  const engrave = (leftMarginPx: number): ScoreSystem[] | null => {
    toolkit!.setOptions(verovioOptions(widthPx, options, leftMarginPx));
    if (!toolkit!.loadData(source)) return null;
    // Bar numbers need numbered measures: ABC and Humdrum import theirs
    // without `@n`. Numbered in order, and read again as MEI.
    if (options.barNumbers !== 'none') {
      const mei = toolkit!.getMEI();
      if (/<measure\b(?![^>]*\bn=)/.test(mei)) {
        let n = 0;
        if (!toolkit!.loadData(mei.replace(/<measure\b(?![^>]*\bn=)/g, () => `<measure n="${++n}"`))) return null;
      }
    }
    const systems: ScoreSystem[] = [];
    const pages = toolkit!.getPageCount();
    for (let p = 1; p <= pages; p++) {
      const slice = drawSystem(session, toolkit!.renderToSVG(p), options, widthPx);
      if (slice) {
        systems.push(slice.system);
        left = Math.min(left, slice.left);
      }
    }
    return systems;
  };
  let systems = engrave(0);
  // A brace or bracket joining staves, or a bar number centred on their
  // left edge, stands left of them, past the measure's edge: engraved again
  // with a left margin that takes it, the staves indented as far.
  const overhang = -left;
  if (systems && overhang > 0.5) systems = engrave(Math.ceil(overhang + 1));
  const result: ScoreRender = systems
    ? { systems, ...meta }
    : { systems: [], error: toolkit.getLog().trim() || `the ${format} source did not load`, ...meta };
  if (key === undefined) return result;
  cache.set(key, result);
  if (cache.size > MAX_CACHE) {
    const first = cache.keys().next().value;
    if (first !== undefined) cache.delete(first);
  }
  return result;
}
