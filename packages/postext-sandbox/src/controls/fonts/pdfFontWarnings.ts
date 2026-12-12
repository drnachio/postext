import type { MissingImageWarning } from 'postext';
import type { PdfConformanceWarning, PdfFontWarning } from 'postext-pdf';

/** The warnings of the last PDF the PDF tab generated that the Checks panel
 *  lists (issue #196): characters a face lacks, a variable font set at its
 *  default weight, a large CFF face embedded whole, the figure features a
 *  face lacks (#1237), and a picture the PDF could not embed and drew as a
 *  placeholder (#1931: a book too heavy for the browser lost figures with
 *  nothing to say so). They stay listed until the next generation replaces
 *  them; once the book they came from is edited they are marked as from an
 *  earlier PDF, and another book drops them. A font fallback is left out:
 *  the provider's italic-to-upright stand-in is routine in the Sandbox.
 *  With them, what a PDF/A target made the writer change or leave out
 *  (#1962): form scripts, attachments, placed PDF pages, and the
 *  transparency PDF/A-1 flattened (#1994). */
export type PdfFontCheck = Extract<PdfFontWarning, { kind: 'missingGlyph' | 'variableFontDefaultInstance' | 'cffEmbeddedWhole' }> | MissingImageWarning | PdfArchiveCheck;

/** A PDF/A warning of the writer the Checks panel lists. The conflicts of
 *  `pdfGeneration.conformance` are left out: the config warning of the
 *  same name lists them before any PDF is written. */
export type PdfArchiveCheck = PdfConformanceWarning & { kind: (typeof PDF_ARCHIVE_KINDS)[number] };

const PDF_ARCHIVE_KINDS = ['pdfaFormScript', 'pdfaAttachmentSkipped', 'pdfaAttachmentMissing', 'pdfaPlacedPdf', 'pdfaTransparency'] as const;

/** Whether a PDF warning is a PDF/A one the Checks panel lists. */
export function isPdfArchiveCheck(warning: { kind: string }): warning is PdfArchiveCheck {
  return (PDF_ARCHIVE_KINDS as readonly string[]).includes(warning.kind);
}

/** The parts of the Sandbox state a PDF is generated from, as far as the
 *  font checks need them. */
export interface PdfFontCheckState {
  /** Bumped when another book (a preset, a project, a bundle) replaces the
   *  one open. */
  bookVersion: number;
  pdfScope: 'book' | 'chapter';
  activeChapterId: string;
  chapters: readonly { id: string }[];
  config: unknown;
  resources: unknown;
}

/** What a generation was made from: the book, and the inputs whose change
 *  leaves its PDF out of date (compared by identity, as the state is never
 *  edited in place). A chapter's PDF follows its own chapter only. */
export interface PdfFontChecksSource {
  bookVersion: number;
  scope: 'book' | 'chapter';
  text: unknown;
  config: unknown;
  resources: unknown;
}

/** The source of a PDF generated from `state`. */
export function pdfFontChecksSource(state: PdfFontCheckState): PdfFontChecksSource {
  return {
    bookVersion: state.bookVersion,
    scope: state.pdfScope,
    text: state.pdfScope === 'book' ? state.chapters : state.chapters.find((c) => c.id === state.activeChapterId) ?? state.chapters[0],
    config: state.config,
    resources: state.resources,
  };
}

let current: readonly PdfFontCheck[] = [];
let currentSource: PdfFontChecksSource | null = null;
const listeners = new Set<() => void>();

/** Whether a PDF warning is one the Checks panel lists. */
export function isPdfFontCheck(warning: { kind: string }): warning is PdfFontCheck {
  return warning.kind === 'missingGlyph' || warning.kind === 'variableFontDefaultInstance' || warning.kind === 'cffEmbeddedWhole' || warning.kind === 'missingImage' || isPdfArchiveCheck(warning);
}

/** The font warnings of the last PDF generated. */
export function pdfFontChecks(): readonly PdfFontCheck[] {
  return current;
}

/** The last PDF's font warnings as they stand for `state`: none when they
 *  came from another book; `stale` when the book, the settings or the
 *  resources changed since that PDF (or it rendered another scope or
 *  chapter). */
export function pdfFontChecksFor(state: PdfFontCheckState): { checks: readonly PdfFontCheck[]; stale: boolean } {
  if (current.length === 0 || !currentSource || currentSource.bookVersion !== state.bookVersion) return { checks: [], stale: false };
  const now = pdfFontChecksSource(state);
  const stale = now.scope !== currentSource.scope
    || now.text !== currentSource.text
    || now.config !== currentSource.config
    || now.resources !== currentSource.resources;
  return { checks: current, stale };
}

/** Replace the list with a new generation's warnings, and what that
 *  generation was made from. A failed generation passes none. */
export function setPdfFontChecks(checks: readonly PdfFontCheck[], source: PdfFontChecksSource | null = null): void {
  const unchanged = checks.length === 0 && current.length === 0;
  currentSource = source;
  if (unchanged) return;
  current = checks;
  for (const cb of listeners) cb();
}

/** Be told when {@link pdfFontChecks} changes; returns the unsubscribe
 *  function. */
export function onPdfFontChecksChange(cb: () => void): () => void {
  listeners.add(cb);
  return () => {
    listeners.delete(cb);
  };
}
