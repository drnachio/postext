import { describe, expect, it } from 'vitest';
import { sandboxReducer, type SandboxAction, type SandboxState } from '../context/SandboxContext.js';
import { describeStep } from '../history/historyKeys.js';
import { createSandboxHistory, setActiveHistory } from '../history/sandboxHistory.js';
import type { Suggestion } from '../server/client.js';
import { DEFAULT_LABELS } from '../types/defaultLabels.js';
import { chapter, state as baseState } from '../webmcp/tools/testHarness.js';
import { makeAnchor } from './anchors.js';
import { applyTextChanges } from '../book/textChanges.js';
import { movedAnchors, placeOf, planAcceptance, withMoved, writeReviewEdits, type ReviewBook } from './reviewActions.js';
import { guardTextWrites } from './textLock.js';

// Accepting a proofreader's suggestions: each found in its chapter, the
// changes of several chapters written as one step Undo takes back.

const ONE = '# Capítulo 1\n\nLa hidrocefalia severo del lactante.\n';
const TWO = '# Capítulo 2\n\nEl cuadro cede sin tratamiento.\n';
const FILES = { c1: 'chapters/01-capitulo-1.md', c2: 'chapters/02-capitulo-2.md' };

const CHAPTERS = () => [chapter('c1', 'Capítulo 1', ONE), chapter('c2', 'Capítulo 2', TWO)];
const book = (): ReviewBook => ({
  chapters: CHAPTERS(),
  activeChapterId: 'c1',
  markdown: ONE,
});

function suggestion(id: string, file: string, text: string, word: string, tipo: Suggestion['tipo'], nuevo = ''): Suggestion {
  const at = text.indexOf(word);
  return {
    id, capitulo: file, tituloCapitulo: null, revision: 1, ancla: makeAnchor(text, at, at + word.length), tipo, nuevo, comentario: '',
    estado: 'abierta', autor: { id: 'a', nombre: 'Ana' }, creada: '2026-11-25T10:00:00Z', decision: null,
  };
}

describe('placing and planning', () => {
  it('finds a suggestion\'s chapter and range, and says when it is lost', () => {
    const s = suggestion('s1', FILES.c2, TWO, 'sin', 'supresion');
    expect(placeOf(book(), FILES, s)).toEqual({ chapterId: 'c2', range: { start: TWO.indexOf('sin'), end: TWO.indexOf('sin') + 3 } });
    expect(placeOf(book(), FILES, { ...s, capitulo: 'chapters/09.md' })).toEqual({ chapterId: null, range: null });
  });

  it('plans each chapter\'s changes and leaves out what it cannot place', () => {
    const plan = planAcceptance(book(), FILES, [
      suggestion('s1', FILES.c1, ONE, 'severo', 'sustitucion', 'grave'),
      suggestion('s2', FILES.c2, TWO, ' sin tratamiento', 'supresion'),
      suggestion('s3', 'chapters/09.md', TWO, 'cede', 'sustitucion', 'remite'),
      { ...suggestion('s4', 'chapters/09.md', TWO, 'cede', 'comentario'), comentario: 'Ojo.' },
    ]);
    expect(plan.applied).toEqual(['s1', 's2', 's4']);
    expect(plan.skipped).toEqual([{ id: 's3', reason: 'chapter' }]);
    expect(plan.edits.map((e) => e.chapterId)).toEqual(['c1', 'c2']);
  });
});

