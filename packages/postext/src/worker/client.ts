/**
 * `postext/worker`: lay out documents on a worker, so that the page stays
 * free during a build. `createLayoutWorker().build(content, config)` takes
 * what `buildDocument` takes.
 *
 * @module
 */

import type { PostextContent, PostextConfig } from '../types.js';
import type { VDTDocument } from '../vdt.js';
import type { BuildProgress } from '../pipeline/build.js';

export type { BuildProgress } from '../pipeline/build.js';
import type { BuildStats, FontPayload, NativeDocumentMessage, RequestMessage, ResponseMessage } from './protocol.js';
import { cdnWorkerEntryUrl } from './entryUrl.js';
import { fontSampleText, prepareFonts, type FontReport, type PrepareFontsOptions } from '../fonts/prepare.js';
import { registeredFontFiles } from '../svg/fontRegistry.js';
import { featureFamilyParts, fontFeatureSettings, isFeatureFamily } from '../fonts/figureStyle.js';
import { familyFaceSettings, noteFontInstances } from '../fonts/variationFamilies.js';
import { STANDARD_FONT_VARIANTS } from '../fonts/usage.js';
import { loadLayoutEngine } from '../knuthPlass/wasm/engine.js';
import { packagedLayoutId } from '../knuthPlass/wasm/target.js';
import { sendEngineRequest } from './engineRequest.js';

/** A fetch that fetches nothing: files the registry holds the bytes of only. */
const IN_HAND: typeof fetch = () => Promise.reject(new Error('not in hand'));
import { applyDocumentPatch } from './docPatch.js';
import { decodeCompactVdt } from '../vdt/compact.js';
import { documentOfChanges, documentOfTree } from '../vdt/nativeTree.js';
import type { ResolvedConfig } from '../vdt/document.js';

/** `config` as text, or nothing for one that has no text (a cycle). */
function configText(config: PostextConfig): string | undefined {
  try {
    return JSON.stringify(config);
  } catch {
    return undefined;
  }
}

import type { PublicationInput, PublicationOptions, PublishedBook, PrintPdfInput, PrintedPdf, PrintReply } from './print.js';
export type { PublicationInput, PublicationOptions, PublishedBook, PublicationCover, PublicationFace, PrintPdfInput, PrintedPdf } from './print.js';
export type { BuildStats, FontPayload } from './protocol.js';
/** Fingerprint for cache keys. Undefined in the reference checkout. */
export { packagedLayoutId };
/** Share one compilation with layout and export workers. Each worker
 *  instantiates the module in its own memory. */
export async function packagedLayoutModule(): Promise<WebAssembly.Module | undefined> {
  return packagedLayoutId ? (await loadLayoutEngine()).module : undefined;
}
export type { BuildPassInfo } from '../pipeline/build.js';

/** A face for `registerFonts`: a `FontPayload` whose CSS weight may also be
 *  a number (`700` as well as `'700'` or `'bold'`). */
export type FontPayloadInput = Omit<FontPayload, 'weight'> & { weight: string | number };

/** Options of a build on the worker: how to cancel it, how to follow it, and
 *  the keys that save sending things again. */
export interface BuildOptions {
  signal?: AbortSignal;
  /** Called as the worker's placement advances (throttled by the worker). */
  onProgress?: (progress: BuildProgress) => void;
  /** Called with the finished build's pass timings, right before it resolves. */
  onStats?: (stats: BuildStats) => void;
  /** Fingerprint of `content.resources`. Consecutive builds with the same
   *  key ship the list once; the worker keeps it (see the protocol). */
  resourcesKey?: string;
  /** Fingerprint of the whole build; the worker answers a repeat from its
   *  document cache (see the protocol). */
  cacheKey?: string;
  /** @internal False: keep the document in the worker only (see `warm`). */
  wantDoc?: boolean;
  /** Experimental: the document this build is a new state of, a name of
   *  the host's choosing (a chapter's id). The worker lays it out from
   *  the page before the edit, with what the last build under that name
   *  left (see `tapesKey` in the protocol). */
  tapesKey?: string;
  /** Transfer the finished document as a zero-copy compact binary buffer
   *  (`PVDT`, #2408). Defaults to automatic for large documents. */
  compact?: boolean;
}

