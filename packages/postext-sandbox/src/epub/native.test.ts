import { describe, expect, it, vi } from 'vitest';
import type { PostextConfig, Resource } from 'postext';
import type { EpubWeightReport, RenderToEpubOptions } from 'postext-epub';
import type { LayoutWorkerHandle } from 'postext/worker';
import { epubWarningOf, publishCourse, publishEpub, readerFiles, readerFonts } from './native.js';

const metadata = { title: 'The park', language: 'en', modified: new Date('2025-03-01T12:00:00Z') };
const options: RenderToEpubOptions = { layout: 'fixed', metadata };
const chapters = [{ id: 'one', title: 'One', markdown: '# One', createdAt: 0, updatedAt: 0 }];
const bytes = Uint8Array.of(1, 2, 3);

describe('the EPUB tab and Books publication', () => {
  it('only collects the screen assets, each once, including self-hosted media', async () => {
    const resources = [
      { svg: { fileId: 'diagram', pdfFileId: 'drawing.pdf' } },
      { bitmap: { fileId: 'still', printFileId: 'master' } },
      { video: { fileId: 'film', poster: { fileId: 'still' } } },
    ] as Resource[];
    const resourceBytes = vi.fn(async () => ({ bytes, mediaType: 'application/octet-stream' }));
    const files = await readerFiles(resources, {}, { ...options, resourceBytes });
    expect(resourceBytes).toHaveBeenCalledTimes(3);
    expect([...files.keys()].sort()).toEqual(['diagram', 'film', 'still']);
    expect(files.get('film')).toBe(bytes);
  });

  it('only offers a private family through its named, permitted stand-in', () => {
    const file = (family: string) => ({ family, weight: 400, style: 'normal' as const, bytes, format: 'ttf' as const });
    const config: PostextConfig = { customFonts: [
      { name: 'Private', redistributable: false, fallback: 'Another', variants: [] },
      { name: 'No', redistributable: false, fallback: 'Private', variants: [] },
    ] };
    const plan = readerFonts(config, {
      ...options, fonts: [file('Text'), file('Text'), file('Private'), file('No'), { ...file('Unlicensed'), redistributable: false }],
    });
    expect(plan.redistributableFamilies).toEqual(['Text', 'Another']);
    expect(plan.replacements).toEqual([{ ...file('Private'), standIn: 'Another' }]);
  });

  it.each(['fixed', 'reflowable'] as const)('sends %s metadata, cover and continuation and reports the measured size', async layout => {
    const onReport = vi.fn();
    const onWarning = vi.fn();
    const epubReport = { totalBytes: bytes.length, overLimit: true, delivery: { megabytes: 3 } } as EpubWeightReport;
    const publish = vi.fn<NonNullable<LayoutWorkerHandle['publish']>>(async () => ({
      bytes, pages: 8, epubReport, diagnostics: [], exportDiagnostics: [
        { severity: 'warning', code: 'epub.epubWeight', message: 'large', page: null, source: null },
      ],
    }));
    const cover = { bytes, mediaType: 'image/png' as const, alt: 'Park' };
    const config = { epubGeneration: { delivery: { warnAboveMb: 2 } } };
    const start = { pageIndexOffset: 6 };
    const file = await publishEpub({ publish, chapters, start, config, resources: [], options: { ...options, layout, cover, onReport, onWarning } });
    expect(publish.mock.calls[0]?.[0]).toMatchObject({
      format: layout === 'fixed' ? 'epub-fixed' : 'epub',
      source: { start, chapters: [{ id: 'one', markdown: '# One' }] },
      metadata: { title: 'The park', modified: metadata.modified.toISOString() }, cover: bytes,
    });
    expect(file.bytes).toBe(bytes);
    expect(onReport).toHaveBeenCalledWith(epubReport);
    expect(onWarning).toHaveBeenCalledExactlyOnceWith({ kind: 'epubWeight', limit: 2, megabytes: 3 });
  });

  it('preserves host resource IDs and names when reporting a missing picture or a withheld face', () => {
    const notice = { severity: 'warning' as const, message: 'unavailable', page: null, source: null };
    expect(epubWarningOf({ ...notice, code: 'missingImage', details: { fileId: '../poster' } }))
      .toEqual({ kind: 'missingImage', fileId: '../poster' });
    expect(epubWarningOf({ ...notice, code: 'font-withheld', details: { family: 'Book' } }))
      .toEqual({ kind: 'fontWithheld', family: 'Book' });
  });

  it.each(['1.2', '2004'] as const)('publishes the chosen SCORM %s units with their original offsets', async version => {
    const onWarning = vi.fn();
    const publish = vi.fn<NonNullable<LayoutWorkerHandle['publish']>>(async () => ({
      bytes, pages: 8, diagnostics: [], exportDiagnostics: [
        { severity: 'warning', code: 'empty-unit', message: 'No content in Topic', page: null, source: null },
      ],
    }));
    const items = [{ title: 'Topic', children: [{ title: 'One', doc: 0, range: { start: 5 } }] }];
    const start = { pageIndexOffset: 4 };
    const file = await publishCourse({ publish, chapters, config: {}, resources: [], start,
      options: { version, layout: 'fixed', metadata, items, passingScore: 60, onWarning } });
    expect(file.bytes).toBe(bytes);
    expect(publish).toHaveBeenCalledWith(expect.objectContaining({
      format: 'scorm', source: expect.objectContaining({ start }),
      scorm: { version, layout: 'fixed', items, passingScore: 60 },
    }), expect.anything());
    expect(onWarning).toHaveBeenCalledWith({ kind: 'unsupported', detail: 'No content in Topic' });
  });

  it('passes cancellation through without invoking a writer or changing the report', async () => {
    const publish = vi.fn();
    const controller = new AbortController();
    controller.abort();
    await expect(publishEpub({ publish, chapters, config: {}, resources: [], options: { ...options, signal: controller.signal } }))
      .rejects.toMatchObject({ name: 'AbortError' });
    expect(publish).not.toHaveBeenCalled();
  });
});
