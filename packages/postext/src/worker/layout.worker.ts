/// <reference lib="webworker" />

/**
 * `postext/worker/entry`: the worker behind `createLayoutWorker`. Bundlers
 * that resolve `new Worker(new URL(…, import.meta.url))` pick it up from the
 * client; hosts that build their own worker import this module.
 *
 * @module
 */

import { buildDocumentAsync, BuildCancelledError, createLayoutTapes, type LayoutTapes } from '../pipeline/index.js';
import { referenceCheckpoints, type BuildPassInfo } from '../pipeline/build.js';
import { initMathEngine, initMathSpeech, isMathReady } from '../math/index.js';
import { documentLanguageOf } from '../hyphenation/locale.js';
import { contentHasScore, initMusicEngine, isMusicReady } from '../music/index.js';
import { contentNeedsWordLists, loadContentWordLists } from '../measure/wordLists/index.js';
import { contentHasMath } from '../parse/inlineSnippet.js';
import { citationEngine, ensureCitationEngine, mayNeedCitations } from '../citations/registry.js';
import { createMeasurementCache, evictFontFamilies } from '../measure/index.js';
import type { MeasurementCache } from '../measure/index.js';
import type { BuildStats, RequestMessage, ResponseMessage, FontPayload, SessionWasmSource } from './protocol.js';
import { documentFontFamilies, fontFaceDescriptors, unavailableFontFamilies } from './fonts.js';
import { createFontGenerations, installFontGenerations } from './fontGenerations.js';
import { forgetFontFiles, keepFontFiles, keptFamilies, measuredByCanvas, measureMode, setMeasureMode } from './fontFiles.js';
import { forgetFontCoverage, installGlyphProbe, registerFontCoverage } from '../fonts/glyphFallback.js';
import type { PostextConfig, PostextContent, Resource } from '../types.js';
import type { VDTDocument } from '../vdt.js';
import { makePatch, sentWhole, textChange, type SentDocument } from './docPatch.js';
import { holdConfig } from '../pipeline/config.js';
import { documentCacheKey } from './cacheKey.js';
import { nextTask } from '../pipeline/build/schedule.js';
import type { NativeBuild } from '../vdt/nativeLayout.js';
import { nativeBuild, nativePublish, nativeEngineOn, nativeMessage, refusalEnded, setNativeEngine } from './nativeEngine.js';
import { packagedLayout } from '../knuthPlass/wasm/target.js';
import { encodeCompactVdt } from '../vdt/compact.js';

const ctx: DedicatedWorkerGlobalScope = self as unknown as DedicatedWorkerGlobalScope;

const registeredFaces = new Set<string>();
// Faces may reach the worker after it has measured (#760): a canvas here
// never looks at the font set again for a shorthand it has resolved, so
// every `font` set in this worker goes through the families' generations
// (see ./fontGenerations.ts).
const fontGenerations = createFontGenerations();
installFontGenerations(fontGenerations);
const measurementCache: MeasurementCache = createMeasurementCache();
let currentBuildId: number | null = null;
let cancelRequestedFor: number | null = null;
/** The last few documents built, by the fingerprint the host sent with
 *  the build (`cacheKey`): a chapter paginated in the background and then
 *  opened, or opened again, costs no pass. Dropped whenever the fonts
 *  change, as the measurements are. */
const DOC_CACHE_SLOTS = 8;
const docCache = new Map<string, CachedDocument>();

/** A document kept, with the engine that laid it out and why it was. */
type CachedDocument = { native: NativeBuild } | { doc: VDTDocument; by: Pick<BuildStats, 'engine' | 'engineReason'> };

function docCacheGet(key: string): CachedDocument | undefined {
  const hit = docCache.get(key);
  if (hit) {
    docCache.delete(key);
    docCache.set(key, hit);
  }
  return hit;
}