/** A running layout worker: give it fonts, build documents on it, `dispose`
 *  to end it. */
export interface LayoutWorkerHandle {
  /** Compose and publish on a separate native handle with the worker's
   *  registered faces. No page tree crosses the boundary unless requested. */
  publish?(input: PublicationInput, options?: PublicationOptions): Promise<PublishedBook>;
  /** Convenience form of `publish` for a PDF. */
  printPdf?(input: PrintPdfInput, options?: PublicationOptions): Promise<PrintedPdf>;
  registerFonts(faces: FontPayloadInput[]): Promise<void>;
  /** Drop every face whose family matches one of `families` from the worker's
   *  face set so the next `registerFonts` for that family takes effect
   *  instead of being deduped against a stale face. */
  unregisterFonts(families: string[]): Promise<void>;
  /** Lay `content` out. Its options travel with it: `{ markdown, editing:
   *  true }` asks for the editing layout (`PostextContent.editing`), with
   *  or without `tapesKey`. */
  build(
    content: PostextContent,
    config?: PostextConfig,
    opts?: BuildOptions,
  ): Promise<VDTDocument>;
  /** Build into the worker's document cache without sending the document
   *  back (`cacheKey` required): the next `build` with that key is a hit. */
  warm(
    content: PostextContent,
    config: PostextConfig | undefined,
    opts: BuildOptions & { cacheKey: string },
  ): Promise<void>;
  /**
   * `prepareFonts` on the page (#629), then the files of every face it
   * found that the font registry holds — the resolver's, a bundle's, the
   * page's readable `@font-face` rules — sent with `registerFonts`: the
   * worker has a font set of its own. Resolves with the page's report.
   */
  prepareFonts?(content: PostextContent, config?: PostextConfig, options?: PrepareFontsOptions): Promise<FontReport>;
  /**
   * Measure text from the font files sent with `registerFonts`, with
   * HarfBuzz (`'harfbuzz'`, #1944), or with the worker's canvas
   * (`'canvas'`). Builds sent after this call measure the new way.
   * Resolves with the measure in effect: still the canvas when HarfBuzz's
   * binary could not be loaded (`reason` says why). Optional, as
   * `prepareFonts` is, for a handle written by hand (a test's stub).
   */
  measureWith?(measure: MeasureMode, options?: { harfbuzzWasm?: string | URL | ArrayBuffer }): Promise<{ measure: MeasureMode; reason?: string }>;
  /**
   * Choose an engine in a reference checkout (#2725). A distribution
   * always uses the native engine and returns a reason if asked for
   * TypeScript. Module or composition errors reject the operation.
   */
  useEngine?(engine: LayoutEngine, options?: { sessionWasm?: SessionWasm; packagedId?: string }): Promise<{ engine: LayoutEngine; reason?: string }>;
  dispose(): void;
}

/** The reference engine in a checkout, or Rust compiled to WebAssembly. */
export type LayoutEngine = 'typescript' | 'native';

/** A trusted engine URL, its bytes, or a compiled module shared by workers.
 *  Supply it from application code only, never from document content. */
export type SessionWasm = string | URL | ArrayBuffer | WebAssembly.Module;

/** How a layout worker measures text (#1944). */
export type MeasureMode = 'harfbuzz' | 'canvas';

// Keep the compact copy only until the first preflight. In particular
// this closure does not retain the worker, the manuscript or the PDF.
function deferredPages(value: PrintReply['document']): () => VDTDocument {
  let opened: VDTDocument;
  return () => {
    if (value) {
      opened = documentOfTree(value.tree, value.config, value.faces, value.originals);
      value = undefined;
    }
    return opened;
  };
}

