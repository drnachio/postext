import { afterEach, describe, expect, it } from 'vitest';
import type { Resource } from 'postext';
import { zipBundle } from 'postext/bundle';
import { sandboxReducer, type SandboxAction, type SandboxState } from '../context/SandboxContext.js';
import { describeStep } from '../history/historyKeys.js';
import { createSandboxHistory, setActiveHistory } from '../history/sandboxHistory.js';
import { DEFAULT_LABELS } from '../types/defaultLabels.js';
import { chapter, state as baseState } from '../webmcp/tools/testHarness.js';
import {
  anchorIdsIn,
  changedLineCount,
  chapterUpdatePlan,
  proposeTargets,
  resourceRefsIn,
  summarizeUpdate,
  titleKey,
  unchangedResources,
  writeChapterUpdate,
  type ChapterUpdateSource,
} from './chapterUpdate.js';
import { readChapterUpdate } from './readUpdate.js';

// Chapters of a composed book replaced from a newer file of it: a
// `.postext` bundle (from the tool that keeps the manuscript) or a Markdown file, the design left alone.

const figure = (id: string, fileId: string, caption = 'A skull.'): Resource => ({
  id, typeId: 'figure', kind: 'bitmap', caption, createdAt: 1, updatedAt: 1,
  bitmap: { fileId, format: 'png', width: 40, height: 20 },
} as unknown as Resource);

const BOOK_CHAPTERS = [
  chapter('front', 'Portadilla', '---\ntitle: "Prueba"\n---\n'),
  chapter('c1', 'Capítulo 1', '# Capítulo 1\n\nEl cráneo crece (:ref{id="fig-1-1"}).\n'),
  chapter('c2', 'Capítulo 2', '# Capítulo 2\n\nTexto del capítulo 2.\n\n::resource{id="fig-2-1"}\n'),
  chapter('c3', 'Capítulo 3', '# Capítulo 3\n\nTexto del capítulo 3.\n'),
];

const book = () => ({
  chapters: BOOK_CHAPTERS,
  activeChapterId: 'c1',
  markdown: BOOK_CHAPTERS[1]!.markdown,
  resources: [figure('fig-1-1', 'old-1'), figure('fig-2-1', 'old-2')],
});

const bundle = (chapters: { title: string; markdown: string }[], resources: Resource[] = [], blobs: ChapterUpdateSource['blobs'] = []): ChapterUpdateSource =>
  ({ name: 'obra.postext', kind: 'bundle', chapters, resources, blobs });

const bytes = (...b: number[]) => new Uint8Array(b).buffer as ArrayBuffer;

describe('pairing incoming chapters with the book\'s', () => {
  it('compares titles without case, accents or extra spaces', () => {
    expect(titleKey('  CAPITULO   1 ')).toBe(titleKey('Capítulo 1'));
  });

  it('proposes the chapter with the same title, else the one at the same position among chapters, else the end', () => {
    const source = bundle([
      { title: 'capitulo 2', markdown: '# Capítulo 2\n\nNuevo.\n' },
      { title: 'Otro título', markdown: '# Otro título\n\nNuevo.\n' },
      { title: 'Apéndice', markdown: '# Apéndice\n' },
      { title: 'Más', markdown: '# Más\n' },
      { title: 'Y más', markdown: '# Y más\n' },
    ]);
    // Row 2 is the 2nd chapter of the file: the book's 2nd (c2) is taken
    // by title, so it goes to the end; row 3 the 3rd chapter, c3.
    expect(proposeTargets(source, book())).toEqual([
      { kind: 'chapter', id: 'c2' },
      { kind: 'append' },
      { kind: 'chapter', id: 'c3' },
      { kind: 'append' },
      { kind: 'append' },
    ]);
  });

  it('counts front matter apart from chapters', () => {
    const source = bundle([
      { title: 'Cubierta', markdown: '---\ntitle: "Prueba"\n---\n' },
      { title: 'Uno', markdown: '# Uno\n' },
    ]);
    expect(proposeTargets(source, book())).toEqual([{ kind: 'chapter', id: 'front' }, { kind: 'chapter', id: 'c1' }]);
  });

  it('puts a Markdown file in place of the chapter on screen', () => {
    const md: ChapterUpdateSource = { name: 'c.md', kind: 'markdown', chapters: [{ title: 'Capítulo 3', markdown: '# Capítulo 3\n' }], resources: [], blobs: [] };
    expect(proposeTargets(md, book())).toEqual([{ kind: 'chapter', id: 'c1' }]);
  });
});

