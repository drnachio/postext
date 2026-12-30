// postext/braille. Logical pages are independent of print layout and fonts.
import { bookCitationContexts, chapterMayHaveCitation, citationSourceOf } from '../citations/context.js';
import { citationEngine, ensureCitationEngine } from '../citations/registry.js';
import { resolveAllConfig } from '../pipeline/config.js';
import { codeParseOptions } from '../pipeline/code/codeBlocks.js';
import { nativeCitations } from '../vdt/nativeCitations.js';
import { CONFIG_VERSION } from '../bundle/configVersion/rules.js';
import { loadLayoutEngine } from '../knuthPlass/wasm/engine.js';
import { SessionLibrary } from '../session/index.js';
import { brailleAscii } from './cells.js';
import type { PefOptions } from './pef.js';
import type { BrailleDocumentOptions, BraillePefResult, BrailleResult } from './types.js';

/** Encode the supplied cells even when a transcriber has edited the returned pages. */
export function brfOf(pages: readonly (readonly string[])[]): string {
  return pages.map((lines) => lines.map((l) => brailleAscii(l).replace(/ +$/, '')).join('\r\n') + '\r\n\f').join('');
}

// A caller can supply a citation processor. The session accepts its formatted
// runs with positions for the whole manuscript, including captions.
async function suppliedCitations(options: BrailleDocumentOptions) {
  if (!options.chapters.some(c => chapterMayHaveCitation(c.markdown))
      && !options.resources?.some(r => r.caption?.includes('@') || r.note?.includes('@'))) return;
  await ensureCitationEngine();
  const processor = citationEngine();
  if (!processor || processor.nativeCatalog) return;
  const settings = resolveAllConfig(options.config);
  const parse = codeParseOptions(settings);
  const sources = options.chapters.map(c => citationSourceOf(c.markdown, parse));
  const parts = bookCitationContexts(sources, options.resources);
  const last = parts.at(-1);
  if (!last?.items.length) return;
  const citations = {
    ...last, local: parts.flatMap(part => part.local),
    captions: Object.fromEntries(parts.flatMap(part => Object.entries(part.captions ?? {}))),
  };
  return nativeCitations({ markdown: '', citations }, options.config);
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
  const citations = await suppliedCitations(options);
  const { instance } = await loadLayoutEngine();
  const config = options.config ?? {};
  const lang = options.lang ?? config.locale ?? 'en';
  const chapters = options.chapters.length ? options.chapters : [{ id: 'book', markdown: '' }];
  const name = options.title || chapters[0]!.id || 'book';
  const manifest = {
    id: 'document', version: 2, name, locale: lang, configVersion: CONFIG_VERSION,
    config: { ...config, braille: { ...config.braille, ...options.braille } },
    resources: options.resources ?? [],
    chapters: chapters.map((_, i) => ({ file: `chapter-${i}.md`, title: '' })),
  };
  const encoder = new TextEncoder();
  function* files(): Iterable<readonly [string, Uint8Array]> {
    if (citations) yield ['book.json', encoder.encode(JSON.stringify({ citations }))];
    yield ['preset.json', encoder.encode(JSON.stringify(manifest))];
    for (const [i, chapter] of chapters.entries()) yield [manifest.chapters[i]!.file, encoder.encode(chapter.markdown)];
  }
  const session = new SessionLibrary(instance.exports).session();
  try {
    session.openProject(files());
    const request = {
      lang, suppliedCitations: !!citations, sourceId: chapters[0]!.id || 'book',
      braille: { omitImplicitTitle: !options.title },
    };
    return pef ? session.braillePages({ ...request, pef }) : session.braillePages(request);
  } finally {
    session.close();
  }
}