function docCachePut(key: string, doc: CachedDocument): void {
  docCache.delete(key);
  docCache.set(key, doc);
  if (docCache.size > DOC_CACHE_SLOTS) {
    const oldest = docCache.keys().next().value;
    if (oldest !== undefined) docCache.delete(oldest);
  }
}

/** The tapes of the document being edited (`tapesKey` in the protocol,
 *  #1640): one document's at a time. */
let heldTapes: { key: string; tapes: LayoutTapes; sent?: SentDocument; /** The text `sent` was laid out from. */ text?: string } | null = null;
let docSeq = 0;

/** A chapter laid out on fewer pages is laid out without tapes (#1650):
 *  measured on the showcase books, recording costs more than it saves
 *  below about this many pages, and the time is small either way. */
const TAPES_REST_BELOW_PAGES = 24;

function tapesOf(key: string): LayoutTapes {
  if (heldTapes?.key !== key) heldTapes = { key, tapes: createLayoutTapes({ restBelowPages: TAPES_REST_BELOW_PAGES }) };
  return heldTapes.tapes;
}

/** The resource list of the last build that carried one, by fingerprint. */
let heldResources: { key: string; resources: Resource[] } | null = null;

/** The build's content with its resources filled in from the held list
 *  when the message left them out (see `resourcesKey` in the protocol). */
function withHeldResources(content: PostextContent, resourcesKey: string | undefined): PostextContent {
  if (!resourcesKey) return content;
  if (content.resources) {
    heldResources = { key: resourcesKey, resources: content.resources };
    return content;
  }
  if (heldResources?.key === resourcesKey) return { ...content, resources: heldResources.resources };
  return content;
}

let heldConfig: { key: number; config: PostextConfig } | null = null;

/** The build as it is laid out: its settings and its resources filled in
 *  from the ones held when the message left them out. Read when the
 *  message arrives, and not when its turn comes: a build cancelled while
 *  it waited still brought what the next one leaves out. */
function withHeld(msg: BuildRequest): BuildRequest {
  const content = withHeldResources(msg.content, msg.resourcesKey);
  let config = msg.config;
  if (msg.configKey !== undefined) {
    if (config) {
      heldConfig = { key: msg.configKey, config };
      // Read from the message and kept here: nothing changes it in place.
      holdConfig(config);
    } else if (heldConfig?.key === msg.configKey) config = heldConfig.config;
    else throw new Error('The layout worker does not hold the settings the build names');
  }
  return content === msg.content && config === msg.config ? msg : { ...msg, content, config };
}

function faceKey(p: Pick<FontPayload, 'family' | 'weight' | 'style' | 'unicodeRange'>): string {
  return `${p.family}|${p.weight}|${p.style}|${p.unicodeRange ?? ''}`;
}

/** Whether each font family the documents used could be found in the
 *  worker (registered or installed), until the fonts change. */
const familyAvailable = new Map<string, boolean>();
let probeContext: OffscreenCanvasRenderingContext2D | null | undefined;

function measureWidth(font: string, text: string): number {
  if (probeContext === undefined) probeContext = new OffscreenCanvas(1, 1).getContext('2d');
  if (!probeContext) return 0;
  probeContext.font = font;
  return probeContext.measureText(text).width;
}

/** The families of `doc` the worker measured with a fallback font: a worker
 *  has its own font set, so a web font the page loaded is not there until
 *  `registerFonts` sends it. */
function missingFonts(doc: VDTDocument): string[] | undefined {
  if (typeof OffscreenCanvas === 'undefined') return undefined;
  const families = documentFontFamilies(doc);
  // A registered family is there, even one whose faces cover only some
  // scripts (a symbol font) and so would fail the Latin probe.
  const registered = new Set([...registeredFaces].map((key) => key.split('|', 1)[0]!));
  for (const f of families) if (registered.has(f)) familyAvailable.set(f, true);
  const unchecked = families.filter((f) => !familyAvailable.has(f));
  if (unchecked.length > 0) {
    const missing = new Set(unavailableFontFamilies(unchecked, measureWidth));
    for (const f of unchecked) familyAvailable.set(f, !missing.has(f));
  }
  const out = families.filter((f) => familyAvailable.get(f) === false);
  return out.length > 0 ? out : undefined;
}

