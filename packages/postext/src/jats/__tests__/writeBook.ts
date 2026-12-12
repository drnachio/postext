// Writes the fixture book for the BITS tests: the numbered citation engine
// registered around the call.

import { registerCitationEngine } from '../../citations/registry.js';
import { bitsDocument } from '../bits/document.js';
import type { BitsDocumentOptions, BitsResult, BitsSettings } from '../bits/types.js';
import { ARTICLE_FILES, ARTICLE_RESOURCES, NUMBERED_ENGINE } from '../__fixtures__/article.js';
import { BOOK_CHAPTERS, BOOK_CONFIG } from '../__fixtures__/book.js';

export async function writeBook(bits: BitsSettings = {}, more: Partial<BitsDocumentOptions> = {}): Promise<BitsResult> {
  registerCitationEngine(NUMBERED_ENGINE);
  try {
    return await bitsDocument({
      chapters: BOOK_CHAPTERS,
      config: BOOK_CONFIG,
      resources: ARTICLE_RESOURCES,
      resourceBytes: (id) => ARTICLE_FILES.get(id),
      bits,
      ...more,
    });
  } finally {
    registerCitationEngine(undefined);
  }
}
