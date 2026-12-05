import type { PostextContent } from '../types.js';

/**
 * The key the layout worker keeps a built document under: the host's
 * fingerprint of the build (`cacheKey`) and what of the content's own
 * options makes another document of the same text. The editing layout
 * (`PostextContent.editing`, #1788) does: a host that turns it on need not
 * put it in its fingerprint. Undefined without a fingerprint (the document
 * is not kept).
 */
export function documentCacheKey(cacheKey: string | undefined, content: Pick<PostextContent, 'editing'>): string | undefined {
  if (!cacheKey) return undefined;
  return content.editing ? `${cacheKey}\u0000editing` : cacheKey;
}