describe('what an update would change', () => {
  it('reads the resources a text names, and the anchors it sets', () => {
    const md = '# T {#intro}\n\nVer :ref{id="fig-1"} y :ref{#intro}.\n\n::resource{id="tab-1"}\n\n`:ref{id="code"}`\n';
    const refs = resourceRefsIn(md);
    expect([...refs.blocks]).toEqual(['tab-1']);
    expect([...refs.refs].sort()).toEqual(['fig-1', 'intro']);
    expect([...anchorIdsIn(md)]).toEqual(['intro']);
  });

  it('counts the lines that differ, about', () => {
    expect(changedLineCount('a\nb\nc', 'a\nb\nc')).toBe(0);
    expect(changedLineCount('a\nb\nc', 'a\nB\nc\nd')).toBe(2);
  });

  it('sums up text, new and replaced resources, and warns of missing and no longer used ones', () => {
    const source = bundle([
      { title: 'Capítulo 2', markdown: '# Capítulo 2\n\nTexto nuevo.\n\n::resource{id="fig-2-2"}\n\nVer :ref{id="fig-9"} y :ref{id="fig-1-1"}.\n' },
      { title: 'Capítulo 3', markdown: BOOK_CHAPTERS[3]!.markdown },
    ], [figure('fig-2-2', 'new-2'), figure('fig-1-1', 'new-1'), figure('fig-7', 'new-7')]);
    const targets = proposeTargets(source, book());
    const [two, three] = summarizeUpdate(source, targets, book(), new Set(['fig-1-1']));
    expect(two).toMatchObject({
      textChanged: true,
      added: ['fig-2-2'],
      replaced: [],
      unchanged: ['fig-1-1'],
      missing: ['fig-9'],
      unused: ['fig-2-1'],
      duplicate: false,
    });
    expect(two!.changedLines).toBeGreaterThan(0);
    expect(three).toMatchObject({ textChanged: false, changedLines: 0, added: [] });
  });

  it('leaves out a second row replacing the same chapter, and a skipped one', () => {
    const source = bundle([{ title: 'Capítulo 3', markdown: '# A\n' }, { title: 'B', markdown: '# B\n' }, { title: 'C', markdown: '# C\n' }]);
    const targets = [{ kind: 'chapter', id: 'c3' }, { kind: 'chapter', id: 'c3' }, { kind: 'skip' }] as const;
    const rows = summarizeUpdate(source, targets, book());
    expect(rows.map((r) => r.duplicate)).toEqual([false, true, false]);
    const plan = chapterUpdatePlan(source, targets, book());
    expect([...plan.texts]).toEqual([['c3', '# A\n']]);
    expect(plan.appended).toEqual([]);
  });

  it('writes only the resources the chosen chapters name, with their pictures', () => {
    const source = bundle(
      [{ title: 'Capítulo 1', markdown: '# Capítulo 1\n\n:ref{id="fig-1-1"}\n' }, { title: 'Capítulo 2', markdown: '# Capítulo 2\n\n::resource{id="fig-2-1"}\n' }],
      [figure('fig-1-1', 'new-1', 'New caption'), figure('fig-2-1', 'new-2')],
      [{ fileId: 'new-1', bytes: bytes(1), mime: 'image/png' }, { fileId: 'new-2', bytes: bytes(2), mime: 'image/png' }],
    );
    const plan = chapterUpdatePlan(source, [{ kind: 'chapter', id: 'c1' }, { kind: 'skip' }], book());
    expect(plan.resources.map((r) => r.id)).toEqual(['fig-1-1']);
    expect(plan.blobs.map((b) => b.fileId)).toEqual(['new-1']);
  });

  it('tells a resource the book has as it is from a changed one, pictures compared byte for byte', async () => {
    const source = bundle([], [figure('fig-1-1', 'new-1'), figure('fig-2-1', 'new-2'), figure('fig-3', 'new-3')], [
      { fileId: 'new-1', bytes: bytes(1, 2, 3), mime: 'image/png' },
      { fileId: 'new-2', bytes: bytes(9), mime: 'image/png' },
      { fileId: 'new-3', bytes: bytes(3), mime: 'image/png' },
    ]);
    const stored: Record<string, ArrayBuffer> = { 'old-1': bytes(1, 2, 3), 'old-2': bytes(8) };
    const same = await unchangedResources(source, book(), async (id) => stored[id] ?? null);
    expect([...same]).toEqual(['fig-1-1']);
  });
});

