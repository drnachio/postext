import { metadataText, parseMarkdown } from 'postext';
import type { ComposedBook } from '../../book/types.js';

/** The first title line can carry an entire introduction, credits and
 *  layout instructions. Read just that line with the editor's parser. */
function headingTitle(markdown: string): string {
  const line = /^#[\t ]+.+$/m.exec(markdown)?.[0];
  if (!line) return '';
  const heading = parseMarkdown(line)[0];
  return heading?.type === 'heading' ? heading.text : '';
}

/** Shared by the download, the file offered to other apps and the print report. */
export function pdfFileName(book: Pick<ComposedBook, 'metadata' | 'markdown'>): string {
  const title = metadataText(book.metadata.title)?.trim() || headingTitle(book.markdown);
  const name = title.normalize('NFC').replace(/[^\p{L}\p{M}\p{N}_-]+/gu, '-');
  // Leave room for the extension and a download number, without splitting
  // a character or allocating an encoded copy of a long title.
  const { read } = new TextEncoder().encodeInto(name, new Uint8Array(200));
  const stem = name.slice(0, read).replace(/^-+|-+$/g, '');
  return `${stem || 'document'}.pdf`;
}
