import { describe, it, expect } from 'vitest';
import { buildDocument } from '../../pipeline/build.js';
import { createMeasurementCache } from '../../measure/index.js';
import { renderToHtml } from '../../html-backend/html-backend.js';
import { exerciseAnswerKey, exerciseDataOf, type ExerciseData } from '../../exercises/digital.js';
import { exerciseConfigWarnings } from '../../exercises/configWarnings.js';
import { stripExercisesDefaults } from '../../defaults/boxes/exercises.js';
import { attachExercises, checkExerciseSlot, exerciseActions, type ExerciseResult } from '../../exercises/runtime.js';
import type { PostextConfig } from '../../types.js';
import type { VDTDocument } from '../../vdt.js';

class StubCtx {
  font = '';
  measureText(s: string): { width: number } {
    return { width: s.length * 7 };
  }
}
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): StubCtx {
    return new StubCtx();
  }
};

const mm = (value: number) => ({ value, unit: 'mm' as const });
const base: PostextConfig = {
  headings: { balancing: { enabled: false } },
  page: { width: mm(148), height: mm(210), margins: { top: mm(15), bottom: mm(15), left: mm(15), right: mm(15) } },
  layout: { layoutType: 'single' },
};
const build = (md: string, cfg: PostextConfig = base): VDTDocument => buildDocument({ markdown: md }, cfg, createMeasurementCache());

const dataOf = (html: string): ExerciseData => {
  const marker = '<script type="application/json" class="pt-exercises">';
  const start = html.indexOf(marker);
  expect(start).toBeGreaterThanOrEqual(0);
  const end = html.indexOf('</script>', start);
  return JSON.parse(html.slice(start + marker.length, end)) as ExerciseData;
};