interface Pending {
  resolve: (value: unknown) => void;
  reject: (err: unknown) => void;
  onAbort?: () => void;
  provideCover?: PublicationOptions['provideCover'];
  onProgress?: (progress: BuildProgress) => void;
  onStats?: (stats: BuildStats) => void;
  /** The name of the document being edited the build was sent under. */
  tapesKey?: string;
}

/** Options of `createLayoutWorker`. */
export interface CreateLayoutWorkerOptions {
  /**
   * Allows consumers to provide their own Worker instance. Useful for build
   * tooling that needs to control the worker URL resolution.
   */
  worker?: Worker;
  /**
   * URL of the worker entry module (`postext/worker/entry`) to start, when
   * it is not the file next to this module — a copy on your server, or a
   * CDN build such as `https://esm.sh/postext@1.4.2/worker/entry`. A URL on
   * another origin is started through a same-origin blob module that
   * imports it (a worker script must be same-origin; the CDN must allow
   * CORS). Ignored when `worker` is given.
   */
  url?: string | URL;
  /**
   * How the worker measures text: `'harfbuzz'` (the default since #1945)
   * from the font files sent with `registerFonts`, so a book breaks into
   * the same lines in every browser, in Node and in the CLI; `'canvas'`
   * with the worker's canvas, as up to 1.118, kept for one release. The
   * same as calling `measureWith` first. Where HarfBuzz cannot be loaded
   * the worker measures with the canvas and says why on the console.
   */
  measure?: MeasureMode;
  /** Where HarfBuzz's binary (`harfbuzz.wasm`) is, or its bytes: by
   *  default beside the engine's `postext/shaping` module, then the
   *  harfbuzzjs release on jsDelivr and esm.sh. */
  harfbuzzWasm?: string | URL | ArrayBuffer;
  /**
   * The installed 2.x worker starts its bundled Rust engine automatically.
   * In a reference checkout, pass `'native'` and `sessionWasm` to compare
   * it with the original TypeScript engine.
   */
  engine?: LayoutEngine;
  /** The WASM module of the native engine (`postext_session.wasm`). */
  sessionWasm?: SessionWasm;
}

function pageLocation(): { origin?: string; href?: string } | undefined {
  return (globalThis as { location?: { origin?: string; href?: string } }).location;
}

/** Start a module worker at `url`, wrapped in a same-origin blob module when
 *  the page is on another origin. */
function startModuleWorker(url: string, pageOrigin: string | undefined): { worker: Worker; objectUrl?: string } {
  if (pageOrigin === undefined || new URL(url).origin === pageOrigin) {
    return { worker: new Worker(url, { type: 'module' }) };
  }
  const objectUrl = URL.createObjectURL(new Blob([`import ${JSON.stringify(url)};\n`], { type: 'text/javascript' }));
  return { worker: new Worker(objectUrl, { type: 'module' }), objectUrl };
}

function spawnLayoutWorker(options?: CreateLayoutWorkerOptions): { worker: Worker; objectUrl?: string } {
  if (options?.worker) return { worker: options.worker };
  const location = pageLocation();
  const pageOrigin = location?.origin && location.origin !== 'null' ? location.origin : undefined;
  if (options?.url !== undefined) return startModuleWorker(new URL(String(options.url), location?.href).href, pageOrigin);
  // Loaded from a CDN (esm.sh): the file next to this module is not served
  // there, and would be cross-origin anyway; start the CDN's worker entry.
  const cdnEntry = cdnWorkerEntryUrl(import.meta.url, pageOrigin);
  if (cdnEntry) return startModuleWorker(cdnEntry, pageOrigin);
  // Bundlers (Vite, webpack, Next.js) recognise this exact expression and
  // emit the worker as a chunk of its own: keep it inline.
  return { worker: new Worker(new URL('./layout.worker.js', import.meta.url), { type: 'module' }) };
}

/** Start a worker that lays out documents, so that the page stays free during
 *  a build. */
