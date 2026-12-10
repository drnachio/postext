# Servers, pipelines, and going to production {#servidor-produccion lead="The exact same engine that typesets pages in the browser runs unchanged in Node, Bun, Deno, and CI/CD pipelines. Before rolling your integration out to real users, master server-side execution alongside five critical production checklists." summary="Node with Skia, annotated images, CI/CD, performance, memory, CSP, and troubleshooting"}

:index{term="integration!server and CSP"}An editorial integration rarely stops at the browser tab. Sooner or later your platform needs to render annotated proof thumbnails for review emails, run nightly PDF builds across an entire backlist, block a pull request when a chapter fails contrast checks, or serve large illustrated books smoothly to thousands of readers on modest devices.

This closing chapter completes the engineering loop: first running Postext headless on servers and in CI with bit-identical results to the web viewer, then reviewing our complete production checklist covering frame budgets, memory caps, strict CSP, accessibility, versioning, and rapid troubleshooting so every release ships predictably across desktop browsers, tablets, and mobile devices.

## Postext outside the browser: Node and the CLI

As :ref{id="dev-server-prod"} illustrates, two complementary paths bring Postext to the backend—both reproducing the exact same line breaks and page numbers seen in the browser viewer:

- **JavaScript libraries in Node, Bun, or Deno.** Core packages (`postext`, `postext/annotate`, `postext-pdf`, `postext-epub`, `postext/word`, and `postext-idml`) run natively on servers once a compatible `OffscreenCanvas` is supplied. Choose this path whenever backend code queries review comments from your database to burn annotated proofs or custom exports.
- **The standalone CLI (`postext`) and official SDKs.** The self-contained binary bundles the engine, every exporter, Skia, and default fonts. It emits structured `--json` diagnostics and ships official wrappers for Python (`pip install postext`) and Rust (`cargo add postext`).

### Configuring Node with `@napi-rs/canvas`

Measuring glyphs outside the browser simply requires registering `@napi-rs/canvas` (powered by Skia—the same graphics backend inside the CLI) prior to the first `buildDocument()` call. Follow four essential rules so server line breaks match the browser identically:

1. **Isolate host system fonts.** Launch Node with the `DISABLE_SYSTEM_FONTS_LOAD=1` flag set before importing canvas. Skia then reads only fonts registered via `GlobalFonts.register()`, preventing drift between servers.
2. **Decompress WOFF2 to SFNT.** Skia reads TrueType and OpenType tables; if a `.postext` bundle ships `.woff2` files, unpack them first with `decompressWoff2()` from `postext-pdf`.
3. **Freeze OpenType figure features.** Because Skia does not toggle OpenType features dynamically at draw time, bake variants via `freezeFontFeatures()` and register them under their virtual family name.
4. **Register images and paint to an explicit canvas.** Decode artwork with `loadImage()`, register each via `registerResourceImage()`, and draw onto your own canvas with `renderPageToCanvas()`.

:::callout{type="syntax" title="Reproducible Node bootstrap with Skia"}
```js
import {
  createCanvas, Path2D,
  DOMMatrix, ImageData,
} from '@napi-rs/canvas';

globalThis.OffscreenCanvas = class {
  constructor(w, h) {
    return createCanvas(
      Math.max(1, Math.ceil(w)),
      Math.max(1, Math.ceil(h)),
    );
  }
};
globalThis.Path2D ??= Path2D;
globalThis.DOMMatrix ??= DOMMatrix;
globalThis.ImageData ??= ImageData;
```
:::

### Annotated images, HTML reports, and CI/CD gates

Once a book loads in Node, rendering annotated proofs follows the exact same steps as in the browser: call `resolveAnchor()` on each anchor, compute shapes with `layoutAnnotations()`, paint each page via `renderPageToCanvas()`, and overlay marks via `paintAnnotations()` before saving PNGs. If clean page images are already cached, layer `annotationsSvg()` inside an HTML review digest—or assemble annotated PNGs with `pdf-lib` into a review PDF.

In continuous integration, running `postext check --strict --json` acts as an automated quality gate: returning page numbers and offsets for every diagnostic and exiting non-zero on contrast failures, frame overflows, or overlapping boxes. To merge parallel chapter drafts cleanly, `postext join` (or `joinBundleFiles()`) builds one unified bundle.

## Performance budgets and fluid architecture

Automated benchmarks in Chrome on Apple M4 ground architectural choices in concrete numbers, summarised in :ref{id="dev-perf-budgets"}. On a 27-page chapter, repainting one changed page takes **1.1 ms** and `setDocument()` completes in **0.7 ms**, while full worker layout scales linearly with chapter length (20 ms for 5 pages; 83–110 ms for 39 pages).

Those measurements distil into five high-leverage production habits:

- **Lay out only the active chapter.** Pass book `continuation` and `outline` to keep folios and references live without rebuilding the entire book or running an extra TOC pass on every keystroke.
- **Keep composition inside a Web Worker.** Run `createLayoutWorker()` with a stable `tapesKey` per chapter and preserve the same `config` object reference across renders to skip redundant config resolution.
- **Eliminate idle animations while typing.** A continuous `requestAnimationFrame` loop or infinite CSS animation causes Chrome to queue worker messages until the next paint frame, quadrupling Enter latency.
- **Update host DOM inside `layout`, never `change`.** Mutating DOM nodes in `change` steals 5–10 ms per keystroke; running UI updates in `layout` aligns cleanly with the paint frame at zero extra latency.
- **Allow WebAssembly in your CSP.** Without `'wasm-unsafe-eval'`, Knuth–Plass falls back to TypeScript: visual output stays identical, but layout runs roughly 15% slower.