describe('applying an update', () => {
  afterEach(() => setActiveHistory(null));

  function setup() {
    let current: SandboxState = { ...baseState(), resources: [figure('fig-b', 'old-b')] };
    const reduce = (action: SandboxAction) => { current = sandboxReducer(current, action); };
    // The saved editor states of the chapters, kept as the Sandbox keeps
    // them, so their steps can be taken back.
    const saved = new Map();
    const history = createSandboxHistory({ dispatch: reduce, getState: () => current, editorStates: () => saved });
    setActiveHistory(history);
    return { history, get: () => current };
  }

  it('replaces the texts and resources as one step of the history, keeping chapter ids; new chapters and resources stay', () => {
    const env = setup();
    const before = env.get().chapters.map((c) => c.markdown);
    const source = bundle(
      [
        { title: 'Opening', markdown: '# Opening\n\nNew text.\n' },
        { title: 'Second', markdown: '# Second\n\n::resource{id="fig-b"}\n\n::resource{id="fig-new"}\n' },
        { title: 'Third', markdown: '# Third\n' },
      ],
      [figure('fig-b', 'up-b', 'Changed'), figure('fig-new', 'up-new')],
    );
    const s = env.get();
    const plan = chapterUpdatePlan(source, proposeTargets(source, s), s);
    let n = 0;
    const written = writeChapterUpdate(env.history.dispatch, env.history, s, plan, () => `new-${++n}`, 5);
    expect(written).toMatchObject({ chapters: ['b', 'a'], appended: ['new-1'], resources: ['fig-b', 'fig-new'] });
    const after = env.get();
    expect(after.chapters.map((c) => c.id)).toEqual(['a', 'b', 'new-1']);
    expect(after.chapters.map((c) => c.title)).toEqual(['Opening', 'Second', 'Third']);
    expect(after.markdown).toBe('# Opening\n\nNew text.\n');
    expect(after.resources.find((r) => r.id === 'fig-b')!.caption).toBe('Changed');
    expect(after.config).toBe(s.config);

    const step = env.history.peek();
    expect(step).toEqual({ kind: 'group', source: 'update', chapterIds: ['b', 'a'], resourceIds: ['fig-b'] });
    expect(describeStep(step!, after, DEFAULT_LABELS)).toBe(DEFAULT_LABELS.historyStepChapterUpdate);
    env.history.undo();
    expect(env.get().chapters.slice(0, 2).map((c) => c.markdown)).toEqual(before);
    expect(env.get().resources.find((r) => r.id === 'fig-b')!.caption).toBe('A skull.');
    expect(env.history.canUndo()).toBe(false);
  });

  it('sets the base of every chapter a row goes to (the incoming text’s), the same text and new chapters included', () => {
    const env = setup();
    const s = env.get();
    const source = bundle([
      { title: 'Opening', markdown: '# Opening\n\nNew text.\n' },
      { title: 'Second', markdown: s.chapters[1]!.markdown },
      { title: 'Third', markdown: '# Third\n' },
      { title: 'Fourth', markdown: '# Fourth\n' },
    ]);
    const targets = [{ kind: 'chapter', id: 'a' }, { kind: 'chapter', id: 'b' }, { kind: 'append' }, { kind: 'skip' }] as const;
    const plan = chapterUpdatePlan(source, targets, s, new Set(), ['h-a', 'h-b', 'h-3', 'h-4']);
    expect([...plan.bases]).toEqual([['a', 'h-a'], ['b', 'h-b']]);
    writeChapterUpdate(env.history.dispatch, env.history, s, plan, () => 'new-1', 5);
    expect(env.get().chapters.map((c) => [c.id, c.baseHash])).toEqual([['a', 'h-a'], ['b', 'h-b'], ['new-1', 'h-3']]);
    // One text changed, but the step keeps the bases: Undo puts them back
    // with the text (the new chapter stays, with its own); Redo sets them.
    expect(env.history.peek()).toMatchObject({ kind: 'group', source: 'update', chapterIds: ['a'] });
    env.history.undo();
    expect(env.get().chapters.map((c) => c.baseHash)).toEqual([undefined, undefined, 'h-3']);
    expect(env.get().chapters[0]).not.toHaveProperty('baseHash');
    env.history.redo();
    expect(env.get().chapters.map((c) => c.baseHash)).toEqual(['h-a', 'h-b', 'h-3']);
  });
});

