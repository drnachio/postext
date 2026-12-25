// The document of the native engine (`postext/session`) as a VDTDocument,
// for the renderers of this package.
import { resolveAllConfig } from '../pipeline/config.js';
import type { DocumentMetadata, PostextConfig } from '../types.js';
import type { VDTBlock } from './blocks.js';
import type { VDTDocument } from './document.js';
import type { VDTPage } from './pages.js';
import { decodeCompactValue } from './compact.js';

/** The blocks of `pages` in reading order: those of the columns of each
 *  page, then its notes and the boxes apart from them. A figure in a band
 *  is only in its page. */
function documentBlocks(pages: readonly VDTPage[]): VDTBlock[] {
  return pages.flatMap((page) => [
    ...page.columns.flatMap((column) => column.blocks),
    ...(page.floats ?? []).filter((block) => block.type !== 'resource'),
  ]);
}

/**
 * The {@link VDTDocument} of a book composed by a native session, from the
 * bytes of `session.documentTree()` and the configuration that the session
 * opened. The canvas, HTML, PDF and EPUB renderers take it as they take
 * the result of `buildDocument`. It has no layout state: a build cannot
 * continue from it.
 */
export function nativeDocument(bytes: Uint8Array, config?: PostextConfig, metadata?: DocumentMetadata): VDTDocument {
  const tree = decodeCompactValue(bytes) as Omit<VDTDocument, 'config' | 'blocks'>;
  if (!Array.isArray(tree?.pages)) throw new TypeError('nativeDocument needs the bytes of documentTree()');
  return { ...tree, metadata: metadata ?? tree.metadata, config: resolveAllConfig(config), blocks: documentBlocks(tree.pages) };
}
