// Starting the Sandbox's workers when the package itself comes from a CDN.
//
// A bundler (Vite, webpack, Next.js) finds each
// `new Worker(new URL('./x.worker.js', import.meta.url))` and emits the
// worker as a chunk of its own, so the callers keep that expression inline.
// esm.sh serves no file next to its built modules, and a worker script must
// be same-origin anyway: there the worker starts from the package's own
// entry (`postext-sandbox/worker/<name>`) through a same-origin blob module
// that imports it.

/** The workers the package exports as `postext-sandbox/worker/<name>`. */
export type SandboxWorkerEntry = 'layout' | 'compile' | 'find' | 'pdfjs';

// `<prefix>/[*]postext-sandbox@<version>[/X-<options>]/<target>/…`: esm.sh's
// module URLs. `*` marks every dependency external and the `X-…` segment
// carries `?deps=`, `?external=` or `?alias=`.
const CDN_MODULE_PATH = /^(.*\/)\*?(postext-sandbox@[^/]+)(?:\/X-[^/]+)?\/(?:es\d{4}|esnext)\//;

/** The URL of a worker entry when this module was loaded from a CDN on
 *  another origin that serves package subpaths (esm.sh:
 *  `https://esm.sh/postext-sandbox@0.1.0/es2022/postext-sandbox.mjs` →
 *  `https://esm.sh/postext-sandbox@0.1.0/worker/layout`). Null for a
 *  bundled or same-origin build, which starts the file next to it. */
export function cdnWorkerEntryUrl(moduleUrl: string, pageOrigin: string | undefined, entry: SandboxWorkerEntry): string | null {
  let url: URL;
  try {
    url = new URL(moduleUrl);
  } catch {
    return null;
  }
  if (url.protocol !== 'http:' && url.protocol !== 'https:') return null;
  if (pageOrigin !== undefined && url.origin === pageOrigin) return null;
  const m = CDN_MODULE_PATH.exec(url.pathname);
  return m ? `${url.origin}${m[1]}${m[2]}/worker/${entry}` : null;
}

function pageOrigin(): string | undefined {
  const origin = (globalThis as { location?: { origin?: string } }).location?.origin;
  return origin && origin !== 'null' ? origin : undefined;
}

/** Start the worker `entry`: from the CDN when this package was loaded from
 *  one, otherwise with `local`, the caller's inline bundler expression. */
export function startSandboxWorker(entry: SandboxWorkerEntry, local: () => Worker): Worker {
  const cdnEntry = cdnWorkerEntryUrl(import.meta.url, pageOrigin(), entry);
  if (!cdnEntry) return local();
  const objectUrl = URL.createObjectURL(new Blob([`import ${JSON.stringify(cdnEntry)};\n`], { type: 'text/javascript' }));
  const worker = new Worker(objectUrl, { type: 'module' });
  // The module has loaded once the worker speaks, or failed once it errs.
  const release = (): void => URL.revokeObjectURL(objectUrl);
  worker.addEventListener('message', release, { once: true });
  worker.addEventListener('error', release, { once: true });
  return worker;
}
