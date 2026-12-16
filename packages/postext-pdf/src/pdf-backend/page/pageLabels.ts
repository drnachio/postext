import {
  PDFArray,
  PDFDict,
  PDFHexString,
  PDFName,
  PDFNumber,
  PDFString,
  type PDFDocument,
} from 'pdf-lib';
import type { PageLabelRun, VDTDocument } from 'postext';
import { collectPageLabelRuns, formatNumeral } from 'postext';

/**
 * postext `NumeralStyle` → PDF `/S` style code. PDF 1.7 §12.4.2 supports
 * `/D` (decimal), `/R` (upper roman), `/r` (lower roman), `/A` (upper
 * letters A–Z, AA–ZZ), `/a` (lower letters a–z, aa–zz). The PDF letter
 * variants only survive up to 26 (AA repeats A twice, not 27) so we
 * only emit them when the entire run fits within ±26; otherwise we
 * drop the style and emit per-page `/P` prefix entries carrying the
 * literal label.
 */
const STYLE_CODE: Record<string, 'D' | 'R' | 'r' | 'A' | 'a' | null> = {
  decimal: 'D',
  'upper-roman': 'R',
  'lower-roman': 'r',
  'upper-alpha': 'A',
  'lower-alpha': 'a',
};

/** A page label as PDF text: a literal string when it is printable ASCII
 *  (`AA`), else UTF-16 hex (一, 〇, ①), which a literal cannot carry. */
function labelText(label: string): PDFString | PDFHexString {
  return /^[\x20-\x7e]*$/.test(label) ? PDFString.of(label) : PDFHexString.fromText(label);
}

/** Emit a `/PageLabels` number tree on the PDF catalog. No-op when
 *  `doc.pages` is empty. Alpha runs whose max value exceeds 26 fall back
 *  to per-page `/P` prefix entries so PDF viewers show the exact postext
 *  label (`AA`, `AB`, …) rather than the PDF repeated-letter scheme; so do
 *  the styles PDF has no code for (Chinese numerals, circled and fullwidth
 *  digits), each page's label written out. */
export function addPageLabels(pdfDoc: PDFDocument, input: VDTDocument | VDTDocument[]): void {
  const docs = Array.isArray(input) ? input : [input];
  // One page list for the whole PDF: a book is several documents in a row.
  const pages = docs.flatMap((doc) => doc.pages);
  if (pages.length === 0) return;

  const ctx = pdfDoc.context;
  const nums = PDFArray.withContext(ctx);
  const runs: PageLabelRun[] = collectPageLabelRuns(
    pages.map((p) => {
      const custom = p.explicitPageLabel === true && (
        p.pageLabel === ''
        || !STYLE_CODE[p.pageNumberFormat]
        || formatNumeral(p.pageNumberValue, p.pageNumberFormat) !== p.pageLabel
      );
      return {
        value: p.pageNumberValue,
        label: p.pageLabel,
        format: p.pageNumberFormat,
        ...(custom ? { custom: true } : {}),
      };
    }),
  );

  for (const run of runs) {
    const code = STYLE_CODE[run.format] ?? null;
    const isAlpha = run.format === 'upper-alpha' || run.format === 'lower-alpha';

    if (run.custom || !code || (isAlpha && run.maxValue > 26)) {
      for (let i = run.startPageIndex; i <= run.endPageIndex; i++) {
        const page = pages[i]!;
        const dict = PDFDict.withContext(ctx);
        dict.set(PDFName.of('P'), labelText(page.pageLabel));
        nums.push(PDFNumber.of(i));
        nums.push(dict);
      }
      continue;
    }

    const dict = PDFDict.withContext(ctx);
    dict.set(PDFName.of('S'), PDFName.of(code));
    if (run.startAt !== 1) dict.set(PDFName.of('St'), PDFNumber.of(run.startAt));
    nums.push(PDFNumber.of(run.startPageIndex));
    nums.push(dict);
  }

  const pageLabels = PDFDict.withContext(ctx);
  pageLabels.set(PDFName.of('Nums'), nums);
  pdfDoc.catalog.set(PDFName.of('PageLabels'), pageLabels);
}
