import type { VDTDocument } from 'postext';
import type { PdfFontFileDeclaration } from '../fontCache.js';
import type { PdfWarning, RenderProgress, RenderToPdfOptions } from '../pdf-backend/index.js';
import type { PrintPdfReport } from '../print/inspectPdf.js';
import type { PdfArchiveReport } from '../archive/report.js';

/** The render options that travel to the worker as data. */
export type PdfRenderSettings = Pick<RenderToPdfOptions, 'forms' | 'pageNegative' | 'outlines' | 'colorSpace' | 'accessible' | 'baselineGrid' | 'print' | 'outputProfile' | 'profileBaseUrl' | 'conformance' | 'archiveSources'> & {
  /** `RenderToPdfOptions.harfbuzzWasm`, as data: a URL string (a `URL`
   *  does not survive `postMessage`) or the bytes. */
  harfbuzzWasm?: string | ArrayBuffer | Uint8Array;
};

export type PdfRequestMessage =
  | {
      kind: 'render';
      id: number;
      docs: VDTDocument[];
      settings: PdfRenderSettings;
      /** Resource bytes by file id (transferred). */
      resourceBytes: [string, Uint8Array][];
      /** Previews of TIFF and Photoshop originals by file id (transferred). */
      previewBytes?: [string, Uint8Array][];
    }
  | {
      /** The host's answer to a `font` or `rasterize` question: a font as
       *  one file or several (a face served as unicode-range slices). */
      kind: 'answer';
      askId: number;
      bytes: Uint8Array | Uint8Array[] | null;
      /** What each file of a font says of itself (its range, its place in
       *  the declaration: `PdfFontFile`), in the order of `bytes`, null
       *  for a file that says nothing; left out when none does. The
       *  properties a file carries do not cross to the worker with it. */
      declared?: Array<PdfFontFileDeclaration | null>;
      error?: string;
    }
  /** Read a finished PDF back (`inspectPrintPdf`); its bytes are
   *  transferred. */
  | { kind: 'inspect'; id: number; bytes: Uint8Array }
  /** Read a finished PDF back for its conformance report
   *  (`readArchiveReport`, #1996); its bytes are transferred. */
  | { kind: 'readArchive'; id: number; bytes: Uint8Array }
  | { kind: 'dispose' };

export type PdfResponseMessage =
  | { kind: 'progress'; id: number; progress: RenderProgress }
  /** A render warning (`RenderToPdfOptions.onWarning`: a font fallback,
   *  characters a face lacks, an image painted as a placeholder…),
   *  forwarded as it happens. */
  | { kind: 'warning'; id: number; warning: PdfWarning }
  | { kind: 'rendered'; id: number; bytes: Uint8Array }
  | { kind: 'error'; id: number; message: string; stack?: string }
  /** What an `inspect` read; no report when the file could not be read. */
  | { kind: 'inspected'; id: number; report?: PrintPdfReport; message?: string }
  /** What a `readArchive` read; no report when the file could not be read. */
  | { kind: 'archiveRead'; id: number; report?: PdfArchiveReport; message?: string }
  /** The worker cannot reach fonts or decode SVG itself: it asks the host.
   *  `codePoints` are the characters the pages set in the face
   *  (`PdfFontRequest`). */
  | { kind: 'font'; askId: number; family: string; weight: number; style: 'normal' | 'italic'; codePoints?: number[]; requestFamily?: string }
  | { kind: 'rasterize'; askId: number; svg: string; widthPx: number; heightPx: number }
  /** A placed PDF a PDF/A file cannot take as it is, drawn by the host
   *  (`rasterizePdf`, #1997); its bytes are copied. */
  | { kind: 'rasterizePdf'; askId: number; bytes: Uint8Array; widthPx: number; heightPx: number };
