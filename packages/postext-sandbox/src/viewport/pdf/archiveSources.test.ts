// What a PDF/A-3 or 4f copy attaches (#1962): nothing unless asked, the
// chapters named as the bundle names them, the config without defaults.

import { describe, expect, it } from 'vitest';
import type { PostextConfig, Resource } from 'postext';
import { pdfArchiveSources } from './archiveSources.js';

const chapters = [
  { id: 'a', title: 'Introducción', markdown: '# Intro' },
  { id: 'b', title: 'Second part', markdown: '# Two' },
];
const table = { id: 'prices', kind: 'table' } as unknown as Resource;

describe('pdfArchiveSources', () => {
  it('hands nothing over when the config attaches nothing', () => {
    expect(pdfArchiveSources(chapters, {}, [table])).toBeUndefined();
  });
  it('names each chapter by its place and title, and keeps the config as written', () => {
    const config: PostextConfig = { pdfGeneration: { conformance: ['pdfa-3u'], archive: { attach: ['source', 'config', 'data'] }, outlines: true } };
    const sources = pdfArchiveSources(chapters, config, [table])!;
    expect(sources.markdown).toEqual([
      { name: '01-introduccion.md', text: '# Intro' },
      { name: '02-second-part.md', text: '# Two' },
    ]);
    expect((sources.config as PostextConfig).pdfGeneration).toEqual({ conformance: ['pdfa-3u'], archive: { attach: ['source', 'config', 'data'] } });
    expect(sources.resources).toEqual([table]);
  });
  it('attaches only the chapter a chapter PDF holds, under its place in the book', () => {
    const config: PostextConfig = { pdfGeneration: { archive: { attach: ['source'] } } };
    expect(pdfArchiveSources(chapters, config, [], 'b')).toEqual({ markdown: [{ name: '02-second-part.md', text: '# Two' }] });
  });
});
