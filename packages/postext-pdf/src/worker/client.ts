/**
 * `postext-pdf/worker`: write PDFs on a worker.
 * `createPdfWorker().render(doc, options)` takes what `renderToPdf` takes and
 * returns the same bytes, with the page left free while the book renders.
 *
 * @module
 */

import type { VDTDocument } from 'postext';
import { declarationOf, type PdfFontProvider } from '../fontCache.js';
import type { RenderToPdfOptions } from '../pdf-backend/index.js';
import { sourceBase } from 'postext/shaping';
import { rasterizeSvgWithDom, type SvgRasterizer } from '../pdf-backend/blocks/renderResourceBlock.js';
import type { PdfPageRasterizer } from '../archive/placed/index.js';
import type { PdfRequestMessage, PdfResponseMessage } from './protocol.js';
import type { PrintPdfReport } from '../print/inspectPdf.js';
import type { PdfArchiveReport } from '../archive/report.js';
import { cdnWorkerEntryUrl } from './entryUrl.js';

export type { PrintPdfReport, PrintPdfFont, PrintPdfRgbUse } from '../print/inspectPdf.js';
export type { PdfArchiveReport, PdfArchiveAttachment } from '../archive/report.js';

export type {
  PdfWarning,
  PdfFontWarning,
  PdfFontFallbackWarning,
  PdfMissingGlyphWarning,
  PdfVariableFontWarning,
  PdfCffEmbeddedWholeWarning,
  RenderProgress,
} from '../pdf-backend/index.js';

/** Options of a render on the worker: those of `renderToPdf`, with image
 *  bytes, SVG rasterizing and fonts in the form that crosses to the worker. */
export interface PdfWorkerRenderOptions extends Omit<RenderToPdfOptions, 'resourceBytes' | 'previewBytes' | 'rasterizeSvg' | 'rasterizePdf'> {
  /** Resource bytes by file id. Their buffers are transferred: pass copies
   *  if the caller keeps them. */
  resourceBytes?: Map<string, Uint8Array>;
  /** Previews of TIFF and Photoshop originals by file id (`previewBytes`),
   *  transferred too. */
  previewBytes?: Map<string, Uint8Array>;
  /** How the host rasterises an SVG for the worker; the document's `Image`
   *  by default. */
  rasterizeSvg?: SvgRasterizer;
  /** How the host draws a placed PDF that a PDF/A file cannot take as it
   *  is (`RenderToPdfOptions.rasterizePdf`, #1997); none by default. */
  rasterizePdf?: PdfPageRasterizer;
  /** Called with the finished document's font provider results too. */
  fontProvider: PdfFontProvider;
}

/** A running PDF worker: `render` a document on it, `dispose` to end it. */
export interface PdfWorkerHandle {
  /** Render on the worker. Fonts and SVG rasters are fetched on this
   *  thread when the worker asks (it cannot reach the document's fonts or
   *  decode SVG); everything else — text, vector figures, the structure
   *  tree, the file itself — is written off the main thread. */
  render(docs: VDTDocument | VDTDocument[], options: PdfWorkerRenderOptions): Promise<Uint8Array>;
  /** Read a finished PDF back on the worker (`inspectPrintPdf`: boxes,
   *  fonts, inks, PDF/X); undefined when it cannot be read. The bytes are
   *  copied, so the caller keeps its own. */
  inspect(bytes: Uint8Array): Promise<PrintPdfReport | undefined>;
  /** Read a finished PDF back for its conformance report
   *  (`readArchiveReport`: XMP, attachments, structure); undefined when it
   *  cannot be read. The bytes are copied. */
  readArchive(bytes: Uint8Array): Promise<PdfArchiveReport | undefined>;
  dispose(): void;
}

