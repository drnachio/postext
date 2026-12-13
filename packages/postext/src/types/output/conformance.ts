// The standards a PDF declares it meets (#1962): PDF/A (ISO 19005) and
// PDF/UA (ISO 14289), next to `print.standard` (PDF/X).

/** A conformance target of `pdfGeneration.conformance`. PDF/A: part 1
 *  (PDF 1.4: no transparency, no attachments, #1994) at level b or a; part
 *  2 (PDF 1.7) and 3 (attachments of any kind) at level b (appearance), u
 *  (every glyph maps to Unicode) or a (tagged); part 4 (PDF 2.0) and 4f
 *  (attachments). PDF/UA-1: tagged for assistive technology, on PDF 1.7
 *  at most. PDF/UA-2 (#1995): the PDF 2.0 form, alone or with part 4. */
export type PdfConformance =
  | 'pdfa-1b' | 'pdfa-1a'
  | 'pdfa-2b' | 'pdfa-2u' | 'pdfa-2a'
  | 'pdfa-3b' | 'pdfa-3u' | 'pdfa-3a'
  | 'pdfa-4' | 'pdfa-4f'
  | 'pdfua-1' | 'pdfua-2';

/** Where a PDF/UA-2 file carries each formula's MathML
 *  (`pdfGeneration.formulaMathML`, #1976), beside its `/Alt`: `'auto'`
 *  as an associated file, or nowhere in a PDF/A-4 file (which takes no
 *  attachment); `'associated'` as an associated file of the `Formula`
 *  (`application/mathml+xml`); `'structure'` as MathML structure elements
 *  under the `Formula` (ISO 32005); `'none'` the `/Alt` only. A PDF/UA-1
 *  file (PDF 1.7) has no place for MathML. */
export type PdfFormulaMathML = 'auto' | 'associated' | 'structure' | 'none';

/** A file `pdfGeneration.archive.attach` puts into a PDF/A-3 or PDF/A-4f
 *  file: the chapters' Markdown (`source`), the book's config
 *  (`config`), or the tables of its resources as CSV (`data`). */
export type PdfArchiveAttachment = 'source' | 'config' | 'data';

/** `pdfGeneration.archive`: what the writer does when the document holds
 *  what a target forbids, and the files the archive copy carries. */
export interface PdfArchiveConfig {
  /** `'fix'` (default): the writer removes or converts what the targets
   *  forbid (form scripts, attachments a part does not allow, PDF/A-1
   *  transparency flattened over the paper) and says so in a warning. `'error'`: the export stops and names each
   *  problem. */
  onConflict?: 'fix' | 'error';
  /** Files attached to the PDF as associated files (PDF/A-3, PDF/A-4f).
   *  Default none. */
  attach?: PdfArchiveAttachment[];
}

/** `pdfGeneration.archive` with its defaults filled in. */
export interface ResolvedPdfArchiveConfig {
  onConflict: 'fix' | 'error';
  attach: PdfArchiveAttachment[];
}
