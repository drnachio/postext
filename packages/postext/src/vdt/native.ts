// The document of the native engine (`postext/session`) as a VDTDocument,
// for the renderers of this package.
import { resolveAllConfig } from '../pipeline/config.js';
import type { DocumentMetadata, PostextConfig } from '../types.js';
import type { VDTDocument } from './document.js';
import { documentOfTree } from './nativeTree.js';

/**
 * The {@link VDTDocument} of a book composed by a native session, from the
 * bytes of `session.documentTree()` and the configuration that the session
 * opened. The canvas, HTML, PDF and EPUB renderers take it as they take
 * the result of `buildDocument`. It has no layout state: a build cannot
 * continue from it.
 */
export function nativeDocument(bytes: Uint8Array, config?: PostextConfig, metadata?: DocumentMetadata): VDTDocument {
  const doc = documentOfTree(bytes, resolveAllConfig(config));
  return metadata ? { ...doc, metadata } : doc;
}
