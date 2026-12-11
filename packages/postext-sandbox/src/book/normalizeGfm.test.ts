import { afterEach, describe, expect, it } from 'vitest';
import type { Resource } from 'postext';
import { sandboxReducer, type SandboxAction, type SandboxState } from '../context/SandboxContext.js';
import { DEFAULT_LABELS } from '../types/defaultLabels.js';
import { chapter, state as baseState } from '../webmcp/tools/testHarness.js';
import { describeStep } from '../history/historyKeys.js';
import { createSandboxHistory, setActiveHistory } from '../history/sandboxHistory.js';
import { chapterGfmNormalization, hasGfmToNormalize, writeGfmNormalization } from './normalizeGfm.js';

// #1950: "Normalise to Postext" rewrites a chapter's GitHub-flavoured
// Markdown in Postext syntax, with the resources it makes, as one step.

const MAP: Resource = {
  id: 'map', typeId: 'figure', kind: 'bitmap', createdAt: 0, updatedAt: 0,
  bitmap: { fileId: 'map.png', format: 'png', width: 400, height: 300 },
};

const GFM = [
  '# Notes',
  '',
  '| Town | People |',
  '|------|-------:|',
  '| Soria | 40 000 |',
  '',
  '![The valley](pictures/map.png "The valley at dawn")',
  '',
  'See the [atlas][a] and <https://example.org>.',
  '',
  '![Lost](nowhere.png)',
  '',
  '[a]: https://example.org/atlas',
  '',
].join('\n');

function setup() {
  const chapters = [chapter('a', 'Opening', '# Opening\n\nText.\n'), chapter('b', 'Notes', GFM)];
  let current: SandboxState = { ...baseState(), chapters, markdown: chapters[0]!.markdown, activeChapterId: 'a', resources: [MAP] };
  const reduce = (action: SandboxAction) => { current = sandboxReducer(current, action); };
  // The saved editor states of the chapters not in the editor: kept, as
  // the Sandbox keeps them, so their steps can be taken back.
  const saved = new Map();
  const history = createSandboxHistory({ dispatch: reduce, getState: () => current, editorStates: () => saved });
  setActiveHistory(history);
  return { history, dispatch: history.dispatch, get: () => current };
}

afterEach(() => setActiveHistory(null));

describe('Normalise to Postext (#1950)', () => {
  it('counts what a chapter would rewrite, and names the images it cannot find', () => {
    const n = chapterGfmNormalization(GFM, [MAP]);
    expect(hasGfmToNormalize(n)).toBe(true);
    expect(n).toMatchObject({ tables: 1, images: 1, links: 2, unresolved: ['nowhere.png'] });
    expect(n!.added.map((r) => r.id)).toEqual(['table-1', 'figure-1']);
    expect(hasGfmToNormalize(chapterGfmNormalization('# Plain\n\nNothing here.\n', [MAP]))).toBe(false);
  });

  it('writes the text and the new resources as one step, undone and redone together', () => {
    const env = setup();
    const n = chapterGfmNormalization(GFM, env.get().resources)!;
    const written = writeGfmNormalization(env.dispatch, env.history, { chapterId: 'b', activeChapterId: 'a', from: GFM, current: GFM }, n, 5);
    expect(written).toBe(true);
    const text = () => env.get().chapters.find((c) => c.id === 'b')!.markdown;
    expect(text()).toBe(n.markdown);
    expect(text()).toContain('::resource{id="table-1"}');
    expect(env.get().resources.map((r) => r.id)).toEqual(['map', 'table-1', 'figure-1']);

    const step = env.history.undo();
    expect(step).toEqual({ kind: 'group', source: 'gfm', chapterIds: ['b'], resourceIds: ['table-1', 'figure-1'] });
    expect(describeStep(step!, env.get(), DEFAULT_LABELS)).toBe('rewrite in Postext syntax');
    expect(text()).toBe(GFM);
    expect(env.get().resources.map((r) => r.id)).toEqual(['map']);

    env.history.redo();
    expect(text()).toBe(n.markdown);
    expect(env.get().resources.map((r) => r.id)).toEqual(['map', 'table-1', 'figure-1']);
  });

  it('writes nothing when the text changed since it was read', () => {
    const env = setup();
    const n = chapterGfmNormalization(GFM, env.get().resources)!;
    expect(writeGfmNormalization(env.dispatch, env.history, { chapterId: 'b', activeChapterId: 'a', from: GFM, current: `${GFM}More.\n` }, n)).toBe(false);
    expect(env.get().resources.map((r) => r.id)).toEqual(['map']);
    expect(env.history.canUndo()).toBe(false);
  });
});