// The glyph probe (#1105): declared before the first build measures, so
// the builds report the characters a face lacks (`glyphFallback`).
const glyphProbe = packagedLayout ? undefined : installGlyphProbe().catch(() => false);

async function registerFonts(faces: FontPayload[]): Promise<void> {
  if (packagedLayout) {
    // The Rust worker reads the original bytes. A font need not be
    // installed in a browser to shape text in an off-screen document.
    await keepFontFiles(faces.map(face => ({ key: faceKey(face), face })));
    if (faces.length) docCache.clear();
    return;
  }
  const fontSet = (ctx as unknown as { fonts?: FontFaceSet }).fonts;
  if (!fontSet) return;
  await glyphProbe;
  const added = new Set<string>();
  // Loaded side by side, added in the order they were sent (#629): a
  // family's slices overlap at a few code points, where the order decides.
  const loaded = await Promise.all(
    faces.map(async (face) => {
      const key = faceKey(face);
      if (registeredFaces.has(key)) return null;
      // What the file covers, from its `cmap` when it is a TrueType or
      // OpenType file (a WOFF2 one is left to the probe).
      registerFontCoverage(face.family, face.weight, face.style, new Uint8Array(face.buffer), face.unicodeRange);
      try {
        const ff = new FontFace(face.family, face.buffer, fontFaceDescriptors(face));
        await ff.load();
        return { key, ff, family: face.family, face };
      } catch (err) {
        console.warn('[postext/worker] failed to register font', face.family, err);
        return null;
      }
    }),
  );
  const files: { key: string; face: FontPayload }[] = [];
  for (const entry of loaded) {
    if (!entry || registeredFaces.has(entry.key)) continue;
    fontSet.add(entry.ff);
    registeredFaces.add(entry.key);
    added.add(entry.family);
    files.push({ key: entry.key, face: entry.face });
  }
  await keepFontFiles(files);
  // Any build that measured text in these families before their faces
  // landed used fallback metrics: drop those measurements (the widths, the
  // blocks of the measurement cache at its next lookup, pretext's glyph
  // cache) so the next build re-measures with the real glyphs, under a
  // shorthand the canvas resolves anew (#760).
  if (added.size > 0) {
    fontGenerations.changed(added);
    evictFontFamilies(added);
    docCache.clear();
    familyAvailable.clear();
  }
}

function unregisterFonts(families: string[]): void {
  if (packagedLayout) {
    forgetFontFiles(families);
    docCache.clear();
    return;
  }
  const fontSet = (ctx as unknown as { fonts?: FontFaceSet }).fonts;
  if (!fontSet) return;
  const targets = new Set(families);
  const toRemove: FontFace[] = [];
  fontSet.forEach((ff) => {
    if (targets.has(ff.family)) toRemove.push(ff);
  });
  for (const ff of toRemove) {
    try { fontSet.delete(ff); } catch { /* ignore */ }
  }
  forgetFontCoverage(families);
  forgetFontFiles(families);
  for (const key of Array.from(registeredFaces)) {
    const family = key.split('|', 1)[0]!;
    if (targets.has(family)) registeredFaces.delete(key);
  }
  // A dropped face may have been cached against old glyph metrics, and
  // the canvas still holds it for the shorthands it resolved (#760).
  fontGenerations.changed(families);
  evictFontFamilies(families);
  docCache.clear();
  familyAvailable.clear();
}

const PROGRESS_INTERVAL_MS = 80;

/** Minimum page count for automatic zero-copy compact VDT transfer (#2408). */
const COMPACT_TRANSFER_MIN_PAGES = 16;

function post(msg: ResponseMessage, transfer?: Transferable[]): void {
  if (transfer && transfer.length > 0) ctx.postMessage(msg, transfer);
  else ctx.postMessage(msg);
}

