import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { CustomFontFamily, PostextConfig, VDTDocument } from 'postext';
import type { ProjectRecord } from '../storage/projects.js';

// The compiler's core as it runs in its worker (#1526), its stores and
// its layout stubbed: what it reads, what it leaves alone.

const record = vi.hoisted(() => ({ current: null as unknown }));
const layouts = vi.hoisted(() => ({ get: vi.fn(async () => ({})), put: vi.fn(async () => undefined) }));
vi.mock('../storage/projects.js', async (original) => ({ ...(await original<object>()), getProject: vi.fn(async () => record.current) }));
vi.mock('../storage/layouts.js', async (original) => ({ ...(await original<object>()), getChapterLayouts: layouts.get, putChapterLayouts: layouts.put }));
vi.mock('../storage/blobStore.js', async (original) => ({ ...(await original<object>()), getBlob: vi.fn(async () => null) }));
vi.mock('../epub/inputs.js', async (original) => ({ ...(await original<object>()), collectEpubFonts: vi.fn(async () => ({ fonts: [], withheld: [], stoodIn: [] })) }));
const doc = { pages: [{}, {}], config: { page: { dpi: 96 } } } as unknown as VDTDocument;
vi.mock('../book/paginate.js', () => ({ paginateBook: vi.fn(async ({ onChapter }: { onChapter: (d: number, t: number) => void }) => { onChapter(1, 1); return { plan: {} }; }) }));
vi.mock('../book/printChain.js', () => ({ layOutBookPrint: vi.fn(async ({ onChapter }: { onChapter: (d: number, t: number) => void }) => { onChapter(1, 1); return [doc]; }) }));
vi.mock('postext', async (original) => ({
  ...(await original<object>()),
  renderHtmlBook: vi.fn((_docs: unknown, o: { title: string; lang: string }) => `<title>${o.title}</title><html lang="${o.lang}">`),
  renderHtmlBookVersions: vi.fn((versions: { name: string; label: string }[]) => versions.map((v) => `${v.name}=${v.label}`).join('|')),
}));

const { compileBook, compiledBaseName } = await import('./compileBook.js');
const { compiledEdition } = await import('./edition.js');
const { customFontsSignature, setCustomFonts } = await import('../controls/fonts/fontLoader.js');

const family = (name: string): CustomFontFamily => ({ name, variants: [{ weight: 400, style: 'normal', fileId: `${name}.ttf`, format: 'ttf' }] });
const chapter = (id: string, markdown: string) => ({ id, title: id, markdown });

function book(): ProjectRecord {
  return {
    version: 1,
    id: 'p1',
    name: 'Mi libro',
    locale: 'es',
    config: { locale: 'es', customFonts: [family('Licensed Serif')] } as PostextConfig,
    chapters: [chapter('es-1', '# Uno')],
    resources: [],
    editions: { en: { config: { locale: 'en', customFonts: [family('Licensed Serif')] } as PostextConfig, chapters: [chapter('en-1', '# One')], resources: [] } },
    editionTitles: { es: { name: 'Mi libro' }, en: { name: 'My book' } },
    createdAt: 0,
    updatedAt: 0,
  } as unknown as ProjectRecord;
}

const host = () => {
  const service = { build: vi.fn(), dispose: vi.fn() };
  const phases: string[] = [];
  return {
    service,
    phases,
    host: {
      onProgress: (p: { phase: string }) => { phases.push(p.phase); },
      rasterizeSvg: async () => null,
      layoutService: () => service as never,
    },
  };
};

beforeEach(() => {
  record.current = book();
  layouts.get.mockClear();
  layouts.put.mockClear();
});

describe('compiledBaseName', () => {
  it('takes the title, letters and digits of any script kept', () => {
    expect(compiledBaseName('El ingenioso hidalgo')).toBe('El-ingenioso-hidalgo');
    expect(compiledBaseName('紅樓夢 第一回')).toBe('紅樓夢-第一回');
    expect(compiledBaseName('  «Cuentos»: 2.ª edición ')).toBe('Cuentos-2-ª-edición');
    expect(compiledBaseName('***')).toBe('book');
  });
});

