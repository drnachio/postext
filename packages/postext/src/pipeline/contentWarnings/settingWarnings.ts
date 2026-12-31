// The value of a production finding and the suggestion of a PDF finding
// are reason codes. They come from the engine, never from a spelling check.
import type { ConfigWarning } from '../../vdt.js';

function productionReason(value: string): string | undefined {
  switch (value) {
    case 'badText': return 'has a value of the wrong kind';
    case 'badNumber': return 'has no number that can be used';
    case 'badMeasure': return 'is no measure of a binding';
    case 'missingId': return 'needs an identifier that no other entry has';
    case 'unknownStyle': return 'names no binding style';
  }
}

export function unusedSettingText({ path, value, used, suggestion }: ConfigWarning): string {
  if (path.endsWith('.unit') && path.includes('.placement.size.')) {
    return `unknown unit "${value}" — ${used} applies. Use px, pt, mm, cm, in, em or rem`;
  }
  if (path.startsWith('production')) {
    const reason = productionReason(value);
    if (reason) return `${reason} — left out`;
  }
  const wrong = value ? `"${value}"` : 'this value';
  const action = used ? ` — ${used} applies` : '';
  const hint = suggestion ? ` (did you mean "${suggestion}"?)` : '';
  return `${wrong} cannot be used here${action}${hint}`;
}

export function pdfConflictText({ value, used, suggestion }: ConfigWarning): string {
  switch (suggestion) {
    case 'unknown': return `"${value}" names no conformance target — left out`;
    case 'twoPdfA': return `a file meets one PDF/A target — the first is kept and ${value} is left out`;
    case 'twoPdfUa': return `a file meets one part of PDF/UA — ${used} is kept`;
    case 'pdfA4WithUa1': return `${value} is PDF 2.0 and PDF/UA-1 is not — ${used} is kept and ${value} is left out`;
    case 'pdfA4WithPdfX': return `${value} is PDF 2.0 and the PDF/X standard of the book is not — ${value} is left out`;
    case 'pdfUa2WithEarlierPdfA': return `PDF/UA-2 needs PDF 2.0, which this PDF/A part is not — tagged as ${used}`;
    case 'pdfUa2WithPdfX': return `PDF/UA-2 needs PDF 2.0, which PDF/X is not — tagged as ${used}`;
    case 'untagged': return `${value} needs an accessible file — the file is tagged`;
    case 'attachNotAllowed': return `this PDF/A part takes no attachments — ${value} not attached`;
    case 'mathmlWithoutUa2': return 'only PDF/UA-2 has a place for MathML — the formulas keep their descriptions';
    case 'mathmlFileWithPdfA4': return 'PDF/A-4 takes no attachments — the MathML is written as structure elements';
    default: return `incompatible PDF setting "${value}" — ${used ? `using ${used}` : 'left out'}`;
  }
}