function postBuiltDoc(
  id: number,
  doc: VDTDocument | null,
  stats: Extract<ResponseMessage, { kind: 'built' }>['stats'],
  compact: boolean | undefined,
  docSeq?: number,
): void {
  const useCompact = doc !== null && (compact === true || (compact !== false && doc.pages.length >= COMPACT_TRANSFER_MIN_PAGES));
  if (useCompact) {
    const bytes = encodeCompactVdt(doc);
    post({ kind: 'built', id, doc: null, compactVdt: bytes.buffer, stats, ...(docSeq !== undefined ? { docSeq } : {}) }, [bytes.buffer]);
  } else {
    post({ kind: 'built', id, doc, stats, ...(docSeq !== undefined ? { docSeq } : {}) });
  }
}

/** Send a document that the native engine laid out: its bytes go as they
 *  are, or a copy when the cache keeps them. */
function postNative(msg: BuildRequest, build: NativeBuild, stats: Extract<ResponseMessage, { kind: 'built' }>['stats'], kept: boolean, seq?: number): void {
  if (build.missingFonts.length) stats.missingFonts = build.missingFonts;
  if (msg.wantDoc === false) {
    post({ kind: 'built', id: msg.id, doc: null, stats });
    return;
  }
  const native = nativeMessage(kept ? { ...build, tree: build.tree.slice() } : build, msg.haveDoc);
  post({ kind: 'built', id: msg.id, doc: null, native, stats, ...(seq !== undefined ? { docSeq: seq } : {}) }, [native.tree]);
}

function serializeError(err: unknown): { message: string; stack?: string } {
  if (err instanceof Error) return { message: err.message, stack: err.stack };
  return { message: String(err) };
}

type BuildRequest = Extract<RequestMessage, { kind: 'build' }>;

// Builds run one at a time, in the order they arrived: the build itself
// yields between passes (so a cancel can land), and two builds interleaved
// on the same measurement cache and hyphenator would step on each other.
type Job = BuildRequest | Extract<RequestMessage, { kind: 'publish' }>;
const queue: Job[] = [];
let pumping = false;

/** Font and measure changes, one after another; a build waits for the
 *  ones sent before it. */
let settling: Promise<unknown> = Promise.resolve();

function settle<T>(change: () => Promise<T>): Promise<T> {
  const next = settling.then(change);
  settling = next.catch(() => undefined);
  return next;
}

/** Measure with `measure` (#1944), dropping every measurement made the
 *  other way. */
async function measureWith(measure: 'harfbuzz' | 'canvas', wasm?: string | ArrayBuffer): Promise<{ measure: 'harfbuzz' | 'canvas'; reason?: string }> {
  if (packagedLayout) {
    return measure === 'harfbuzz' ? { measure } : { measure: 'harfbuzz', reason: 'native layout measures from font files' };
  }
  const before = measureMode();
  const result = await setMeasureMode(measure, wasm);
  if (result.measure !== before) {
    const families = [...new Set([...keptFamilies(), ...[...registeredFaces].map((key) => key.split('|', 1)[0]!)])];
    fontGenerations.changed(families);
    evictFontFamilies(families);
    docCache.clear();
  }
  return result;
}

/** Lay out with `engine` (#2725) from the next build on. */
async function useEngine(engine: 'typescript' | 'native', wasm?: SessionWasmSource, packagedId?: string): Promise<{ engine: 'typescript' | 'native'; reason?: string }> {
  docCache.clear();
  if (packagedLayout) {
    await setNativeEngine(engine === 'native' ? wasm : undefined, packagedId);
    return engine === 'native' ? { engine } : { engine: 'native', reason: 'the reference engine requires a source checkout' };
  }
  if (engine === 'native' && wasm === undefined) return { engine: 'typescript', reason: 'the native engine needs its WASM module (sessionWasm)' };
  try {
    await setNativeEngine(engine === 'native' ? wasm : undefined);
    return { engine };
  } catch (err) {
    return { engine: nativeEngineOn() ? 'native' : 'typescript', reason: `the native engine did not load: ${serializeError(err).message}` };
  }
}