export function createLayoutWorker(
  options?: CreateLayoutWorkerOptions,
): LayoutWorkerHandle {
  const spawned = spawnLayoutWorker(options);
  const worker = spawned.worker;
  /** The blob wrapper's URL, revoked once the worker has answered (it has
   *  loaded the module by then) or is disposed. */
  let objectUrl = spawned.objectUrl;
  const releaseObjectUrl = () => {
    if (objectUrl) URL.revokeObjectURL(objectUrl);
    objectUrl = undefined;
  };

  let nextId = 1;
  let disposed = false;
  const lifetime = new AbortController();
  const pending = new Map<number, Pending>();
  /** Fingerprint of the resource list the worker holds (messages are
   *  handled in order, so once sent it is there for every later build). */
  let sentResourcesKey: string | null = null;
  /** The settings the worker holds, as their text, and the number they
   *  were sent under (#1813): a build with the same settings names the
   *  number and leaves them out. */
  let sentConfig: { key: number; text: string } | null = null;
  /** Families already reported as missing in the worker (warned once). */
  const reportedMissingFonts = new Set<string>();
  /** The document of the chapter being edited (`tapesKey`) as last given
   *  to the host, and the number the worker sent it under (#1642): the
   *  next one may come as a patch against it. */
  let heldDoc: { key: string; seq: number; doc: VDTDocument } | null = null;

  /** The resolved settings that the worker last sent with a document of
   *  the native engine. */
  let nativeConfig: { key: number; config: ResolvedConfig } | null = null;

  /** The document of a native build. */
  function nativeDoc({ tree, base, configKey, faces }: NativeDocumentMessage): VDTDocument {
    if (nativeConfig?.key !== configKey) throw new Error('The layout worker names settings that the client does not hold');
    if (base === undefined) return documentOfTree(new Uint8Array(tree), nativeConfig.config, faces);
    if (heldDoc?.seq !== base) throw new Error('The layout worker sent changes of a document the client does not hold');
    return documentOfChanges(new Uint8Array(tree), heldDoc.doc, nativeConfig.config, faces);
  }

  worker.addEventListener('message', (event: MessageEvent<ResponseMessage>) => {
    releaseObjectUrl();
    const msg = event.data;
    // Kept also when the build it came with was cancelled: the worker does
    // not send them twice.
    if (msg.kind === 'built' && msg.native?.config) nativeConfig = { key: msg.native.configKey, config: msg.native.config };
    const entry = pending.get(msg.id);
    if (!entry) return;
    switch (msg.kind) {
      case 'progress':
        entry.onProgress?.(msg.progress);
        return;
      case 'built':
        pending.delete(msg.id);
        for (const family of msg.stats.missingFonts ?? []) {
          if (reportedMissingFonts.has(family)) continue;
          reportedMissingFonts.add(family);
          console.warn(
            `[postext/worker] "${family}" is not available inside the layout worker, so its text was measured with a fallback font. `
            + 'A worker does not share the page\'s fonts: send the faces with registerFonts() before building.',
          );
        }
        entry.onStats?.(msg.stats);
        try {
          let doc = msg.native ? nativeDoc(msg.native) : msg.doc ?? (msg.compactVdt ? decodeCompactVdt(new Uint8Array(msg.compactVdt)) : null);
          // A document that comes as it differs from the one held: put
          // together here. The worker patches only against the number it
          // was told, so the held one is that document.
          if (msg.patch && heldDoc && heldDoc.seq === msg.patch.base) doc = applyDocumentPatch(msg.patch, heldDoc.doc);
          else if (msg.patch) {
            entry.reject(new Error('The layout worker sent a patch against a document the client does not hold'));
            return;
          }
          if (entry.tapesKey !== undefined && doc && msg.docSeq !== undefined) heldDoc = { key: entry.tapesKey, seq: msg.docSeq, doc };
          entry.resolve(doc ?? undefined);
        } catch (err) {
          entry.reject(err);
        }
        return;
      case 'coverRequired': {
        const { id, preview: { pages, document } } = msg;
        const firstPage = document ? deferredPages(document) : () => undefined;
        void (async () => {
          try {
            if (!entry.provideCover) throw new Error('Unexpected request for a cover');
            const cover = await entry.provideCover({ pages, firstPage });
            if (pending.has(id)) send({ kind: 'supplyCover', id, cover });
          } catch (error) {
            if (!pending.delete(id)) return;
            try { send({ kind: 'cancel', id }); } catch { /* disposed */ }
            entry.reject(error);
          }
        })();
        return;
      }
      case 'published': {
        pending.delete(msg.id);
        const { document, ...reply } = msg.reply;
        try {
          if (!document) entry.resolve(reply);
          else if (document.deferred) entry.resolve({ ...reply, readDocument: deferredPages(document) });
          else entry.resolve({ ...reply, document: documentOfTree(document.tree, document.config, document.faces, document.originals) });
        } catch (error) {
          entry.reject(error);
        }
        return;
      }
      case 'fontsRegistered':
        pending.delete(msg.id);
        entry.resolve(undefined);
        return;
      case 'fontsUnregistered':
        pending.delete(msg.id);
        entry.resolve(undefined);
        return;
      case 'measureSet':
        pending.delete(msg.id);
        entry.resolve({ measure: msg.measure, ...(msg.reason ? { reason: msg.reason } : {}) });
        return;
      case 'engineSet':
        pending.delete(msg.id);
        entry.resolve({ engine: msg.engine, ...(msg.reason ? { reason: msg.reason } : {}) });
        return;
      case 'cancelled':
        pending.delete(msg.id);
        entry.reject(new DOMException('Build cancelled', 'AbortError'));
        return;
      case 'error':
        pending.delete(msg.id);
        entry.reject(Object.assign(new Error(msg.message), { stack: msg.stack }));
        return;
    }
  });

  worker.addEventListener('error', (event) => {
    releaseObjectUrl();
    for (const entry of pending.values()) {
      entry.reject(new Error(event.message || 'Worker error'));
    }
    pending.clear();
  });

  function send(msg: RequestMessage, transfer?: Transferable[]): void {
    if (disposed) throw new Error('Layout worker has been disposed');
    if (transfer && transfer.length > 0) worker.postMessage(msg, transfer);
    else worker.postMessage(msg);
  }

  function measureWith(measure: MeasureMode, options: { harfbuzzWasm?: string | URL | ArrayBuffer } = {}): Promise<{ measure: MeasureMode; reason?: string }> {
    const id = nextId++;
    const wasm = options.harfbuzzWasm;
    // A URL is resolved against the page: the worker's own location is
    // the worker script's.
    const harfbuzzWasm = wasm === undefined || wasm instanceof ArrayBuffer ? wasm : new URL(String(wasm), pageLocation()?.href).href;
    return new Promise((resolve, reject) => {
      pending.set(id, { resolve: (value) => resolve(value as { measure: MeasureMode; reason?: string }), reject });
      send({ kind: 'measureWith', id, measure, ...(harfbuzzWasm !== undefined ? { harfbuzzWasm } : {}) });
    });
  }

  if ((options?.measure ?? 'harfbuzz') === 'harfbuzz') {
    measureWith('harfbuzz', { harfbuzzWasm: options?.harfbuzzWasm }).then((set) => {
      if (set.reason) console.warn(`[postext/worker] measuring with the canvas: ${set.reason}`);
    }, () => undefined);
  }

  function useEngine(engine: LayoutEngine, options: { sessionWasm?: SessionWasm; packagedId?: string } = {}): Promise<{ engine: LayoutEngine; reason?: string }> {
    const id = nextId++;
    return new Promise((resolve, reject) => {
      if (disposed) throw new Error('Layout worker has been disposed');
      pending.set(id, { resolve: (value) => resolve(value as { engine: LayoutEngine; reason?: string }), reject });
      const request = { kind: 'useEngine' as const, id, engine, ...(options.packagedId ? { packagedId: options.packagedId } : {}) };
      try {
        sendEngineRequest(send, request, options.sessionWasm, lifetime.signal, pageLocation()?.href);
      } catch (error) {
        pending.delete(id);
        throw error;
      }
    });
  }

  if (options?.engine === 'native') {
    useEngine('native', { sessionWasm: options.sessionWasm }).then((set) => {
      if (set.reason) console.warn(`[postext/worker] laying out with the TypeScript engine: ${set.reason}`);
    }, () => undefined);
  }

  const publish: NonNullable<LayoutWorkerHandle['publish']> = (input, { signal, onComposed, provideCover } = {}) => {
    const id = nextId++;
    return new Promise<PublishedBook>((resolve, reject) => {
      if (provideCover && ((input.format !== 'epub' && input.format !== 'epub-fixed') || input.cover)) {
        return reject(new Error('A cover provider requires an EPUB without a cover'));
      }
      if (signal?.aborted) return reject(new DOMException('Aborted', 'AbortError'));
      const onAbort = () => {
        if (!pending.delete(id)) return;
        try { send({ kind: 'cancel', id }); } catch { /* disposed */ }
        reject(new DOMException('Aborted', 'AbortError'));
      };
      const release = () => signal?.removeEventListener('abort', onAbort);
      signal?.addEventListener('abort', onAbort, { once: true });
      pending.set(id, {
        onProgress: onComposed, provideCover,
        resolve: (value) => { release(); resolve(value as PublishedBook); },
        reject: (error) => { release(); reject(error); },
      });
      try { send({ kind: 'publish', id, input, prepareCover: !!provideCover }); }
      catch (error) { pending.delete(id); release(); reject(error); }
    });
  };

  return {
    measureWith,
    useEngine,
    publish,
    printPdf: (input, options) => publish({ ...input, format: 'pdf' }, options),
    registerFonts(faces) {
      const id = nextId++;
      return new Promise<void>((resolve, reject) => {
        pending.set(id, {
          resolve: () => resolve(),
          reject,
        });
        send(
          { kind: 'registerFonts', id, faces: faces.map((f) => ({ ...f, weight: String(f.weight) })) },
          faces.map((f) => f.buffer),
        );
      });
    },
    unregisterFonts(families) {
      const id = nextId++;
      return new Promise<void>((resolve, reject) => {
        pending.set(id, {
          resolve: () => resolve(),
          reject,
        });
        send({ kind: 'unregisterFonts', id, families });
      });
    },
    async prepareFonts(content, config, options) {
      // The page only gathers the files here: the worker measures (#1945).
      const report = await prepareFonts(content, config, { measure: 'canvas', ...options });
      const codePoints = new Set<number>();
      for (const ch of fontSampleText(content, config)) codePoints.add(ch.codePointAt(0)!);
      // A family's other cuts the page holds already go too (#1849): its
      // italic and bold, which a box or style in that family may set
      // though nothing asked for them. Without them the worker made the
      // italic from the upright, wider than the face the page paints. Only
      // files in hand: nothing is fetched for them.
      const asked = [...report.loaded, ...report.synthesized];
      const families = [...new Set(asked.map((f) => f.family))];
      const extra = families.flatMap((family) => STANDARD_FONT_VARIANTS.map((v) => ({ family, ...v, inHand: true })));
      // A feature family (#1237) is sent as its base family's files with
      // its features.
      const files = (await Promise.all([...asked, ...extra].map(async (f) => {
        const parts = featureFamilyParts(f.family);
        const found = await registeredFontFiles(parts.family, f.weight, f.style, { codePoints, styleSheets: true, ...('inHand' in f ? { fetch: IN_HAND } : {}) });
        if (!isFeatureFamily(f.family)) return found;
        const featureSettings = parts.features.length > 0 ? fontFeatureSettings(parts.features) : undefined;
        // A variation family (#2015): its axes, its named instance read
        // from the first file in hand.
        for (const file of found.slice(0, 1)) noteFontInstances(parts.family, file.bytes);
        const settings = familyFaceSettings(f.family, featureSettings);
        return found.map((file) => ({ ...file, family: f.family, ...settings }));
      }))).flat();
      const seen = new Set<string>();
      const payloads: FontPayloadInput[] = [];
      for (const f of files) {
        const key = `${f.family}|${f.weight}|${f.style}|${f.unicodeRange ?? ''}`;
        if (seen.has(key)) continue;
        seen.add(key);
        // A copy: the transfer detaches the buffer, the registry keeps its own.
        const { featureSettings, variationSettings } = f as { featureSettings?: string; variationSettings?: string };
        payloads.push({ family: f.family, weight: f.weight, style: f.style, unicodeRange: f.unicodeRange, ...(featureSettings ? { featureSettings } : {}), ...(variationSettings ? { variationSettings } : {}), buffer: f.bytes.slice().buffer });
      }
      if (payloads.length > 0) await this.registerFonts(payloads);
      return report;
    },
    warm(content, config, opts) {
      return this.build(content, config, { ...opts, wantDoc: false }).then(() => undefined);
    },
    build(content, config, opts) {
      const id = nextId++;
      return new Promise<VDTDocument>((resolve, reject) => {
        if (opts?.signal?.aborted) {
          reject(new DOMException('Aborted', 'AbortError'));
          return;
        }
        // Abort settles the promise right away and forgets the id: the
        // worker is asked to stop, but whatever it still posts for this
        // build (a `built` it could not interrupt) is dropped on arrival
        // instead of resolving a caller that moved on.
        const onAbort = () => {
          if (!pending.has(id)) return;
          pending.delete(id);
          try { send({ kind: 'cancel', id }); } catch { /* disposed */ }
          reject(new DOMException('Aborted', 'AbortError'));
        };
        if (opts?.signal) {
          opts.signal.addEventListener('abort', onAbort, { once: true });
        }
        pending.set(id, {
          resolve: (v) => resolve(v as VDTDocument),
          reject: (err) => {
            opts?.signal?.removeEventListener('abort', onAbort);
            reject(err);
          },
          onAbort,
          onProgress: opts?.onProgress,
          onStats: opts?.onStats,
          ...(opts?.tapesKey !== undefined ? { tapesKey: opts.tapesKey } : {}),
        });
        let payload = content;
        const resourcesKey = opts?.resourcesKey;
        if (resourcesKey && content.resources) {
          if (sentResourcesKey === resourcesKey) payload = { ...content, resources: undefined };
          else sentResourcesKey = resourcesKey;
        }
        // The settings read as the ones last sent stay in the worker. They
        // are compared by their text, as a build compares them: an object
        // changed in place is sent again.
        let settings = config;
        let configKey: number | undefined;
        const text = config ? configText(config) : undefined;
        if (text !== undefined) {
          if (sentConfig?.text === text) settings = undefined;
          else sentConfig = { key: (sentConfig?.key ?? 0) + 1, text };
          configKey = sentConfig.key;
        }
        send({ kind: 'build', id, content: payload, config: settings, ...(configKey !== undefined ? { configKey } : {}), resourcesKey, cacheKey: opts?.cacheKey, wantDoc: opts?.wantDoc, ...(opts?.compact !== undefined ? { compact: opts.compact } : {}), ...(opts?.tapesKey !== undefined ? { tapesKey: opts.tapesKey, ...(heldDoc?.key === opts.tapesKey ? { haveDoc: heldDoc.seq } : {}) } : {}) });
      });
    },
    dispose() {
      if (disposed) return;
      disposed = true;
      lifetime.abort();
      releaseObjectUrl();
      try { worker.postMessage({ kind: 'dispose' } satisfies RequestMessage); } catch { /* ignore */ }
      worker.terminate();
      for (const entry of pending.values()) {
        entry.reject(new DOMException('Worker disposed', 'AbortError'));
      }
      pending.clear();
    },
  };
}
