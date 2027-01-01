// Adapt in-memory book inputs without reading host paths or writing an archive.
import type { PostextConfig, Resource } from '../types.js';
import { bookCitationContexts, chapterMayHaveCitation, citationSourceOf } from '../citations/context.js';
import { citationEngine, ensureCitationEngine } from '../citations/registry.js';
import { resolveAllConfig } from '../pipeline/config.js';
import { codeParseOptions } from '../pipeline/code/codeBlocks.js';
import { nativeCitations } from '../vdt/nativeCitations.js';
import { CONFIG_VERSION } from '../bundle/configVersion/rules.js';

interface Source {
  chapters: readonly { id: string; title?: string; markdown: string }[];
  resources?: readonly Resource[];
  config?: PostextConfig;
  lang?: string;
  start?: unknown;
}

// A caller can supply a citation processor. The session accepts its formatted
// runs with positions for the whole manuscript, including captions.
async function suppliedCitations(options: Source) {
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

export async function manuscript(options: Source, name: string) {
  const citations = await suppliedCitations(options);
  return { files: sourceFiles(options, name, citations), suppliedCitations: !!citations };
}

/** A virtual project for a source-only command. No composition or citation processing. */
export function sourceFiles(options: Source, name: string, citations?: unknown) {
  const config = options.config ?? {};
  const chapters = options.chapters.length ? options.chapters : [{ title: '', markdown: '' }];
  const manifest = {
    id: 'document', version: 2, name, locale: options.lang ?? config.locale ?? 'en',
    configVersion: CONFIG_VERSION, config, resources: options.resources ?? [],
    start: options.start,
    chapters: chapters.map((c, i) => ({ file: `chapter-${i}.md`, title: c.title ?? '' })),
  };
  const encoder = new TextEncoder();
  function* files(): Iterable<readonly [string, Uint8Array]> {
    if (citations) yield ['book.json', encoder.encode(JSON.stringify({ citations }))];
    yield ['preset.json', encoder.encode(JSON.stringify(manifest))];
    for (const [i, chapter] of chapters.entries()) yield [manifest.chapters[i]!.file, encoder.encode(chapter.markdown)];
  }
  return files;
}