describe('compiledEdition', () => {
  it('takes the edition asked for, with its own title', () => {
    const edition = compiledEdition(book(), 'EN', 'fr');
    expect(edition?.locale).toBe('EN');
    expect(edition?.content.chapters[0]!.id).toBe('en-1');
    expect(edition?.name).toBe('My book');
  });

  it('takes the edition the book opens with when none is asked for', () => {
    const edition = compiledEdition(book(), undefined, 'fr');
    expect(edition?.locale).toBe('es');
    expect(edition?.content.chapters[0]!.id).toBe('es-1');
  });

  it('refuses a language the book has no edition in, and keeps a title the reader gave the book', () => {
    expect(compiledEdition(book(), 'de', 'fr')).toBeNull();
    expect(compiledEdition({ ...book(), titleEdited: true, name: 'Renamed' } as ProjectRecord, 'en', 'fr')?.name).toBe('Renamed');
  });

  it('reads a book that names no language as the interface language', () => {
    const plain = { ...book(), locale: undefined, editions: undefined, config: {} as PostextConfig } as ProjectRecord;
    expect(compiledEdition(plain, undefined, 'fr')?.locale).toBe('fr');
    expect(compiledEdition(plain, 'fr', 'fr')?.content.chapters[0]!.id).toBe('es-1');
  });
});

