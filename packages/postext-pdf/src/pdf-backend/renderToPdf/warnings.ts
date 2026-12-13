// The warnings renderToPdf reports: print, complex shaping, font
// fallback, missing glyphs, variable fonts and CFF fonts embedded whole
// (#1276: split out of pdf-backend/index.ts).
import type { RenderWarning } from 'postext';
import type { FontFallback, FontMissingGlyphs, FontFileIssue } from '../../fontCache.js';
import type { PlacedPdfEntry } from '../../archive/placed/index.js';

/** A print setting the render could not honour. */
export interface PdfPrintWarning {
  /** `outputProfileUnavailable`: the output profile could not be loaded, so
   *  CMYK was converted with the naive formula (no PDF/X was asked for;
   *  with one, the render fails instead). `pageNegativeIgnored`: PDF/X-1a
   *  has no blend modes, so the debug page negative was left out.
   *  `spotTintsExhausted`: the render ran out of codes for distinct spot
   *  tints (some 25 million), so the tints past them printed in process
   *  instead of on their ink's plate. `spotInkRenamed`: an ink's name is
   *  one a plate cannot carry (`All`, `None`, a process plate, a control
   *  character, over 127 bytes), so its plate is written under another
   *  (`printableInkName`). `overprintsExhausted`: the codes ran out before
   *  every process colour that overprints (`ColorValue.overprint`) had one,
   *  so those past them knocked out. `plateMixesApproximated`: in a job on
   *  a few plates (`print.plates`) the codes ran out, so the colours past
   *  them took the nearest mix already coded, still on the job's plates.
   *  `artworkOffPlates`: in such a job a placed PDF page, or a picture that
   *  could not be decoded, was embedded as it is, with its own inks.
   *  `imageProfileUnavailable`: the profile assigned to RGB pictures could
   *  not be loaded, so they were read through their own profiles.
   *  `pictureOriginalUnreadable`: a TIFF or Photoshop original could not
   *  be decoded, so its preview (`previewBytes`) was printed instead, or a
   *  placeholder when it has none. `finishInkDropped`: in a job on a few
   *  plates (`print.plates`) a white ink or a varnish the job does not
   *  print was left out, never projected onto the colour plates (#1566). */
  kind: 'outputProfileUnavailable' | 'imageProfileUnavailable' | 'pictureOriginalUnreadable' | 'pageNegativeIgnored' | 'spotTintsExhausted' | 'spotInkRenamed' | 'overprintsExhausted' | 'plateMixesApproximated' | 'artworkOffPlates' | 'finishInkDropped';
  message: string;
}

/** Right-to-left or joining text drawn without HarfBuzz. */
export interface PdfComplexShapingWarning {
  /** `complexShapingUnavailable`: the pages set right-to-left or joining
   *  text (Arabic, Hebrew, Syriac…) and HarfBuzz could not be loaded (no
   *  WebAssembly, `harfbuzz.wasm` found nowhere). The PDF is drawn with
   *  fontkit's shaping: Arabic keeps its joining but loses its mark
   *  positions (harakat and dots collide or drift), and a right-to-left
   *  run with digits or Latin in it may read in the wrong order. Point
   *  `harfbuzzWasm` at the file. */
  kind: 'complexShapingUnavailable';
  /** Every place the binary was looked for, and why it failed. */
  reason: string;
  message: string;
}

/** A face set in another cut of its family. The render goes on; the text
 *  keeps its layout but is drawn in the substitute face. */
export interface PdfFontFallbackWarning {
  /** `fontFallback`: the font provider rejected a face the pages use, and
   *  another face of the same family is embedded in its place — the first
   *  that loads among the nine standard weights in CSS font-matching order,
   *  in the same style first and then in the other (italic ↔ upright). The
   *  text keeps its layout (positions come from the VDT) but is drawn in
   *  the substitute face. */
  kind: 'fontFallback';
  family: string;
  weight: number;
  style: 'normal' | 'italic';
  /** The face embedded instead. */
  fallback: { weight: number; style: 'normal' | 'italic' };
  /** The provider's error message for the rejected face. */
  reason: string;
  /** A one-line English description, for logs. */
  message: string;
}

/** Characters a face has no glyph for in any of its files. */
export interface PdfMissingGlyphWarning {
  /** `missingGlyph`: the pages set characters that no file the font
   *  provider gave for this face has a glyph for. The PDF still builds;
   *  each of them is drawn as the font's `.notdef` glyph (an empty box, or
   *  nothing, depending on the font) at the width the layout measured.
   *  Reported once per face, after the pages are drawn. Typical causes: a
   *  provider that returns only a Latin file for a Chinese family, or a
   *  font's named subset that leaves marks out (Fontsource's
   *  `chinese-traditional` file has no full-width ，！？（）). */
  kind: 'missingGlyph';
  family: string;
  weight: number;
  style: 'normal' | 'italic';
  /** The characters, in the order the pages first set them. */
  characters: string[];
  message: string;
}

/** A variable font embedded at its default instance. */
export interface PdfVariableFontWarning {
  /** `variableFontDefaultInstance`: the provider answered a face with a
   *  variable font (it has an `fvar` table) whose default instance is
   *  another weight. pdf-lib embeds the default instance only, so text in
   *  this face prints at `defaultWeight`. Give the provider a static file
   *  per weight (fontTools `instancer` makes one). */
  kind: 'variableFontDefaultInstance';
  family: string;
  weight: number;
  style: 'normal' | 'italic';
  defaultWeight: number;
  message: string;
}