describe('keyless digital exercises (#2292)', () => {
  const md = [
    '# Unit 1', '',
    ':::exercise{#ex-gaps}',
    'Complete the sentence.', '',
    'The secret answer is [[photosynthesis]].', '',
    ':::solution',
    'Worked explanation: chlorophyll converts sunlight.',
    ':::',
    ':::hint',
    'Think about plants and light.',
    ':::',
    ':::', '',
    ':::exercise{#ex-choice}',
    'Pick the right planet.', '',
    '- [ ] Mercury',
    '- [x] Saturn',
    '- [ ] Mars',
    ':::', '',
    ':::exercise{#ex-mark type=mark}',
    'Circle the verbs.', '',
    'Birds [[fly]] and fish [[swim]] quickly.',
    ':::', '',
    ':::exercise{#ex-sort type=sort}',
    'Sort into categories.', '',
    '- Mammals: whale, dolphin',
    '- Reptiles: gecko, iguana',
    ':::',
  ].join('\n');

  it('strips all answer keys, solutions, accept and correct from HTML while keeping doc.exercises intact', () => {
    const cfg: PostextConfig = { ...base, exercises: { digital: { keys: 'omit' } } };
    const doc = build(md, cfg);
    const html = renderToHtml(doc);
    const data = dataOf(html);

    expect(data.keys).toBe('omit');
    expect(data.exercises).toHaveLength(4);

    // No secret answer or worked solution appears anywhere in the HTML or embedded JSON.
    expect(html).not.toContain('photosynthesis');
    expect(html).not.toContain('chlorophyll');

    // Hints are preserved for learners; keys, solutions, accept and correct are stripped.
    expect(data.exercises[0]!.hints).toEqual(['Think about plants and light.']);
    for (const ex of data.exercises) {
      expect(ex.key).toBe('');
      expect(ex.solution).toBeUndefined();
      for (const slot of ex.slots) {
        expect(slot.accept).toBeUndefined();
        expect(slot.correct).toBeUndefined();
      }
      // Actions should disable check & solution while keeping reset.
      const actions = exerciseActions(ex);
      expect(actions.check).toBe(false);
      expect(actions.solution).toBe(false);
      expect(actions.reset).toBe(true);
    }

    // In-memory VDTDocument still has full answers for server-side grading extraction.
    const answerKey = exerciseAnswerKey(doc);
    expect(answerKey.version).toBe(1);
    expect(answerKey.exercises).toHaveLength(4);
    expect(answerKey.exercises[0]!.anchor).toBe('ex-gaps');
    expect(answerKey.exercises[0]!.slots[0]!.accept).toEqual(['photosynthesis']);
    expect(answerKey.exercises[0]!.solution).toEqual(['Worked explanation: chlorophyll converts sunlight.']);
    expect(answerKey.exercises[1]!.slots[0]!.correct).toEqual([2]);

    // Server-side grading works with checkExerciseSlot on the extracted key.
    expect(checkExerciseSlot(answerKey.exercises[0]!.slots[0]!, 'Photosynthesis', answerKey.exercises[0]!)).toBe(true);
    expect(checkExerciseSlot(answerKey.exercises[0]!.slots[0]!, 'respiration', answerKey.exercises[0]!)).toBe(false);
  });

  it('uses neutral reading-order w1..wN slot keys for mark exercises without leaking targets', () => {
    const cfg: PostextConfig = { ...base, exercises: { digital: { keys: 'omit' } } };
    const doc = build(md, cfg);
    const html = renderToHtml(doc);
    const data = dataOf(html);
    const markEx = data.exercises.find((e) => e.anchor === 'ex-mark')!;
    const fullMark = doc.exercises!.find((e) => e.anchor === 'ex-mark')!;

    // All words use neutral w1..wN keys in reading order (never m1/x1).
    expect(markEx.slots.map((s) => s.key)).toEqual(['w1', 'w2', 'w3', 'w4', 'w5', 'w6']);
    expect(html).not.toMatch(/data-pt-slot="[mx]\d+"/);
    // In memory, targets (fly = w2, swim = w5) have correct: [1], others [].
    expect(fullMark.slots.map((s) => s.correct)).toEqual([[], [1], [], [], [1], []]);
  });

  it('preserves sort categories without accept and assigns s1..sN in printed bank order', () => {
    const cfg: PostextConfig = { ...base, exercises: { seed: 7, digital: { keys: 'omit' } } };
    const doc = build(md, cfg);
    const data = exerciseDataOf(doc)!;
    const sortEx = data.exercises.find((e) => e.anchor === 'ex-sort')!;
    const fullSort = doc.exercises!.find((e) => e.anchor === 'ex-sort')!;

    expect(sortEx.categories).toEqual(['Mammals', 'Reptiles']);
    const catSlots = sortEx.slots.filter((s) => s.kind === 'category');
    expect(catSlots.map((s) => s.key)).toEqual(['s1', 's2', 's3', 's4']);
    // In the full record, every bank slot still maps to its true category.
    const fullCatSlots = fullSort.slots.filter((s) => s.kind === 'category');
    expect(fullCatSlots.map((s) => s.key)).toEqual(['s1', 's2', 's3', 's4']);
    expect(fullCatSlots.map((s) => s.accept![0]).sort()).toEqual(['Mammals', 'Mammals', 'Reptiles', 'Reptiles']);
  });

  it('validates exercises.digital.keys and strips defaults cleanly', () => {
    expect(exerciseConfigWarnings({ exercises: { digital: { keys: 'omit' } } })).toEqual([]);
    expect(exerciseConfigWarnings({ exercises: { digital: { keys: 'embed' } } })).toEqual([]);
    const warns = exerciseConfigWarnings({ exercises: { digital: { keys: 'hidden' as 'omit' } } });
    expect(warns).toHaveLength(1);
    expect(warns[0]!.kind).toBe('unknownConfigValue');
    expect(warns[0]!.path).toBe('exercises.digital.keys');

    expect(stripExercisesDefaults({ digital: { keys: 'embed' } })).toBeUndefined();
    expect(stripExercisesDefaults({ digital: { keys: 'omit' } })).toEqual({ digital: { keys: 'omit' } });
  });

  it('runtime omits Check/Show solution, emits change events, exposes getAnswers and applies external feedback', () => {
    // Minimal DOM mock for attachExercises in Node.
    interface MockEl {
      nodeType: number;
      localName: string;
      style: Record<string, unknown> & { setProperty: (k: string, v: string) => void };
      children: MockEl[];
      parentNode: MockEl | null;
      ownerDocument?: unknown;
      hidden: boolean;
      textContent: string;
      value: string;
      readOnly: boolean;
      disabled: boolean;
      classList: {
        add: (c: string) => unknown;
        remove: (c: string) => unknown;
        contains: (c: string) => boolean;
        toggle: (c: string, on?: boolean) => unknown;
      };
      setAttribute: (k: string, v: string) => void;
      getAttribute: (k: string) => string | null;
      removeAttribute: (k: string) => void;
      appendChild: (c: MockEl) => MockEl;
      removeChild: (c: MockEl) => MockEl;
      readonly firstChild: MockEl | null;
      addEventListener: (t: string, fn: (e: unknown) => void) => void;
      removeEventListener: () => void;
      dispatchEvent: (e: unknown) => boolean;
      querySelector: (sel: string) => MockEl | null;
      querySelectorAll: (sel: string) => MockEl[];
      closest: () => null;
    }
    const listeners = new Map<string, Array<(e: unknown) => void>>();
    const makeEl = (tag: string, cls = ''): MockEl => {
      const attrs = new Map<string, string>();
      const classes = new Set(cls.split(/\s+/).filter(Boolean));
      const children: MockEl[] = [];
      const style: Record<string, unknown> & { setProperty: (k: string, v: string) => void } = {
        setProperty(k: string, v: string) { this[k] = v; },
      };
      const el: MockEl = {
        nodeType: 1,
        localName: tag,
        style,
        children,
        parentNode: null,
        hidden: false,
        textContent: '',
        value: '',
        readOnly: false,
        disabled: false,
        classList: {
          add: (c: string) => classes.add(c),
          remove: (c: string) => classes.delete(c),
          contains: (c: string) => classes.has(c),
          toggle: (c: string, on?: boolean) => (on === undefined ? (classes.has(c) ? classes.delete(c) : classes.add(c)) : on ? classes.add(c) : classes.delete(c)),
        },
        setAttribute: (k: string, v: string) => {
          attrs.set(k, v);
          if (k === 'class') { classes.clear(); for (const c of v.split(/\s+/).filter(Boolean)) classes.add(c); }
        },
        getAttribute: (k: string) => attrs.get(k) ?? null,
        removeAttribute: (k: string) => attrs.delete(k),
        appendChild: (c: MockEl) => { c.parentNode = el; children.push(c); return c; },
        removeChild: (c: MockEl) => { const i = children.indexOf(c); if (i >= 0) children.splice(i, 1); c.parentNode = null; return c; },
        get firstChild() { return children[0] ?? null; },
        addEventListener: (t: string, fn: (e: unknown) => void) => {
          const list = listeners.get(t) ?? [];
          list.push(fn);
          listeners.set(t, list);
        },
        removeEventListener: () => undefined,
        dispatchEvent: (e: unknown) => {
          for (const fn of listeners.get((e as { type?: string }).type ?? '') ?? []) fn(e);
          return true;
        },
        querySelector: (sel: string): MockEl | null => el.querySelectorAll(sel)[0] ?? null,
        querySelectorAll: (sel: string): MockEl[] => {
          const out: MockEl[] = [];
          const walk = (node: MockEl) => {
            for (const ch of node.children) {
              if (
                (sel === 'input' && ch.localName === 'input')
                || (sel === '.pt-ex-mark' && ch.classList.contains('pt-ex-mark'))
                || (sel === ':scope > .pt-ex-mark' && ch.parentNode === node && ch.classList.contains('pt-ex-mark'))
                || (sel === '.pt-ex-bar' && ch.classList.contains('pt-ex-bar'))
                || (sel === 'button' && ch.localName === 'button')
                || (sel === '.pt-ex-score' && ch.classList.contains('pt-ex-score'))
              ) out.push(ch);
              walk(ch);
            }
          };
          walk(el);
          return out;
        },
        closest: () => null,
      };
      return el;
    };

    const doc = {
      nodeType: 9,
      head: makeEl('head'),
      createElement: (tag: string) => makeEl(tag),
    };
    const root = makeEl('div');
    root.ownerDocument = doc;
    const outer = makeEl('div', 'pt-ex-box');
    outer.setAttribute('data-pt-exercise', '1');
    const slotEl = makeEl('span', 'pt-ex-slot');
    slotEl.setAttribute('data-pt-ex', '1');
    slotEl.setAttribute('data-pt-slot', 'g1');
    root.appendChild(outer);
    root.appendChild(slotEl);
    root.querySelectorAll = (sel: string) => {
      if (sel.includes('data-pt-exercise="1"')) return [outer];
      if (sel.includes('data-pt-ex="1"') && sel.includes('pt-ex-slot')) return [slotEl];
      return [];
    };

    const cfg: PostextConfig = { ...base, exercises: { digital: { keys: 'omit', check: 'instant' } } };
    const built = build(':::exercise{#ex1}\nFill [[water]].\n:::\n', cfg);
    const data = exerciseDataOf(built)!;
    // Align mock id with generated record id.
    data.exercises[0]!.id = 1;

    const events: ExerciseResult[] = [];
    const handle = attachExercises(root as unknown as ParentNode, { data, persist: false, onResult: (r) => events.push(r) });

    // No Check or Show solution buttons; Try again is present.
    const buttons = outer.querySelectorAll('button').map((b) => b.textContent);
    expect(buttons).toEqual(['Try again']);
    expect(events[0]!.event).toBe('open');
    expect(events[0]!.keyless).toBe(true);

    // Simulate learner typing an answer.
    const input = slotEl.querySelector('input')!;
    input.value = 'water';
    for (const fn of listeners.get('input') ?? []) fn({});

    expect(events[events.length - 1]!.event).toBe('change');
    expect(events[events.length - 1]!.slots[0]!.value).toBe('water');
    expect(events[events.length - 1]!.slots[0]!.right).toBeNull();
    expect(events[events.length - 1]!.slots[0]!.solution).toBeUndefined();

    // getAnswers returns the current state.
    const answers = handle.getAnswers();
    const firstSnap = Object.values(answers)[0]!;
    expect(firstSnap.anchor).toBe('ex1');
    expect(firstSnap.values.g1).toBe('water');

    // applyFeedback paints server verdict and score.
    expect(handle.applyFeedback('ex1', { slots: { g1: true }, right: 1, total: 1 })).toBe(true);
    expect(slotEl.classList.contains('pt-ex-right')).toBe(true);
    expect(outer.querySelector('.pt-ex-score').textContent).toContain('1 of 1');

    handle();
  });
});
