// A book of the Books panel in braille (#1977): its chapters written by
// `postext/braille` on braille pages of its `braille` settings, as BRF
// (North American Braille ASCII) or PEF. Loaded only when asked for.

import { setCitationEngineLoader, type PostextConfig, type Resource } from 'postext';

// The citations and the list of works as the book's citation style prints
// them: loaded when a book cites.
setCitationEngineLoader(() => import('postext-citeproc/register'));

export interface BrailleCompileInput {
  chapters: readonly { id: string; markdown: string }[];
  config: PostextConfig;
  resources: readonly Resource[];
  locale: string;
  title: string;
  format: 'brf' | 'pef';
  baseName: string;
}

export interface BrailleCompiled {
  bytes: Uint8Array;
  fileName: string;
  mime: string;
  pages: number;
  warnings: string[];
}

export async function compileBraille(input: BrailleCompileInput): Promise<BrailleCompiled> {
  const { renderToBrf, brailleToPef } = await import('postext/braille');
  const result = await renderToBrf({
    chapters: input.chapters.map((c) => ({ id: c.id, markdown: c.markdown })),
    config: input.config,
    resources: input.resources,
    lang: input.config.locale ?? input.locale,
    title: input.title,
  });
  const pef = input.format === 'pef';
  const text = pef ? brailleToPef(result, { date: new Date().toISOString().slice(0, 10) }) : result.brf;
  return {
    bytes: new TextEncoder().encode(text),
    fileName: `${input.baseName}.${input.format}`,
    mime: pef ? 'application/x-pef+xml' : 'text/plain;charset=us-ascii',
    pages: result.pages.length,
    warnings: result.warnings.map((w) => w.message),
  };
}
