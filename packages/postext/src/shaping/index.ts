// Shaping from the font files (#1944): HarfBuzz compiled to WebAssembly,
// the WOFF2 decoder and the words a canvas shapes apart. The engine's
// layout worker measures with them, postext-pdf paints with them and the
// CLI does both; they lived in postext-pdf until the engine needed them.
export * from './harfbuzz.js';
export * from './canvasWords.js';
export * from './woff2.js';
