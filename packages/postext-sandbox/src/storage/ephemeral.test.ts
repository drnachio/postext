import { describe, expect, it } from 'vitest';
import { createEphemeralMemory, ephemeralMemory, ephemeralOwnerOf, forgetEphemeral, forgetIn, generateEphemeralId, isEphemeralId } from './ephemeral.js';
import { projectFileId, projectFontFileId } from './projectFiles.js';
import { deleteProject, getProject, putProject, updateProject, type ProjectRecord } from './projects.js';
import { getBlob, putBlobAt, putBlobsAt } from './blobStore.js';
import { getFontFile, putFontFile } from './fontStorage.js';
import { getChapterLayouts, putChapterLayouts } from './layouts.js';
import { PROJECT_RECORD_VERSION } from './projectMigration.js';
import type { ChapterLayout } from '../book/types.js';

// A book opened from a server to read or proofread is kept in this tab's
// memory: its ids say so, and the storage modules keep what bears them
// out of IndexedDB (none in these tests: they would reject).

const record = (id: string, chapterId: string): ProjectRecord => ({
  version: PROJECT_RECORD_VERSION,
  id,
  name: 'Neuro',
  chapters: [{ id: chapterId, title: 'One', markdown: '# x', createdAt: 0, updatedAt: 0 }],
  activeChapterId: chapterId,
  config: {},
  resources: [],
  createdAt: 1,
  updatedAt: 1,
});

const layout = (chapterId: string): ChapterLayout => ({ chapterId } as unknown as ChapterLayout);

describe('ephemeral ids', () => {
  it('mark a book, its chapters and its files, and nothing else', () => {
    const id = generateEphemeralId();
    expect(isEphemeralId(id)).toBe(true);
    expect(isEphemeralId(generateEphemeralId('chapter'))).toBe(true);
    expect(isEphemeralId('3f2a-uuid')).toBe(false);
    expect(isEphemeralId(null)).toBe(false);
    expect(ephemeralOwnerOf(projectFileId(id, 'images/a.png'))).toBe(id);
    expect(ephemeralOwnerOf(projectFontFileId(id, 'Body.woff2'))).toBe(id);
    expect(ephemeralOwnerOf(projectFileId('3f2a', 'ephemeral-a.png'))).toBeNull();
    expect(ephemeralOwnerOf('preset:guide:a.png')).toBeNull();
  });
});

describe('the memory of ephemeral books', () => {
  it('keeps the record, files and layouts of each book, and forgets one book or all', () => {
    const memory = createEphemeralMemory();
    const [a, b] = [generateEphemeralId(), generateEphemeralId()];
    memory.projects.set(a, record(a, 'ephemeral-chapter-a'));
    memory.projects.set(b, record(b, 'ephemeral-chapter-b'));
    memory.blobs.set(projectFileId(a, 'x.png'), { fileId: projectFileId(a, 'x.png'), contentType: 'image/png', bytes: new ArrayBuffer(1) });
    memory.blobs.set(projectFileId(b, 'x.png'), { fileId: projectFileId(b, 'x.png'), contentType: 'image/png', bytes: new ArrayBuffer(1) });
    memory.fonts.set(projectFontFileId(a, 'f.ttf'), { fileId: projectFontFileId(a, 'f.ttf'), fileName: 'f.ttf', format: 'ttf', buffer: new ArrayBuffer(1) });
    memory.layouts.set('ephemeral-chapter-a', layout('ephemeral-chapter-a'));
    memory.layouts.set('ephemeral-chapter-b', layout('ephemeral-chapter-b'));
    forgetIn(memory, a);
    expect([...memory.projects.keys()]).toEqual([b]);
    expect([...memory.blobs.keys()]).toEqual([projectFileId(b, 'x.png')]);
    expect(memory.fonts.size).toBe(0);
    expect([...memory.layouts.keys()]).toEqual(['ephemeral-chapter-b']);
    forgetIn(memory);
    expect(memory.projects.size + memory.blobs.size + memory.layouts.size).toBe(0);
  });

  it('serves the storage modules for an ephemeral book, without IndexedDB', async () => {
    const id = generateEphemeralId();
    const chapterId = generateEphemeralId('chapter');
    await putProject(record(id, chapterId));
    expect((await getProject(id))?.name).toBe('Neuro');
    expect((await updateProject(id, { name: 'Otro' }))?.name).toBe('Otro');
    expect((await getProject(id))?.name).toBe('Otro');

    const fileId = projectFileId(id, 'a.png');
    await putBlobAt(fileId, new ArrayBuffer(2), 'image/png');
    await putBlobsAt([{ fileId: projectFileId(id, 'b.png'), contentType: 'image/png', bytes: new ArrayBuffer(3) }]);
    expect((await getBlob(fileId))?.bytes.byteLength).toBe(2);
    await putFontFile({ fileId: projectFontFileId(id, 'f.ttf'), fileName: 'f.ttf', format: 'ttf', buffer: new ArrayBuffer(4) });
    expect((await getFontFile(projectFontFileId(id, 'f.ttf')))?.fileName).toBe('f.ttf');
    await putChapterLayouts([layout(chapterId)]);
    expect(Object.keys(await getChapterLayouts([chapterId]))).toEqual([chapterId]);

    forgetEphemeral(id);
    expect(await getProject(id)).toBeNull();
    expect(await getBlob(fileId)).toBeNull();
    expect(await getBlob(projectFileId(id, 'b.png'))).toBeNull();
    expect(await getFontFile(projectFontFileId(id, 'f.ttf'))).toBeNull();
    expect(await getChapterLayouts([chapterId])).toEqual({});
    await putProject(record(id, chapterId));
    await deleteProject(id);
    expect(ephemeralMemory.projects.has(id)).toBe(false);
  });
});