describe('compileBook (#1526)', () => {
  it('prints the selected edition from its sources once, without a second layout for the writer', async () => {
    const { host: h, phases, service } = host();
    const printPdf = vi.fn(async () => ({
      bytes: new Uint8Array([37, 80, 68, 70]), pages: 8, diagnostics: [], exportDiagnostics: [
        { code: 'missingImage', severity: 'warning', message: 'No picture', details: { fileId: 'map' }, page: 2 },
      ],
    }));
    Object.assign(service, { printPdf });
    const output = await compileBook({
      projectId: 'p1', format: 'pdf', locale: 'en', uiLocale: 'fr', epubLayout: 'fixed', profileBaseUrl: '',
    }, h);
    expect(printPdf).toHaveBeenCalledOnce();
    expect(printPdf).toHaveBeenCalledWith(expect.objectContaining({
      source: expect.objectContaining({ chapters: [{ id: 'en-1', title: 'en-1', markdown: '# One' }] }),
      config: expect.objectContaining({ locale: 'en' }),
    }), expect.anything());
    expect(service.build).not.toHaveBeenCalled();
    expect(layouts.get).not.toHaveBeenCalled();
    expect(output.pages).toBe(8);
    expect(output.mime).toBe('application/pdf');
    expect(output.fontChecks).toEqual([{ kind: 'missingImage', fileId: 'map', pageIndex: 2 }]);
    expect(output.warnings[0]).toContain('picture map');
    expect(phases).toContain('documents');
    expect(service.dispose).toHaveBeenCalledOnce();
  });

  it.each(['fixed', 'reflowable'] as const)('publishes the %s EPUB in one layout', async epubLayout => {
    const { host: h, service } = host();
    const publish = vi.fn(async () => ({
      bytes: new Uint8Array([80, 75]), pages: 18, diagnostics: [], exportDiagnostics: [],
      epubReport: { totalBytes: 2 },
    }));
    Object.assign(service, { publish });
    const output = await compileBook({
      projectId: 'p1', format: 'epub', locale: 'en', uiLocale: 'fr', epubLayout, profileBaseUrl: '',
    }, h);
    expect(publish).toHaveBeenCalledOnce();
    expect(publish).toHaveBeenCalledWith(expect.objectContaining({
      format: epubLayout === 'fixed' ? 'epub-fixed' : 'epub',
      source: expect.objectContaining({ chapters: [{ id: 'en-1', title: 'en-1', markdown: '# One' }] }),
    }), expect.objectContaining({ provideCover: expect.any(Function) }));
    expect(service.build).not.toHaveBeenCalled();
    expect(layouts.get).not.toHaveBeenCalled();
    expect(output.pages).toBe(18);
    expect(output.mime).toBe('application/epub+zip');
    expect(service.dispose).toHaveBeenCalledOnce();
  });

  it('passes a native publishing error back to the Books panel unchanged', async () => {
    const { host: h, service } = host();
    const error = new Error('incompatible PDF targets');
    Object.assign(service, { printPdf: async () => { throw error; } });
    await expect(compileBook({
      projectId: 'p1', format: 'pdf', uiLocale: 'fr', epubLayout: 'fixed', profileBaseUrl: '',
    }, h)).rejects.toBe(error);
    expect(service.build).not.toHaveBeenCalled();
    expect(service.dispose).toHaveBeenCalledOnce();
  });

  it('lays the edition out with its own fonts, in its realm, and writes the HTML page', async () => {
    setCustomFonts([family('Open Book Face')], { newBook: true });
    const { host: h, service, phases } = host();
    const out = await compileBook({ projectId: 'p1', format: 'html', locale: 'en', uiLocale: 'fr', epubLayout: 'fixed', profileBaseUrl: 'https://example.test/icc/' }, h);
    expect(new TextDecoder().decode(out.bytes)).toBe('<title>My book</title><html lang="en">');
    expect(out).toMatchObject({ fileName: 'My-book.html', locale: 'en', pages: 2, warnings: [] });
    // The registry of the realm it runs in (the compile worker's) is the
    // compiled book's: the page's is never set (see compileClient.test).
    expect(customFontsSignature()).toBe(customFontsSignature([family('Licensed Serif')]));
    expect(phases).toEqual(['paginate', 'layout', 'inputs', 'documents']);
    expect(service.dispose).toHaveBeenCalledOnce();
  });

  it('reads the stored layouts of the edition and never writes them', async () => {
    const { host: h } = host();
    await compileBook({ projectId: 'p1', format: 'html', uiLocale: 'fr', epubLayout: 'fixed', profileBaseUrl: 'https://example.test/icc/' }, h);
    expect(layouts.get).toHaveBeenCalledWith(['es-1']);
    expect(layouts.put).not.toHaveBeenCalled();
  });

  it.each([false, true])('publishes the HTML reader from source with all versions set to %s', async htmlVersions => {
    const { host: h, service } = host();
    const conditions = {
      axes: { audience: { values: ['student', 'teacher'] } },
      variants: { student: { audience: 'student' }, teacher: { audience: 'teacher' } }, active: 'teacher',
    };
    record.current = { ...book(), editions: undefined, config: { locale: 'es', conditions } };
    const publish = vi.fn(async () => ({
      bytes: new Uint8Array([60, 33]), pages: 18, diagnostics: [],
      exportDiagnostics: [{ code: 'missing-image', message: 'A picture is missing.' }],
    }));
    Object.assign(service, { publish });
    const output = await compileBook({
      projectId: 'p1', format: 'html', uiLocale: 'es', epubLayout: 'fixed', profileBaseUrl: '', htmlVersions,
    }, h);
    expect(publish).toHaveBeenCalledOnce();
    expect(publish).toHaveBeenCalledWith(expect.objectContaining({
      format: 'html',
      metadata: { title: 'Mi libro', language: 'es' },
      source: expect.objectContaining({ chapters: [expect.objectContaining({ markdown: '# Uno' })] }),
      config: expect.objectContaining({ conditions: expect.objectContaining({ active: 'teacher', output: 'html' }) }),
      ...(htmlVersions ? { versions: ['teacher', 'student'] } : {}),
    }), expect.anything());
    if (!htmlVersions) expect(publish.mock.calls[0]?.at(0)).not.toHaveProperty('versions');
    expect(output).toMatchObject({
      bytes: new Uint8Array([60, 33]), pages: 18, fileName: 'Mi-libro.html', warnings: ['A picture is missing.'],
    });
    expect(service.build).not.toHaveBeenCalled();
    expect(layouts.get).not.toHaveBeenCalled();
    expect(service.dispose).toHaveBeenCalledOnce();
  });

  it('reports an HTML writer error without building a replacement', async () => {
    const { host: h, service } = host();
    Object.assign(service, { publish: async () => { throw new Error('Empty HTML version'); } });
    await expect(compileBook({
      projectId: 'p1', format: 'html', uiLocale: 'es', epubLayout: 'fixed', profileBaseUrl: '',
    }, h)).rejects.toThrow('Empty HTML version');
    expect(service.build).not.toHaveBeenCalled();
    expect(service.dispose).toHaveBeenCalledOnce();
  });

  it('lays every variant out on its own for an HTML page with every version (#1986)', async () => {
    const { layOutBookPrint } = await import('../book/printChain.js');
    const { paginateBook } = await import('../book/paginate.js');
    const conditions = { axes: { audience: { values: ['student', 'teacher'], labels: { teacher: "Teacher's edition" } } }, variants: { student: { audience: 'student' }, teacher: { audience: 'teacher' } }, active: 'teacher' };
    record.current = { ...book(), editions: undefined, config: { locale: 'es', conditions } };
    vi.mocked(layOutBookPrint).mockClear();
    vi.mocked(paginateBook).mockClear();
    const { host: h } = host();
    const out = await compileBook({ projectId: 'p1', format: 'html', uiLocale: 'es', epubLayout: 'fixed', profileBaseUrl: '', htmlVersions: true }, h);
    // The version the book is set to first, then the others.
    expect(new TextDecoder().decode(out.bytes)).toBe("teacher=Teacher's edition|student=student");
    const actives = vi.mocked(layOutBookPrint).mock.calls.map(([a]) => (a.config.conditions as { active?: string; output?: string }));
    expect(actives).toEqual([expect.objectContaining({ active: 'teacher', output: 'html' }), expect.objectContaining({ active: 'student', output: 'html' })]);
    // The stored records are the version on screen's: not read as another's.
    expect(vi.mocked(paginateBook).mock.calls.every(([a]) => Object.keys(a.layouts ?? {}).length === 0)).toBe(true);
    // Without variants, one version as before.
    record.current = book();
    const plain = await compileBook({ projectId: 'p1', format: 'html', uiLocale: 'fr', epubLayout: 'fixed', profileBaseUrl: '', htmlVersions: true }, h);
    expect(new TextDecoder().decode(plain.bytes)).toContain('<title>');
  });

  it('says what the engine the page sent did not lay out, of every version (#2805)', async () => {
    const { layOutBookPrint } = await import('../book/printChain.js');
    const { noteEngineFallback } = await import('../worker/engineFallback.js');
    const { adoptLayoutEngine } = await import('../worker/layoutEngine.js');
    const request = { projectId: 'p1', uiLocale: 'es', epubLayout: 'fixed' as const, profileBaseUrl: '' };
    const { host: h } = host();
    expect(await compileBook({ ...request, format: 'html' }, h)).not.toHaveProperty('engineFallbacks');
    const out = await compileBook({ ...request, format: 'html', engine: { engine: 'typescript', reason: 'HTTP 404' } }, h);
    const { packagedLayoutId } = await import('postext/worker');
    if (packagedLayoutId) {
      // A stale page asking for a reference build cannot switch the installed worker.
      const { layoutEngine } = await import('../worker/layoutEngine.js');
      expect(layoutEngine()).toMatchObject({ engine: 'native', id: packagedLayoutId });
      expect(out).not.toHaveProperty('engineFallbacks');
    } else {
      expect(out.engineFallbacks).toEqual([{ part: 'session', reason: 'HTTP 404' }]);
    }
    // The first version falls back, the second does not.
    const conditions = { axes: { audience: { values: ['student', 'teacher'] } }, variants: { student: { audience: 'student' }, teacher: { audience: 'teacher' } }, active: 'teacher' };
    record.current = { ...book(), editions: undefined, config: { locale: 'es', conditions } };
    vi.mocked(layOutBookPrint)
      .mockImplementationOnce(async () => { noteEngineFallback('compile', '# Uno', 'a jump'); return [doc]; })
      .mockImplementationOnce(async () => { noteEngineFallback('compile', '# Uno', undefined); return [doc]; });
    const both = await compileBook({ ...request, format: 'html', htmlVersions: true, engine: { engine: 'native', id: 'x' } }, h);
    expect(both.engineFallbacks).toMatchObject([{ part: 'chapter', chapterId: 'es-1', reason: 'a jump' }]);
    adoptLayoutEngine();
  });

  it('fails on a book that is gone or an edition it lacks, its layout service ended', async () => {
    const { host: h, service } = host();
    await expect(compileBook({ projectId: 'p1', format: 'pdf', locale: 'de', uiLocale: 'fr', epubLayout: 'fixed', profileBaseUrl: '' }, h)).rejects.toThrow(/no edition in "de"/);
    record.current = null;
    await expect(compileBook({ projectId: 'p1', format: 'pdf', uiLocale: 'fr', epubLayout: 'fixed', profileBaseUrl: '' }, h)).rejects.toThrow(/not found/);
    expect(service.dispose).not.toHaveBeenCalled();
  });
});