/** A large CFF face embedded whole. */
export interface PdfCffEmbeddedWholeWarning {
  /** `cffEmbeddedWhole`: a CFF-flavoured OpenType file (`.otf`) over 2 MB
   *  went into the PDF whole, since postext-pdf does not subset CFF
   *  outlines. A CJK face such as Source Han Serif adds 8 to 25 MB per
   *  weight; its TrueType build (Noto Serif CJK from Google Fonts or
   *  Fontsource) is subset to the glyphs used. */
  kind: 'cffEmbeddedWhole';
  family: string;
  weight: number;
  style: 'normal' | 'italic';
  /** Size of the file, in bytes. */
  bytes: number;
  message: string;
}

/** A non-fatal problem met while rendering a PDF. The render goes on; the
 *  output differs from what the document asked for in the way described:
 *  a font fallback ({@link PdfFontFallbackWarning}), characters a face
 *  lacks ({@link PdfMissingGlyphWarning}), a variable font set at its
 *  default weight ({@link PdfVariableFontWarning}), a CFF face embedded
 *  whole ({@link PdfCffEmbeddedWholeWarning}), right-to-left or joining
 *  text shaped without HarfBuzz ({@link PdfComplexShapingWarning}), or
 *  one of the engine's
 *  render warnings (`RenderWarning`: an image painted as a placeholder,
 *  `formatWarning` describes it). Narrow on `kind`. */
/** A form field that cannot work as written (#1445): a name used for two
 *  kinds, a calculation reading an unknown field, a cycle. */
export interface PdfFormFieldWarning {
  kind: 'formField';
  message: string;
}

/** What a conformance target (#1962) made the writer change or leave out. */
export interface PdfConformanceWarning {
  /** `pdfConformanceConflict`: `pdfGeneration.conformance` asked what no
   *  file meets (see the config warning of the same name); `value` the
   *  target, the writer keeps what the message says.
   *  `pdfaFormScript`: PDF/A forbids JavaScript, so the format and
   *  calculation scripts of `count` form fields were dropped (the fields
   *  stay fillable; values are no longer formatted or summed).
   *  `pdfaAttachmentSkipped`: the PDF/A part takes no attachments (2, 4),
   *  so the files named were left out.
   *  `pdfaAttachmentMissing`: `archive.attach` asked for files the host did
   *  not hand over (`archiveSources`).
   *  `pdfaPlacedPdf` (#1997): placed PDF pictures held what the PDF/A
   *  part forbids (fonts not embedded, a colour space without the output
   *  intent, part 1 transparency, encryption…); `value` lists their
   *  resource ids, `count` how many, `pictures` what each held and how it
   *  went in (fixed in place, its SVG, rasterised, its preview, as it is).
   *  `pdfaTransparency`: PDF/A-1 has no transparency (#1994), so `count`
   *  translucent colours and pictures with alpha were set over the paper,
   *  or alpha states, soft masks and blend modes dropped. */
  kind: 'pdfConformanceConflict' | 'pdfaFormScript' | 'pdfaAttachmentSkipped' | 'pdfaAttachmentMissing' | 'pdfaPlacedPdf' | 'pdfaTransparency';
  value?: string;
  count?: number;
  /** `pdfaPlacedPdf`: each picture. */
  pictures?: PlacedPdfEntry[];
  message: string;
}

export type PdfWarning =
  | PdfConformanceWarning
  | PdfFormFieldWarning
  | PdfFontFallbackWarning
  | PdfMissingGlyphWarning
  | PdfVariableFontWarning
  | PdfCffEmbeddedWholeWarning
  | PdfComplexShapingWarning
  | PdfPrintWarning
  | RenderWarning;

/** The font warnings: the kinds that carry a `message`, logged when the
 *  caller passes no `onWarning`. */
export type PdfFontWarning = Exclude<PdfWarning, RenderWarning>;

const faceName = (weight: number, style: string) => `${weight}${style === 'italic' ? ' italic' : ''}`;

/** The warning of a face set in another cut of its family. */
export function fontFallbackWarning(f: FontFallback): PdfFontFallbackWarning {
  return {
    kind: 'fontFallback',
    ...f,
    message: `postext-pdf: "${f.family}" ${faceName(f.weight, f.style)} is not available from the font provider (${f.reason}); using ${faceName(f.fallback.weight, f.fallback.style)} instead`,
  };
}

/** How many characters a missing-glyph message lists. */
const LISTED_CHARACTERS = 12;

export function missingGlyphWarning(m: FontMissingGlyphs): PdfMissingGlyphWarning {
  const shown = m.characters.slice(0, LISTED_CHARACTERS).join(' ');
  const more = m.characters.length > LISTED_CHARACTERS ? ` and ${m.characters.length - LISTED_CHARACTERS} more` : '';
  const count = m.characters.length === 1 ? '1 character' : `${m.characters.length} characters`;
  return {
    kind: 'missingGlyph',
    ...m,
    message: `postext-pdf: "${m.family}" ${faceName(m.weight, m.style)} has no glyph for ${count} (${shown}${more}); the PDF draws them as the font's .notdef glyph`,
  };
}

export function fileIssueWarning(issue: FontFileIssue): PdfVariableFontWarning | PdfCffEmbeddedWholeWarning {
  const face = `"${issue.family}" ${faceName(issue.weight, issue.style)}`;
  if (issue.kind === 'variableFontDefaultInstance') {
    return {
      ...issue,
      message: `postext-pdf: ${face} is a variable font; the PDF embeds its default instance, so this text prints at weight ${issue.defaultWeight}. Provide a static ${issue.weight} file.`,
    };
  }
  return {
    ...issue,
    message: `postext-pdf: ${face} is a CFF (.otf) font of ${(issue.bytes / (1024 * 1024)).toFixed(1)} MB, embedded whole; a TrueType build of the face would be subset to the glyphs used.`,
  };
}