describe('suggestions next to one accepted', () => {
  // `lactante` keeps `severo` in the text before it: accepting `severo`
  // changes its context, and only the anchor carried past it finds it.
  const a = suggestion('a', FILES.c1, ONE, 'severo', 'sustitucion', 'grave');
  const b = suggestion('b', FILES.c1, ONE, 'lactante', 'sustitucion', 'niño');
  const accepted = (): ReviewBook => {
    const text = applyTextChanges(ONE, planAcceptance(book(), FILES, [a]).edits[0]!.changes);
    return { chapters: CHAPTERS().map((c) => (c.id === 'c1' ? { ...c, markdown: text } : c)), activeChapterId: 'c1', markdown: text };
  };

  it('leaves the next one applicable once the first is accepted', () => {
    const after = accepted();
    expect(placeOf(after, FILES, b).range).toBeNull();
    const moved = movedAnchors(book(), FILES, planAcceptance(book(), FILES, [a]).edits, [b]);
    const [b2] = withMoved([b], moved);
    expect(placeOf(after, FILES, b2!).range).toEqual({ start: after.markdown.indexOf('lactante'), end: after.markdown.indexOf('lactante') + 8 });
    const second = planAcceptance(after, FILES, [b2!]);
    expect(second.applied).toEqual(['b']);
    expect(applyTextChanges(after.markdown, second.edits[0]!.changes)).toBe('# Capítulo 1\n\nLa hidrocefalia grave del niño.\n');
  });

  it('applies both when all are accepted at once', () => {
    const plan = planAcceptance(book(), FILES, [a, b]);
    expect(plan.applied).toEqual(['a', 'b']);
    expect(applyTextChanges(ONE, plan.edits[0]!.changes)).toBe('# Capítulo 1\n\nLa hidrocefalia grave del niño.\n');
  });

  it('leaves unanchored one whose text the accepted change touches', () => {
    const c = suggestion('c', FILES.c1, ONE, 'severo del', 'supresion');
    const d = suggestion('d', FILES.c2, TWO, 'cede', 'sustitucion', 'remite');
    expect(movedAnchors(book(), FILES, planAcceptance(book(), FILES, [a]).edits, [c, d])).toEqual({});
    expect(placeOf(accepted(), FILES, c).range).toBeNull();
  });
});

describe('writing the accepted changes', () => {
  it('is one step of the history, taken back at once', () => {
    let current: SandboxState = { ...baseState(), chapters: CHAPTERS(), activeChapterId: 'c1', markdown: ONE };
    const reduce = (action: SandboxAction) => {
      current = sandboxReducer(current, action);
    };
    const saved = new Map();
    const history = createSandboxHistory({ dispatch: reduce, getState: () => current, editorStates: () => saved });
    setActiveHistory(history);
    const plan = planAcceptance(current, FILES, [
      suggestion('s1', FILES.c1, ONE, 'severo', 'sustitucion', 'grave'),
      suggestion('s2', FILES.c2, TWO, ' sin tratamiento', 'supresion'),
    ]);
    writeReviewEdits(history.dispatch, history, plan.edits, current.activeChapterId);
    expect(current.markdown).toBe('# Capítulo 1\n\nLa hidrocefalia grave del lactante.\n');
    expect(current.chapters.find((c) => c.id === 'c2')!.markdown).toBe('# Capítulo 2\n\nEl cuadro cede.\n');
    const step = history.peek();
    expect(step).toMatchObject({ kind: 'group', source: 'review', chapterIds: ['c2', 'c1'] });
    expect(describeStep(step!, current, DEFAULT_LABELS)).toBe(DEFAULT_LABELS.historyStepReview);
    history.undo();
    expect(current.markdown).toBe(ONE);
    expect(current.chapters.find((c) => c.id === 'c2')!.markdown).toBe(TWO);
    setActiveHistory(null);
  });
});

describe('the text lock', () => {
  it('turns away text changes of a locked book and lets the rest through', () => {
    const seen: string[] = [];
    let active: string | null = 'locked';
    const dispatch = guardTextWrites((a) => seen.push(a.type), () => active, (id) => id === 'locked');
    dispatch({ type: 'SET_MARKDOWN', payload: 'x' });
    dispatch({ type: 'EDIT_CHAPTER_MARKDOWN', payload: { chapterId: 'c1', changes: [] } });
    dispatch({ type: 'SET_PANEL', payload: 'markdown' });
    active = 'free';
    dispatch({ type: 'SET_MARKDOWN', payload: 'y' });
    active = null;
    dispatch({ type: 'REMOVE_CHAPTER', payload: 'c1' });
    expect(seen).toEqual(['SET_PANEL', 'SET_MARKDOWN', 'REMOVE_CHAPTER']);
  });
});