async function pump(): Promise<void> {
  if (pumping) return;
  pumping = true;
  try {
    for (;;) {
      await settling;
      const msg = queue.shift();
      if (!msg) break;
      await runBuild(msg);
    }
  } finally {
    pumping = false;
  }
}

/** The document of a build in what the native engine remembers: a chapter
 *  being edited by its name, any other by its text. */
const nativeName = (msg: BuildRequest): string => msg.tapesKey ?? msg.content.markdown;

/** Lay a build out with the native engine and send it: null when that is
 *  done, or the build was cancelled, else why it is for the TypeScript one. */
async function buildNative(msg: BuildRequest, cacheKey: string | undefined): Promise<string | null> {
  const { content } = msg;
  // The engine does not stop for a message. A build that another one took
  // the place of while the one before ran is cancelled here (#2805).
  await nextTask();
  const cancelled = (): boolean => {
    if (cancelRequestedFor === msg.id) post({ kind: 'cancelled', id: msg.id });
    return cancelRequestedFor === msg.id;
  };
  if (cancelled()) return null;
  if (!isMusicReady() && contentHasScore(content)) {
    await initMusicEngine().catch((err: unknown) => console.error(err));
    if (cancelled()) return null;
  }
  const startedAt = performance.now();
  const seq = msg.tapesKey !== undefined && msg.wantDoc !== false ? ++docSeq : undefined;
  const build = await nativeBuild(nativeName(msg), content, msg.config, seq === undefined ? undefined : { seq, have: msg.haveDoc });
  if ('reason' in build) return build.reason;
  const keep = cacheKey !== undefined && msg.tapesKey === undefined;
  const stats = { passes: [], totalMs: performance.now() - startedAt, engine: 'native' as const };
  if ('doc' in build) {
    if (keep) docCachePut(cacheKey, { doc: build.doc, by: { engine: 'native' } });
    postBuiltDoc(msg.id, msg.wantDoc === false ? null : build.doc, stats, msg.compact);
    return null;
  }
  if (keep) docCachePut(cacheKey, { native: build });
  postNative(msg, build, { ...stats, ...(build.reflow ? { reflow: build.reflow } : {}) }, keep, seq);
  return null;
}