describe('reading the file', () => {
  const enc = (s: string) => new TextEncoder().encode(s);
  const locale = { locale: 'es', untitled: (n: number) => `Capítulo ${n}` };

  it('reads a Markdown file as one chapter titled by its heading', async () => {
    const read = await readChapterUpdate({ name: '03-capitulo-3.md', bytes: enc('# Capítulo 3\r\n\r\nTexto.\r\n') }, locale);
    expect(read).toMatchObject({ kind: 'markdown', chapters: [{ title: 'Capítulo 3', markdown: '# Capítulo 3\n\nTexto.\n' }], resources: [] });
  });

  it('reads the chapters and resources of a bundle, under file ids of their own, and leaves its design aside', async () => {
    const manifest = {
      version: 2, id: 'prueba', name: 'Prueba', locale: 'es',
      config: { bodyText: { fontSize: { value: 30, unit: 'pt' } } },
      chapters: [{ title: 'Capítulo 1', file: 'chapters/es/01-capitulo-1.md' }],
      resources: [{ id: 'fig-1-1', typeId: 'figure', caption: 'Cráneo.', kind: 'bitmap', file: 'resources/c1-1.png', width: 40, height: 20 }],
    };
    const zip = zipBundle({
      'preset.json': enc(JSON.stringify(manifest)),
      'chapters/es/01-capitulo-1.md': enc('# Capítulo 1\n\nVer :ref{id="fig-1-1"}.\n'),
      'resources/c1-1.png': new Uint8Array([0x89, 0x50, 0x4e, 0x47]),
    });
    const read = await readChapterUpdate({ name: 'obra.postext', bytes: zip }, locale);
    expect(read.kind).toBe('bundle');
    expect(read.chapters).toEqual([{ title: 'Capítulo 1', markdown: '# Capítulo 1\n\nVer :ref{id="fig-1-1"}.\n' }]);
    expect(read.resources.map((r) => r.id)).toEqual(['fig-1-1']);
    const fileId = (read.resources[0] as unknown as { bitmap: { fileId: string } }).bitmap.fileId;
    expect(fileId).toMatch(/^update:/);
    expect(read.blobs.map((b) => b.fileId)).toEqual([fileId]);
    expect(read).not.toHaveProperty('config');
  });

  it('throws on a zip that is no bundle', async () => {
    await expect(readChapterUpdate({ name: 'x.zip', bytes: zipBundle({ 'a.txt': enc('a') }) }, locale)).rejects.toThrow();
  });
});
