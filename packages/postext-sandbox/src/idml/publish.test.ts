import { describe, expect, it, vi } from 'vitest';
import { unzipSync } from 'fflate';
import type { PublicationInput } from 'postext/worker';
import { idmlDelivery } from './idmlExport.js';
import { publishIdml, type IdmlJob } from './publish.js';

vi.mock('../storage/blobStore.js', () => ({
  getBlob: async (id: string) => ({ bytes: new TextEncoder().encode(id).buffer }),
}));
vi.mock('../controls/fonts/fontLoader.js', () => ({
  getConfigFontFamilies: () => ['Open', 'Private', 'Restricted'],
}));
vi.mock('./idmlFonts.js', () => ({
  idmlFontWithheld: (family: string) => family === 'Private',
  sandboxIdmlFaces: vi.fn(),
}));

const bytes = Uint8Array.of(80, 75);
const input = (): IdmlJob => ({
  chapters: [{ id: 'one', title: 'Plants', markdown: '# Plants', createdAt: 0, updatedAt: 0 }],
  config: { customFonts: [{ name: 'Restricted', variants: [], redistributable: false }] },
  resources: [{
    id: 'photo', typeId: 'figure', kind: 'bitmap',
    bitmap: { fileId: 'preview', printFileId: 'print', width: 10, height: 20 },
  }] as IdmlJob['resources'],
  plan: { chapters: [{ continuation: { pageIndexOffset: 4 } }] } as IdmlJob['plan'],
  title: 'Plants', build: vi.fn(),
});

describe('IDML from the project', () => {
  it('uses the print master, project start, explicit rights and the original source', async () => {
    const job = input();
    const publish = vi.fn(async (_: PublicationInput) => ({
      bytes, pages: 4, diagnostics: [],
      companions: [
        { name: 'Links/photo.tif', size: 2, bytes, mime: 'image/tiff' },
        { name: 'Document fonts/Open.ttf', size: 2, bytes, mime: 'font/ttf' },
      ],
      exportDiagnostics: [
        { code: 'idml.font.restricted', severity: 'warning' as const, source: null, page: null, details: { family: 'Private' }, message: 'Restricted' },
        { code: 'image.svg', severity: 'warning' as const, source: null, page: null, message: 'Check the SVG' },
      ],
    }));
    const onWarning = vi.fn();
    const file = await publishIdml({ ...job, publish, onWarning, choices: { images: 'link', fonts: true, text: 'frames' } });
    expect(publish).toHaveBeenCalledOnce();
    expect(publish.mock.calls[0]![0]).toMatchObject({
      format: 'idml', conditions: 'all', redistributableFamilies: ['Open'], embedFonts: true,
      source: { chapters: [{ id: 'one', markdown: '# Plants' }], start: { pageIndexOffset: 4 } },
      idml: { originals: true, text: 'frames', spreads: 'auto', images: 'link', lineBreaks: 'keep' },
    });
    expect([...publish.mock.calls[0]![0].resourceBytes!.keys()]).toEqual(['preview', 'print']);
    expect(job.build).not.toHaveBeenCalled();
    expect(file).toMatchObject({ name: 'Plants.zip', pages: 4, withheld: ['Private'], links: ['Links/photo.tif'], fonts: ['Document fonts/Open.ttf'] });
    expect(Object.keys(unzipSync(file.bytes)).sort()).toEqual(['Document fonts/Open.ttf', 'Links/photo.tif', 'Plants.idml']);
    expect(onWarning).toHaveBeenCalledExactlyOnceWith({ code: 'image.svg', message: 'Check the SVG' });
  });

  it('rejects unexpected companions and never retries a failed native writer', async () => {
    const job = input();
    const publish = vi.fn(async () => ({
      bytes, pages: 1, diagnostics: [], exportDiagnostics: [],
      companions: [{ name: 'Document fonts/A.ttf', size: 2, bytes, mime: 'font/ttf' }],
    }));
    await expect(publishIdml({ ...job, publish })).rejects.toThrow('Unexpected IDML companion');
    await expect(publishIdml({ ...job, publish: async () => { throw new Error('writer failed'); } })).rejects.toThrow('writer failed');
    await expect(publishIdml({ ...job, publish, signal: AbortSignal.abort() })).rejects.toMatchObject({ name: 'AbortError' });
    expect(publish).toHaveBeenCalledOnce();
    expect(job.build).not.toHaveBeenCalled();
  });

  it('delivers bare packages intact and rejects nested or duplicate paths', () => {
    expect(idmlDelivery('Plants', bytes, [], []).bytes).toBe(bytes);
    for (const path of ['Links/../book', 'Document fonts/..', 'Links/one\\two', '/absolute']) {
      expect(() => idmlDelivery('Plants', bytes, [{ path, bytes }], [])).toThrow('companion');
    }
    const picture = { path: 'Links/a.svg', bytes };
    expect(() => idmlDelivery('Plants', bytes, [picture, picture], [])).toThrow('companion');
  });
});