async function runBuild(msg: Job): Promise<void> {
  currentBuildId = msg.id;
  try {
    if (msg.kind === 'publish') {
      const { id, input } = msg;
      const reply = await nativePublish(input, () => cancelRequestedFor === id, progress => post({ kind: 'progress', id, progress }));
      const transfer = [reply.bytes.buffer, ...(reply.document ? [reply.document.tree.buffer] : [])] as ArrayBuffer[];
      if (cancelRequestedFor === id) post({ kind: 'cancelled', id });
      else post({ kind: 'published', id, reply }, transfer);
      return;
    }
    const content = msg.content;
    // The editing layout (`content.editing`) is another document than the
    // one a host's fingerprint names without it.
    const cacheKey = documentCacheKey(msg.cacheKey, content);
    const cached = cacheKey ? docCacheGet(cacheKey) : undefined;
    if (cached && 'native' in cached) {
      postNative(msg, cached.native, { passes: [], totalMs: 0, cached: true, engine: 'native' }, true);
      return;
    }
    if (cached) {
      postBuiltDoc(msg.id, msg.wantDoc === false ? null : cached.doc, { passes: [], totalMs: 0, cached: true, ...cached.by }, msg.compact);
      return;
    }
    if (packagedLayout && !nativeEngineOn()) await setNativeEngine(undefined);
    const engineReason = nativeEngineOn() ? await buildNative(msg, cacheKey) : undefined;
    if (engineReason === null) return;
    if (packagedLayout || !referenceCheckpoints) throw new Error(`postext: native layout unavailable (${engineReason})`);
    await glyphProbe;
    // Bring MathJax up before the build path calls renderMath — otherwise
    // the VDT receives placeholder MathRenders and inline formulas paint as
    // grey boxes instead of glyphs. Skipped for docs that contain no `$…$`,
    // in the text or in a caption, a note or a table cell (#541).
    // The citation engine (when the host set a loader) before a document
    // that cites works.
    // A chapter placing a figure whose caption cites (#529) needs it too.
    if (!citationEngine() && (mayNeedCitations(content.markdown) || content.citations?.captions !== undefined)) {
      await ensureCitationEngine();
    }
    if (!isMathReady() && contentHasMath(content)) {
      await initMathEngine();
      if (cancelRequestedFor === msg.id) {
        post({ kind: 'cancelled', id: msg.id });
        return;
      }
    }
    // The speech engine, for a book whose formulas are named by speech
    // (#1979): a build it could not start for reports it (`math`
    // `speechFallback`), as the PDF and EPUB written here would carry TeX.
    const math = msg.config?.math;
    if (math?.altText === 'speech' && isMathReady()) {
      await initMathSpeech(math.speech?.locale ?? documentLanguageOf(msg.config), math.speech?.style).catch(() => undefined);
    }
    // The word lists of Thai, Lao, Khmer and Myanmar text (#2015), so its
    // lines break between the lists' words from the first build.
    if (contentNeedsWordLists(content)) await loadContentWordLists(content).catch(() => undefined);
    // The music engraver (#1172), for a document with a notation fence.
    // A failed start leaves the scores as placeholders.
    if (!isMusicReady() && contentHasScore(content)) {
      await initMusicEngine().catch((err: unknown) => console.error(err));
      if (cancelRequestedFor === msg.id) {
        post({ kind: 'cancelled', id: msg.id });
        return;
      }
    }
    // Progress goes out at most every PROGRESS_INTERVAL_MS, so a long
    // build paints a moving bar without flooding the main thread. A message
    // per new page was several hundred per build of a long chapter, a
    // fifth of the build's time on this thread and as many tasks on the
    // main one (#1623).
    let lastProgressAt = 0;
    const passes: BuildPassInfo[] = [];
    const startedAt = performance.now();
    const tapes = msg.tapesKey !== undefined && msg.wantDoc !== false ? tapesOf(msg.tapesKey) : undefined;
    // A short chapter is laid out whole (#1650): every page a new object.
    const rested = tapes !== undefined && referenceCheckpoints.tapesRest(tapes);
    const doc = await buildDocumentAsync(content, msg.config, measurementCache, {
      ...(tapes ? { tapes } : {}),
      shouldCancel: () => cancelRequestedFor === msg.id,
      onPass: (info) => { passes.push(info); },
      onProgress: (progress) => {
        const now = Date.now();
        if (now - lastProgressAt < PROGRESS_INTERVAL_MS) return;
        lastProgressAt = now;
        post({ kind: 'progress', id: msg.id, progress });
      },
    });
    if (cancelRequestedFor === msg.id) {
      post({ kind: 'cancelled', id: msg.id });
    } else {
      // A document built with tapes is not kept: the next build of its
      // chapter moves the places in the source of its pages in place.
      const families = documentFontFamilies(doc);
      // The text no longer has the families that kept it from the native
      // engine: it is asked after all.
      if (engineReason && refusalEnded(nativeName(msg), families) && await buildNative(msg, cacheKey) === null) return;
      const by = { engine: 'typescript' as const, ...(engineReason ? { engineReason } : {}) };
      if (cacheKey && msg.tapesKey === undefined) docCachePut(cacheKey, { doc, by });
      const totalMs = performance.now() - startedAt;
      const missing = missingFonts(doc);
      const byCanvas = measuredByCanvas(families);
      const held = msg.tapesKey !== undefined && heldTapes?.key === msg.tapesKey && msg.wantDoc !== false ? heldTapes : undefined;
      const stats = { passes, totalMs, ...by, measure: measureMode(), ...(missing ? { missingFonts: missing } : {}), ...(byCanvas ? { measuredByCanvas: byCanvas } : {}), ...(held ? { tapes: held.tapes.stats } : {}) };
      if (!held) {
        postBuiltDoc(msg.id, msg.wantDoc === false ? null : doc, stats, msg.compact);
      } else {
        // A document of a chapter being edited goes out as it differs from
        // the one the client holds, when that is the one last sent (#1642).
        const before = held.sent;
        const seq = ++docSeq;
        if (before && msg.haveDoc === before.seq) {
          // Laid out whole, its pages are told from those sent by what
          // they hold (#1792): the ones a key left as they were stay the
          // client's.
          const patch = makePatch(doc, before, rested, () => textChange(held.text ?? content.markdown, content.markdown));
          held.sent = { seq, pages: [...doc.pages], blocks: [...doc.blocks] };
          held.text = content.markdown;
          post({ kind: 'built', id: msg.id, doc: null, patch, docSeq: seq, stats: { ...stats, pagesSent: patch.pages.filter((page) => typeof page !== 'number').length } });
        } else {
          held.sent = sentWhole(doc, seq);
          held.text = content.markdown;
          postBuiltDoc(msg.id, doc, stats, msg.compact, seq);
        }
      }
    }
  } catch (err) {
    if (err instanceof BuildCancelledError) {
      post({ kind: 'cancelled', id: msg.id });
    } else {
      post({ kind: 'error', id: msg.id, ...serializeError(err) });
    }
  } finally {
    if (currentBuildId === msg.id) currentBuildId = null;
    if (cancelRequestedFor === msg.id) cancelRequestedFor = null;
  }
}

