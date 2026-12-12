import { describe, expect, it } from 'vitest';
import type { ConditionsConfig, PostextConfig } from 'postext';
import { activeChoice, cleanConditions, conditionsPatch, parseValues, removeAxis, removeVariant, renameAxis, renameVariant, setReview } from './conditionsEdit.js';
import { variableAsText, variableByAxis } from './VariablesSection.js';
import { withConditionsOutput } from '../../../../book/conditionsOutput.js';

const BOOK: ConditionsConfig = {
  axes: { audience: { values: ['student', 'teacher'] }, region: { values: ['eu', 'us'], default: 'us' } },
  variants: { 'teacher-eu': { audience: 'teacher', region: 'eu' } },
  active: { audience: 'teacher' },
};

describe('conditions edits (#1960)', () => {
  it('reads the active version', () => {
    expect(activeChoice(undefined)).toEqual({ kind: 'defaults' });
    expect(activeChoice({ active: 'teacher-eu' })).toEqual({ kind: 'variant', name: 'teacher-eu' });
    expect(activeChoice(BOOK)).toEqual({ kind: 'custom', values: { audience: 'teacher' } });
  });

  it('stores no output and no empty parts', () => {
    expect(cleanConditions({ output: 'canvas', axes: {}, variants: {}, active: {} })).toBeUndefined();
    expect(cleanConditions({ ...BOOK, output: 'pdf' })).toEqual(BOOK);
  });

  it('splits values at commas, without repeats or blanks', () => {
    expect(parseValues(' eu, us ,, eu,')).toEqual(['eu', 'us']);
  });

  it('renames and removes an axis everywhere it is named', () => {
    const renamed = renameAxis(BOOK, 'audience', 'reader');
    expect(Object.keys(renamed.axes!)).toEqual(['reader', 'region']);
    expect(renamed.variants!['teacher-eu']).toEqual({ reader: 'teacher', region: 'eu' });
    expect(renamed.active).toEqual({ reader: 'teacher' });
    const removed = removeAxis(BOOK, 'audience');
    expect(removed.variants!['teacher-eu']).toEqual({ region: 'eu' });
    expect(removed.active).toEqual({});
  });

  it('keeps the active version on a renamed variant and drops it with a removed one', () => {
    const book = { ...BOOK, active: 'teacher-eu' };
    expect(renameVariant(book, 'teacher-eu', 'eu-teacher').active).toBe('eu-teacher');
    expect(removeVariant(book, 'teacher-eu').active).toBeUndefined();
  });

  it('turns a variable into values by axis and back', () => {
    expect(variableByAxis('€24', 'region')).toEqual({ $by: 'region', $default: '€24' });
    expect(variableAsText({ $by: 'region', eu: '€24', us: '$26' })).toBe('€24');
  });

  it('builds a book with conditions for an output, one object per config', () => {
    const config: PostextConfig = { conditions: BOOK };
    const canvas = withConditionsOutput(config, 'canvas');
    expect(canvas.conditions?.output).toBe('canvas');
    expect(withConditionsOutput(config, 'canvas')).toBe(canvas);
    const plain: PostextConfig = {};
    expect(withConditionsOutput(plain, 'pdf')).toBe(plain);
    const set: PostextConfig = { conditions: { output: 'html' } };
    expect(withConditionsOutput(set, 'pdf')).toBe(set);
  });
});

describe('the review of every version (#1983)', () => {
  it('turns the review on and off, stored only when on', () => {
    const on = setReview(BOOK, true);
    expect(on.review).toBe(true);
    expect(conditionsPatch(on).conditions?.review).toBe(true);
    const off = setReview(on, false);
    expect('review' in off).toBe(false);
    expect(cleanConditions({ review: true })).toEqual({ review: true });
    expect(cleanConditions(setReview({ review: true }, false))).toBeUndefined();
  });

  it('reaches every preview with its output', () => {
    const config: PostextConfig = { conditions: setReview(BOOK, true) };
    expect(withConditionsOutput(config, 'pdf').conditions).toMatchObject({ review: true, output: 'pdf' });
    expect(withConditionsOutput(config, 'canvas').conditions).toMatchObject({ review: true, output: 'canvas' });
  });
});