/** Options of `createPdfWorker`. */
export interface CreatePdfWorkerOptions {
  /** A Worker of the caller's own, for build tooling that controls the
   *  worker URL. */
  worker?: Worker;
  /**
   * URL of the worker entry module (`postext-pdf/worker/entry`) to start,
   * when it is not the file next to this module: a copy on your server, or
   * a CDN build such as `https://esm.sh/postext-pdf@1.117.1/worker/entry`.
   * A URL on another origin is started through a same-origin blob module
   * that imports it (a worker script must be same-origin; the CDN must
   * allow CORS). Ignored when `worker` is given.
   */
  url?: string | URL;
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

function spawnPdfWorker(url: string | URL | undefined): { worker: Worker; objectUrl?: string } {
  const location = pageLocation();
  const pageOrigin = location?.origin && location.origin !== 'null' ? location.origin : undefined;
  if (url !== undefined) return startModuleWorker(new URL(String(url), location?.href).href, pageOrigin);
  // Loaded from a CDN (esm.sh): the file next to this module is not served
  // there, and would be cross-origin anyway; start the CDN's worker entry.
  const cdnEntry = cdnWorkerEntryUrl(import.meta.url, pageOrigin);
  if (cdnEntry) return startModuleWorker(cdnEntry, pageOrigin);
  // Bundlers (Vite, webpack, Next.js) recognise this exact expression and
  // emit the worker as a chunk of its own: keep it inline.
  return { worker: new Worker(new URL('./pdf.worker.js', import.meta.url), { type: 'module' }) };
}

interface Pending {
  resolve: (bytes: Uint8Array) => void;
  reject: (err: unknown) => void;
  options: PdfWorkerRenderOptions;
}

/** Start a worker that writes PDFs, so that the page stays free while a book
 *  renders. */
export function createPdfWorker(options?: CreatePdfWorkerOptions): PdfWorkerHandle {
  const spawned = options?.worker ? { worker: options.worker } : spawnPdfWorker(options?.url);
  const worker = spawned.worker;
  /** The blob wrapper's URL, revoked once the worker has answered (it has
   *  loaded the module by then) or is disposed. */
  let objectUrl = spawned.objectUrl;
  const releaseObjectUrl = (): void => {
    if (objectUrl) URL.revokeObjectURL(objectUrl);
    objectUrl = undefined;
  };
  let nextId = 1;
  let disposed = false;
  const pending = new Map<number, Pending>();
  // One render at a time: the worker's questions go to the render in flight.
  let current: Pending | null = null;
  // `inspect` and `readArchive` answers, by id.
  const inspections = new Map<number, { resolve: (report: never) => void; reject: (err: unknown) => void }>();

  const send = (msg: PdfRequestMessage, transfer?: Transferable[]): void => {
    if (disposed) throw new Error('PDF worker has been disposed');
    if (transfer && transfer.length > 0) worker.postMessage(msg, transfer);
    else worker.postMessage(msg);
  };

  const answer = async (askId: number, job: () => Promise<Uint8Array | Uint8Array[] | null>): Promise<void> => {
    try {
      const bytes = await job();
      // The handle was disposed while the job ran (the render cancelled, the
      // viewer closed): nobody waits for this answer any more (#1433).
      if (disposed) return;
      // Copies: the provider may keep the originals in a cache. What a
      // font file says of itself goes beside them, since a copy drops it.
      const copy = Array.isArray(bytes) ? bytes.map((b) => b.slice()) : bytes ? bytes.slice() : null;
      const buffers = Array.isArray(copy) ? copy.map((b) => b.buffer) : copy ? [copy.buffer] : undefined;
      const declared = (Array.isArray(bytes) ? bytes : bytes ? [bytes] : []).map((b) => declarationOf(b) ?? null);
      send({ kind: 'answer', askId, bytes: copy, ...(declared.some((d) => d !== null) ? { declared } : {}) }, buffers);
    } catch (err) {
      if (disposed) return;
      send({ kind: 'answer', askId, bytes: null, error: err instanceof Error ? err.message : String(err) });
    }
  };

  worker.addEventListener('message', (event: MessageEvent<PdfResponseMessage>) => {
    releaseObjectUrl();
    const msg = event.data;
    switch (msg.kind) {
      case 'font': {
        const job = current;
        const request = msg.codePoints || msg.requestFamily ? { codePoints: new Set(msg.codePoints ?? []), ...(msg.requestFamily ? { family: msg.requestFamily } : {}) } : undefined;
        void answer(msg.askId, () => (job ? job.options.fontProvider(msg.family, msg.weight, msg.style, request) : Promise.resolve(null)));
        return;
      }
      case 'rasterize': {
        const job = current;
        const rasterize = job?.options.rasterizeSvg ?? rasterizeSvgWithDom;
        void answer(msg.askId, () => rasterize(msg.svg, msg.widthPx, msg.heightPx));
        return;
      }
      case 'rasterizePdf': {
        const rasterize = current?.options.rasterizePdf;
        void answer(msg.askId, () => (rasterize ? rasterize(msg.bytes, msg.widthPx, msg.heightPx) : Promise.resolve(null)));
        return;
      }
      case 'progress': {
        pending.get(msg.id)?.options.onProgress?.(msg.progress);
        return;
      }
      case 'warning': {
        const onWarning = pending.get(msg.id)?.options.onWarning;
        if (onWarning) onWarning(msg.warning);
        else if ('message' in msg.warning) console.warn(msg.warning.message);
        return;
      }
      case 'rendered': {
        const entry = pending.get(msg.id);
        pending.delete(msg.id);
        if (current === entry) current = null;
        entry?.resolve(msg.bytes);
        return;
      }
      case 'inspected':
      case 'archiveRead': {
        const entry = inspections.get(msg.id);
        inspections.delete(msg.id);
        (entry?.resolve as ((report: unknown) => void) | undefined)?.(msg.report);
        return;
      }
      case 'error': {
        const entry = pending.get(msg.id);
        pending.delete(msg.id);
        if (current === entry) current = null;
        entry?.reject(Object.assign(new Error(msg.message), msg.stack ? { stack: msg.stack } : {}));
        return;
      }
    }
  });

  worker.addEventListener('error', (event) => {
    for (const entry of [...pending.values(), ...inspections.values()]) entry.reject(new Error(event.message || 'PDF worker error'));
    pending.clear();
    inspections.clear();
    current = null;
  });

  const readBack = <T,>(kind: 'inspect' | 'readArchive', bytes: Uint8Array): Promise<T | undefined> => {
    const id = nextId++;
    return new Promise<T | undefined>((resolve, reject) => {
      inspections.set(id, { resolve, reject });
      const copy = bytes.slice();
      try {
        send({ kind, id, bytes: copy }, [copy.buffer]);
      } catch (err) {
        inspections.delete(id);
        reject(err);
      }
    });
  };

  return {
    render(input, renderOptions) {
      const docs = Array.isArray(input) ? input : [input];
      const id = nextId++;
      return new Promise<Uint8Array>((resolve, reject) => {
        const entry: Pending = { resolve, reject, options: renderOptions };
        pending.set(id, entry);
        current = entry;
        const resourceBytes = [...(renderOptions.resourceBytes ?? new Map<string, Uint8Array>())];
        const previewBytes = [...(renderOptions.previewBytes ?? new Map<string, Uint8Array>())];
        const buffers = new Set<ArrayBuffer>();
        for (const [, bytes] of [...resourceBytes, ...previewBytes]) {
          if (bytes.buffer instanceof ArrayBuffer) buffers.add(bytes.buffer);
        }
        const { forms, pageNegative, outlines, colorSpace, accessible, baselineGrid, print, profileBaseUrl, conformance, archiveSources } = renderOptions;
        // The profile is copied, like the HarfBuzz bytes below; a relative
        // base URL resolves against this page.
        const outputProfile = renderOptions.outputProfile?.slice();
        const profileBase = profileBaseUrl ? new URL(profileBaseUrl, sourceBase()).href : undefined;
        // A URL goes as its string, resolved against this page (the worker's
        // own location is its script); bytes are copied, so the
        // caller's buffer stays usable for the next render.
        const wasm = renderOptions.harfbuzzWasm;
        const harfbuzzWasm = wasm === undefined ? undefined
          : typeof wasm === 'string' || wasm instanceof URL ? new URL(wasm, sourceBase()).href
          : ArrayBuffer.isView(wasm) ? new Uint8Array(wasm.buffer, wasm.byteOffset, wasm.byteLength).slice()
          : wasm.slice(0);
        try {
          send({ kind: 'render', id, docs, settings: {
              pageNegative, outlines, colorSpace, accessible, baselineGrid,
              ...(forms ? { forms } : {}),
              ...(print ? { print } : {}),
              ...(conformance ? { conformance } : {}),
              ...(archiveSources ? { archiveSources } : {}),
              ...(outputProfile ? { outputProfile } : {}),
              ...(profileBase ? { profileBaseUrl: profileBase } : {}),
              ...(harfbuzzWasm ? { harfbuzzWasm } : {}),
            }, resourceBytes, ...(previewBytes.length > 0 ? { previewBytes } : {}) }, [...buffers]);
        } catch (err) {
          pending.delete(id);
          current = null;
          reject(err);
        }
      });
    },
    inspect(bytes) {
      return readBack<PrintPdfReport>('inspect', bytes);
    },
    readArchive(bytes) {
      return readBack<PdfArchiveReport>('readArchive', bytes);
    },
    dispose() {
      if (disposed) return;
      disposed = true;
      releaseObjectUrl();
      try { worker.postMessage({ kind: 'dispose' } satisfies PdfRequestMessage); } catch { /* ignore */ }
      worker.terminate();
      for (const entry of [...pending.values(), ...inspections.values()]) entry.reject(new DOMException('Worker disposed', 'AbortError'));
      pending.clear();
      inspections.clear();
      current = null;
    },
  };
}