ctx.addEventListener('message', async (event: MessageEvent<RequestMessage>) => {
  const msg = event.data;
  switch (msg.kind) {
    case 'registerFonts': {
      try {
        await settle(() => registerFonts(msg.faces));
        post({ kind: 'fontsRegistered', id: msg.id });
      } catch (err) {
        post({ kind: 'error', id: msg.id, ...serializeError(err) });
      }
      return;
    }
    case 'unregisterFonts': {
      try {
        await settle(async () => unregisterFonts(msg.families));
        post({ kind: 'fontsUnregistered', id: msg.id });
      } catch (err) {
        post({ kind: 'error', id: msg.id, ...serializeError(err) });
      }
      return;
    }
    case 'measureWith': {
      try {
        const set = await settle(() => measureWith(msg.measure, msg.harfbuzzWasm));
        post({ kind: 'measureSet', id: msg.id, ...set });
      } catch (err) {
        post({ kind: 'error', id: msg.id, ...serializeError(err) });
      }
      return;
    }
    case 'useEngine': {
      try {
        const set = await settle(() => useEngine(msg.engine, msg.sessionWasm, msg.packagedId));
        post({ kind: 'engineSet', id: msg.id, ...set });
      } catch (err) {
        post({ kind: 'error', id: msg.id, ...serializeError(err) });
      }
      return;
    }
    case 'publish':
    case 'build': {
      try {
        queue.push(msg.kind === 'build' ? withHeld(msg) : msg);
      } catch (err) {
        post({ kind: 'error', id: msg.id, ...serializeError(err) });
        return;
      }
      void pump();
      return;
    }
    case 'cancel': {
      if (currentBuildId === msg.id) {
        cancelRequestedFor = msg.id;
        return;
      }
      // Still waiting its turn: never started, so nothing to interrupt.
      const at = queue.findIndex((q) => q.id === msg.id);
      if (at >= 0) {
        queue.splice(at, 1);
        post({ kind: 'cancelled', id: msg.id });
      }
      return;
    }
    case 'dispose': {
      ctx.close();
      return;
    }
  }
});
