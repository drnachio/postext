// File ids are opaque caller tokens. Only the Rust resource index crosses
// the boundary. An asynchronous rasterizer can resolve one image at a time.
import { SessionLibrary, type NativeSession } from '../session/index.js';
import { manuscript } from '../session/manuscript.js';
import type { BitsDocumentOptions, BitsResult } from './bits/types.js';
import type { JatsDocumentOptions, JatsFigureFormat, JatsResult } from './types.js';

interface RecordData<T> extends Pick<JatsResult, 'xml' | 'warnings' | 'references'> {
  metadata: T;
  assetIds: string[];
  abstractText: string[];
}

async function figures(
  session: NativeSession, options: JatsDocumentOptions, want: JatsFigureFormat, suppliedCitations: boolean,
) {
  const keys = session.request<string[]>('scholarlyFigures', { suppliedCitations });
  if (!options.resourceBytes || !keys.length) return;
  const resources = new Map(options.resources?.map(r => [r.id, r]));
  for (const [index, id] of keys.entries()) {
    const resource = resources.get(id);
    const bitmap = resource?.kind === 'bitmap' ? resource.bitmap : undefined;
    const svg = resource?.kind === 'svg' ? resource.svg : undefined;
    if (!bitmap && !svg) continue;
    const print = want === 'tiff' && bitmap?.printFormat === 'tiff' && bitmap.printFileId;
    const original = print ? options.resourceBytes(print) : undefined;
    const bytes = original ?? options.resourceBytes(bitmap?.fileId ?? svg!.fileId);
    if (!bytes) continue;
    const format = original ? 'tiff' : bitmap ? bitmap.format.replace(/^image\//, '') : 'svg';
    if (want !== 'original' && format !== want && !(want === 'tiff' && format === 'tif')) {
      const image = await options.rasterize?.(bytes, format, bitmap?.width ?? svg?.width, bitmap?.height ?? svg?.height)
        .catch(() => undefined);
      if (image) {
        const { width, height, rgba } = image;
        session.request('scholarlyFigure', { index, format, width, height }, rgba);
        continue;
      }
    }
    session.request('scholarlyFigure', { index, format }, bytes);
  }
}

export async function writeRecord<T>(
  format: 'jats' | 'bits', options: JatsDocumentOptions | BitsDocumentOptions,
  settings: JatsResult['settings'] | BitsResult['settings'],
) {
  const title = 'title' in options ? options.title : undefined;
  const source = await manuscript(options, title || 'document');
  const session = (await SessionLibrary.fromPackage()).session();
  try {
    await session.loadWriters();
    session.openProject(source.files());
    const hostFigures = !!options.resources?.some(r => r.kind === 'bitmap' || r.kind === 'svg');
    if (hostFigures) await figures(session, options, settings.figureFormat, source.suppliedCitations);
    const record = session.request<RecordData<T>>('scholarlyRecord', {
      format, hostFigures, omitImplicitTitle: !title, scholarly: { ...settings, citationStyle: 'configured' },
      lang: options.lang, suppliedCitations: source.suppliedCitations,
    });
    const assets = session.companions().map(({ name, mime }, i) => ({
      path: name, mediaType: mime, resourceId: record.assetIds[i]!, bytes: session.companion(i),
    }));
    return { ...record, assets };
  } finally {
    session.close();
  }
}
