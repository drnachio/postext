// postext/braille. Logical pages are independent of print layout and fonts.
import { manuscript } from '../session/manuscript.js';
import { SessionLibrary } from '../session/index.js';
import { brailleAscii } from './cells.js';
import type { PefOptions } from './pef.js';
import type { BrailleDocumentOptions, BraillePefResult, BrailleResult } from './types.js';

/** Encode the supplied cells even when a transcriber has edited the returned pages. */
export function brfOf(pages: readonly (readonly string[])[]): string {
  return pages.map((lines) => lines.map((l) => brailleAscii(l).replace(/ +$/, '')).join('\r\n') + '\r\n\f').join('');
}

/** Use the same manuscript, text codes, formulas and page breaks as the native writer. */
export async function renderToBrf(options: BrailleDocumentOptions): Promise<BrailleResult> {
  return render(options);
}

/** Produce PEF without an intermediate BRF or a second copy of the translated rows. */
export async function renderToPef(options: BrailleDocumentOptions, pef: PefOptions = {}): Promise<BraillePefResult> {
  return render(options, pef);
}

function render(options: BrailleDocumentOptions): Promise<BrailleResult>;
function render(options: BrailleDocumentOptions, pef: PefOptions): Promise<BraillePefResult>;
async function render(options: BrailleDocumentOptions, pef?: PefOptions) {
  const config = options.config ?? {};
  const lang = options.lang ?? config.locale ?? 'en';
  const sourceId = options.chapters[0]?.id || 'book';
  const { files, suppliedCitations } = await manuscript({
    ...options, config: { ...config, braille: { ...config.braille, ...options.braille } },
  }, options.title || sourceId);
  const session = (await SessionLibrary.fromPackage()).session();
  try {
    session.openProject(files());
    const request = {
      lang, suppliedCitations, sourceId,
      braille: { omitImplicitTitle: !options.title },
    };
    return pef ? session.braillePages({ ...request, pef }) : session.braillePages(request);
  } finally {
    session.close();
  }
}
