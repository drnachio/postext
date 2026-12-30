// Produce the article and all of its semantically related fields in a
// single Rust operation. Asset bytes do not pass through JSON.
import type { JatsDocumentOptions, JatsResult } from './types.js';
import { writeRecord } from './record.js';

/** Write the article as JATS XML, with the figures' files it names. */
export async function jatsDocument(options: JatsDocumentOptions): Promise<JatsResult> {
  const s = options.jats ?? {};
  const settings: JatsResult['settings'] = {
    tagSet: s.tagSet ?? 'publishing', version: s.version ?? '1.4', profile: s.profile ?? 'none',
    math: s.math ?? 'mathml+tex', references: s.references ?? 'both', figureFormat: s.figureFormat ?? 'original',
    assetDir: s.assetDir ?? '',
  };
  const { xml, assets, warnings, references, metadata, abstractText } =
    await writeRecord<JatsResult['article']>('jats', options, settings);
  return { xml, assets, warnings, settings, article: metadata, references, abstract: abstractText };
}
