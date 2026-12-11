// The canvas the engine measures and paints with. postext runs in the
// browser, where `OffscreenCanvas` measures text with the page's fonts; here
// Skia (@napi-rs/canvas) does the same with the fonts registered in
// `fonts.ts`. Imported first by `main.ts`: the engine's text measurer
// creates its context the first time it measures, and must find these.

import { createCanvas, DOMMatrix, ImageData, Path2D } from '@napi-rs/canvas';
import { drawsSvgAtSize } from './svgImage';
import { harfbuzzWasm } from './assets';
import { installFontFileMeasure, instantiateHarfBuzzSync } from 'postext/shaping';

const g = globalThis as Record<string, unknown>;
// The engine rasterises vector pictures on these: an SVG drawn on one is
// rasterised by Skia at the size it is drawn at (#678).
g.OffscreenCanvas = class OffscreenCanvas {
  constructor(width: number, height: number) {
    return drawsSvgAtSize(createCanvas(Math.max(1, Math.ceil(width)), Math.max(1, Math.ceil(height))));
  }
};
g.Path2D ??= Path2D;
g.DOMMatrix ??= DOMMatrix;
g.ImageData ??= ImageData;

// Text measured from the font files with HarfBuzz instead of Skia's OS
// font backend (#1942), so a book breaks into the same lines on every OS
// (#1937). POSTEXT_MEASURE=skia measures with Skia, as up to 1.117.
if (process.env.POSTEXT_MEASURE !== 'skia') {
  installFontFileMeasure(Object.getPrototypeOf(createCanvas(1, 1).getContext('2d')) as object, () => instantiateHarfBuzzSync(harfbuzzWasm() as Uint8Array<ArrayBuffer>));
}