## Bounded memory on every device

The viewer keeps canvases alive strictly for visible pages plus `2 * overscan` buffer sheets. Each active page holds two canvases at physical pixel density (`devicePixelRatio`) at four bytes per pixel: an 800 × 1130 px sheet on a 2× display takes roughly 29 MB, putting six live pages (`overscan: 2`) near 170 MB—scaling with the square of zoom. Consequently, a 600-page book uses no more RAM than a six-page chapter. On memory-constrained hardware apply four safeguards:

1. **Tune `overscan` and `maxZoom`:** lowering `overscan` to `1` or `0` (even live via `setOptions()`) and capping `maxZoom` (default `8`) prevents memory spikes on deep zoom.
2. **Clear cached images:** call `clearResourceImages()` to empty the 256 MB cache (or remove single images via `unregisterResourceImage()`), and revoke URLs built via `bundleImageUrl()`.
3. **Dispose on unmount:** call `viewer.destroy()` and `worker.dispose()` whenever a reading view unmounts cleanly.
4. **Watch low-RAM servers:** for huge volumes in Node, prefer the CLI binary or process chapters sequentially.

## Security, untrusted Markdown, and strict CSP

When external authors upload or edit Markdown chapters, Postext applies four built-in safety guards: raw HTML (`<script>`, `<img onerror>`) prints strictly as literal text and never executes; remote Markdown image URLs are ignored because only resources registered by `fileId` ever render; links accept only relative paths and safe schemes (`http:`, `https:`, `mailto:`, `tel:`, `ftp:`), never `javascript:`; and `openBundle()` rejects ZIP path-traversal attempts outright.

On your side, bound CPU usage on untrusted inputs: validate allowed keys in user-supplied `config` objects, cap chapter lengths, always lay out inside a Web Worker, and pass an `AbortSignal` via `signal` to cancel runaway builds.

For **Content Security Policy (CSP)**, the viewer injects at most one initial `<style>` element and assigns accessible labels exclusively via `textContent`. If your policy forbids inline styles, pass a `nonce` or turn off injection (`injectStyles: false`) and serve the static `postext-viewer/styles.css` file. :ref{id="dev-csp-rules"} lists every directive needed.

## Accessibility, versioning, and rapid troubleshooting

The viewer ships ready for keyboards and screen readers: announcing each folio and rendering every annotation as a focusable tab-order button, adapting arrow navigation automatically for RTL and vertical scripts, and localising all strings via `labels`. Your app completes the experience by checking brand highlight contrast, preserving visible focus rings across panels, and surfacing clear messages for ambiguous or orphaned anchors.

For **versioning**, the `postext` and `postext-viewer` packages advance in lockstep under semantic versioning while `migrateConfig()` updates older manifests to `CONFIG_VERSION`. Whenever a published backlist must keep its historical pagination fixed across updates, pin both exact versions and run Chrome end-to-end tests (`e2e/keys.mjs`) in CI. Verifying real timings and reference screenshots against your own chapters catches silent performance or pagination regressions before every production release or major upgrade.

:::callout{type="concept" title="Rapid diagnosis of common issues"}
- **Blank viewer with zero height:** container lacks an explicit CSS height (or `min-height: 0` inside Flex/Grid).
- **Images showing as grey boxes:** missing `registerResourceImage()` before paint, or two duplicate copies of `postext` bundled.
- **Line breaks shifting on reload or in Node:** fonts not loaded before layout (`prepareFonts` / `worker.prepareFonts`), or `DISABLE_SYSTEM_FONTS_LOAD=1` omitted.
- **Anchors drifting after save:** backend altered line endings or applied Unicode normalisation after anchor creation.
:::

## The interactive developer Cookbook

At **postext.dev/cookbook** you will find a curated set of runnable CodePen recipes designed to test each building block in isolation before wiring it into your app: a full book viewer, a custom canvas without the viewer, selection mapped to UTF-16 ranges, proofreading marks on Latin, RTL, and vertical spreads, SVG overlays on static images, anchor resolution after edits, a study highlighter with side notebook, and live editing with single or dual carets.

Every recipe presents complete, dependency-light JavaScript or TypeScript source, while the full API reference for every option, method, and event lives at **postext.dev/docs/integration**.

### Your launch checklist for production

Before opening your integration to live readers, confirm four essentials: verify your app and viewer share one single `postext` module instance, ensure fonts preload before measurement both on the main thread and inside the worker (or in Node with `DISABLE_SYSTEM_FONTS_LOAD=1`), test your CSP rules with `nonce` or static CSS, and profile real memory consumption on the most modest device your audience uses.

Keep one representative long chapter in your automated test suite and assert zero `contentWarnings`, sub-frame Layout Ahead latency, and crisp page snapshots on every release. That single habit turns editorial quality from a manual pre-launch chore into a guarantee verified automatically on every commit.

With Part V you have completed the entire journey through Postext—from typographic craft and composed pages to embedding live books inside web products, servers, and publishing pipelines. The whole ecosystem—source code, documentation, CodePen cookbook, and this guide—is open source under the MIT licence at **postext.dev** and **github.com/drnachio/postext**.

:::paragraphs{style="signature"}
The Postext Project · postext.dev · MIT Licence
:::
