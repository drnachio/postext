/**
 * Indic text kept out of fontkit's Indic shaper (#2014).
 *
 * pdf-lib embeds every face through fontkit, whose Indic shaper finds the
 * syllables of a Devanagari or Tamil run with a state machine its UMD
 * build compiled for a `regeneratorRuntime` it does not bring: the first
 * Indic word laid out throws, and the whole PDF fails. HarfBuzz shapes and
 * paints that text (`complexShaping.ts`, `shapedText.ts`), and measures it
 * where the painter needs a width (`textAdvancePx`); what is still asked
 * of fontkit (the script a text is read in, the width of a run HarfBuzz
 * could not load for) is laid out in the default script, glyph by glyph
 * from the cmap: never right for a conjunct, but never a failure.
 */
import type { PDFFont } from 'pdf-lib';
import { hasIndicText } from './complexShaping.js';

type Layout = (text: unknown, features?: unknown, script?: string, language?: string, direction?: string) => unknown;

/** The OpenType tags of the Indic scripts, old and new (`deva`, `dev2`…). */
const INDIC_TAGS = new Set([
  'deva', 'dev2', 'beng', 'bng2', 'guru', 'gur2', 'gujr', 'gjr2', 'orya', 'ory2',
  'taml', 'tml2', 'telu', 'tel2', 'knda', 'knd2', 'mlym', 'mlm2', 'sinh',
  // Thai, Lao, Khmer and Myanmar (#2015): fontkit sets the last two with
  // the same state machine.
  'thai', 'lao ', 'khmr', 'mymr', 'mym2',
]);

const guarded = new WeakSet<object>();

/** Make the fontkit face of `font` lay Indic text out in the default
 *  script (see the module comment). Any other text is laid out as before. */
export function keepIndicOutOfFontkit(font: PDFFont): void {
  const face = (font as unknown as { embedder?: { font?: { layout?: Layout } } }).embedder?.font;
  if (!face || typeof face.layout !== 'function' || guarded.has(face)) return;
  const layout = face.layout.bind(face);
  face.layout = (text, features, script, language, direction) =>
    typeof text === 'string' && (script === undefined || INDIC_TAGS.has(script)) && hasIndicText(text)
      ? layout(text, features, 'DFLT', language, direction ?? 'ltr')
      : layout(text, features, script, language, direction);
  guarded.add(face);
}
