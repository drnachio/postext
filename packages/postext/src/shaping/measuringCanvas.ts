// Measuring from the font files in a host of its own: Node, Deno, Bun, a
// worker of any kind (#1945).
//
// The engine measures text on a 2D context it makes with `OffscreenCanvas`.
// A host without one used to polyfill it with `@napi-rs/canvas` and
// register every face with Skia; `measureWithFontFiles` stands in a canvas
// that only measures, answered by HarfBuzz from the files given with
// `noteMeasuredFace`, so a server lays a book out with no native module
// and sets the lines the CLI and the browsers set. A host that has a
// canvas (a browser, a Skia polyfill) keeps it, and this measures on it.

import { installFontFileMeasure } from './fontFileMeasure.js';
import type { HarfBuzzWasmSource } from './harfbuzz.js';
import { loadHarfBuzz } from './harfbuzzLoad.js';

export interface MeasureWithFontFilesOptions {
  /** Where HarfBuzz's binary is: its bytes or a URL (`file:` in Node).
   *  Default: beside this module, then a CDN. */
  harfbuzzWasm?: HarfBuzzWasmSource;
  /** Called once for each font no file was given for: the measuring
   *  canvas then sets its text half an em a character, which breaks lines
   *  but not where a face would. Default: a console warning. */
  onUnmeasuredFont?: (font: string) => void;
}

/** What the text is measured on: the host's own canvas (`'host'`), or the
 *  measuring canvas this module stood in (`'measuring'`). */
export type MeasuringCanvasKind = 'host' | 'measuring';

const SETTINGS: Record<string, string> = {
  font: '10px sans-serif',
  direction: 'inherit',
  textBaseline: 'alphabetic',
  textAlign: 'start',
  letterSpacing: '0px',
  wordSpacing: '0px',
  lang: 'inherit',
  fontKerning: 'auto',
  fontStretch: 'normal',
  fontVariantCaps: 'normal',
  textRendering: 'auto',
};

let onUnmeasured: (font: string) => void = warnOnce;
const warned = new Set<string>();

function warnOnce(font: string): void {
  if (warned.has(font)) return;
  warned.add(font);
  console.warn(`[postext/shaping] no font file for "${font}": give one with noteMeasuredFace, or its text is set half an em a character`);
}

// One unambiguous, bounded number (CodeQL: `\d*\.?\d+` backtracks on long runs of digits).
const PX = /((?:\d{1,15}(?:\.\d{1,15})?|\.\d{1,15})(?:e[-+]?\d{1,3})?)px/i;

/** What the measuring canvas answers for a font it has no file of. */
function unmeasured(font: string, text: string): TextMetrics {
  onUnmeasured(font);
  const px = Number(PX.exec(font)?.[1] ?? 10);
  const width = [...text].length * px / 2;
  return {
    width,
    actualBoundingBoxLeft: 0,
    actualBoundingBoxRight: width,
    actualBoundingBoxAscent: px * 0.7,
    actualBoundingBoxDescent: px * 0.2,
    fontBoundingBoxAscent: px * 0.8,
    fontBoundingBoxDescent: px * 0.2,
    emHeightAscent: px * 0.8,
    emHeightDescent: px * 0.2,
    hangingBaseline: px * 0.8,
    alphabeticBaseline: 0,
    ideographicBaseline: px * -0.2,
  } as TextMetrics;
}

/** A 2D context that measures and draws nothing: every setting the
 *  engine and pretext read and write, and `measureText`. */
class MeasuringContext {
  readonly canvas: MeasuringCanvas;
  readonly #settings: Record<string, string> = { ...SETTINGS };
  constructor(canvas: MeasuringCanvas) {
    this.canvas = canvas;
  }
  measureText(text: string): TextMetrics {
    return unmeasured(this.#settings.font!, String(text));
  }
  save(): void {}
  restore(): void {}
  static {
    for (const name of Object.keys(SETTINGS)) {
      Object.defineProperty(MeasuringContext.prototype, name, {
        configurable: true,
        enumerable: true,
        get(this: MeasuringContext) {
          return this.#settings[name];
        },
        set(this: MeasuringContext, value: unknown) {
          this.#settings[name] = String(value);
        },
      });
    }
  }
}

/** `OffscreenCanvas` as far as measuring goes. */
class MeasuringCanvas {
  width: number;
  height: number;
  #context: MeasuringContext | undefined;
  constructor(width = 1, height = 1) {
    this.width = width;
    this.height = height;
  }
  getContext(kind: string): MeasuringContext | null {
    if (kind !== '2d') return null;
    return (this.#context ??= new MeasuringContext(this));
  }
}

let kind: MeasuringCanvasKind | undefined;

/**
 * Measure text from the font files with HarfBuzz from now on, in any host:
 * on its own canvas where it has one, else on a measuring canvas stood in
 * as `globalThis.OffscreenCanvas` (a host that paints pages still needs a
 * canvas of its own for that). Give the faces with `noteMeasuredFace`
 * (TrueType or OpenType bytes; `decompressWoff2` first for WOFF2), before
 * or after. Once per process: a later call loads nothing and answers what
 * the first one did.
 */
export async function measureWithFontFiles(options: MeasureWithFontFilesOptions = {}): Promise<MeasuringCanvasKind> {
  if (options.onUnmeasuredFont) onUnmeasured = options.onUnmeasuredFont;
  if (kind) return kind;
  const harfBuzz = await loadHarfBuzz(options.harfbuzzWasm);
  if (kind) return kind;
  const g = globalThis as { OffscreenCanvas?: new (width: number, height: number) => { getContext(kind: '2d'): object | null } };
  const hostContext = g.OffscreenCanvas ? new g.OffscreenCanvas(1, 1).getContext('2d') : null;
  if (hostContext) {
    installFontFileMeasure(Object.getPrototypeOf(hostContext) as object, harfBuzz);
    return (kind = 'host');
  }
  installFontFileMeasure(MeasuringContext.prototype, harfBuzz);
  g.OffscreenCanvas = MeasuringCanvas as unknown as typeof g.OffscreenCanvas;
  return (kind = 'measuring');
}
