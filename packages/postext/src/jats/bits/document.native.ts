import type { BitsDocumentOptions, BitsResult } from './types.js';
import { writeRecord } from '../record.js';

/** Write the book as BITS XML, with the figures' files it names. */
export async function bitsDocument(options: BitsDocumentOptions): Promise<BitsResult> {
  const s = options.bits ?? {};
  const settings: BitsResult['settings'] = {
    version: s.version ?? '2.2', math: s.math ?? 'mathml+tex', references: s.references ?? 'both',
    figureFormat: s.figureFormat ?? 'original', assetDir: s.assetDir ?? '',
  };
  const { xml, assets, warnings, references, metadata } =
    await writeRecord<BitsResult['book']>('bits', options, settings);
  return { xml, assets, warnings, settings, book: metadata, references };
}
