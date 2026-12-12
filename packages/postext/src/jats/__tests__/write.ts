// Writes the fixture article for the tests: the numbered citation engine
// registered around the call.

import { registerCitationEngine } from '../../citations/registry.js';
import { jatsDocument } from '../document.js';
import type { JatsDocumentOptions, JatsResult, JatsSettings } from '../types.js';
import { ARTICLE_CONFIG, ARTICLE_FILES, ARTICLE_MD, ARTICLE_RESOURCES, NUMBERED_ENGINE } from '../__fixtures__/article.js';

export async function writeArticle(jats: JatsSettings = {}, markdown = ARTICLE_MD, more: Partial<JatsDocumentOptions> = {}): Promise<JatsResult> {
  registerCitationEngine(NUMBERED_ENGINE);
  try {
    return await jatsDocument({
      chapters: [{ id: 'article.md', markdown }],
      config: ARTICLE_CONFIG,
      resources: ARTICLE_RESOURCES,
      resourceBytes: (id) => ARTICLE_FILES.get(id),
      jats,
      ...more,
    });
  } finally {
    registerCitationEngine(undefined);
  }
}
