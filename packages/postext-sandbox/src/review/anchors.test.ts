import { describe, expect, it } from 'vitest';
import { ANCHOR_CONTEXT, anchorAt, applySuggestions, locateAnchor, makeAnchor, reanchor, shiftRange, suggestionChange, type ApplicableSuggestion } from './anchors.js';

// A suggestion's anchor, made from a selection and found again in a text
// that changed, as the server finds it (UTF-16 offsets, a unique match or
// none).

const TEXT = '# Capítulo 3\n\nUn párrafo de entrada, bastante largo.\n\nLa hidrocefalia severo del lactante. El cuadro severo cede.\n';

const sugg = (id: string, tipo: ApplicableSuggestion['tipo'], text: string, start: number, end: number, nuevo = ''): ApplicableSuggestion =>
  ({ id, tipo, nuevo, ancla: makeAnchor(text, start, end), anclaEnRevision: null });

describe('making an anchor', () => {
  it('keeps the text and up to 32 code units on each side', () => {
    const start = TEXT.indexOf('severo');
    const a = makeAnchor(TEXT, start, start + 6);
    expect(a).toMatchObject({ inicio: start, fin: start + 6, texto: 'severo' });
    expect(a.antes).toBe(TEXT.slice(start - ANCHOR_CONTEXT, start));
    expect(a.despues).toBe(TEXT.slice(start + 6, start + 6 + ANCHOR_CONTEXT));
    expect(anchorAt(TEXT, a)).toBe(true);
  });

  it('takes less context at the ends of the text, and orders a backwards selection', () => {
    const a = makeAnchor('Hola mundo', 10, 5);
    expect(a).toEqual({ inicio: 5, fin: 10, antes: 'Hola ', texto: 'mundo', despues: '' });
  });

  it('never cuts a surrogate pair in its context', () => {
    // 𝛼 (two code units) then 31 letters: 32 units back from the `b`
    // would start on the pair's second half.
    const text = `𝛼${'a'.repeat(31)}b${'x'.repeat(5)}`;
    const start = text.indexOf('b');
    const a = makeAnchor(text, start, start + 1);
    expect(a.antes).toBe('a'.repeat(31));
    const end = makeAnchor(`ab${'c'.repeat(30)}𝛼`, 0, 1);
    expect(end.despues).toBe(`b${'c'.repeat(30)}`);
  });

  it('counts positions in UTF-16 code units, as the server expects', () => {
    const text = '𝛼 severo';
    const a = makeAnchor(text, 3, 9);
    expect(a).toMatchObject({ inicio: 3, fin: 9, texto: 'severo', antes: '𝛼 ' });
  });
});

describe('finding an anchor again', () => {
  const start = TEXT.indexOf('severo');
  const anchor = makeAnchor(TEXT, start, start + 6);

  it('finds it where it was', () => {
    expect(locateAnchor(TEXT, anchor)).toEqual({ start, end: start + 6 });
  });

  it('finds it after the text before it moved', () => {
    const moved = TEXT.replace('# Capítulo 3', '# Capítulo 3. Hidrocefalia');
    expect(locateAnchor(moved, anchor)).toEqual({ start: start + 14, end: start + 20 });
  });

  it('takes the server’s position for a later revision when the text is there', () => {
    const moved = `Prólogo.\n${TEXT}`;
    expect(locateAnchor(moved, anchor, { inicio: start + 9, fin: start + 15 })).toEqual({ start: start + 9, end: start + 15 });
  });

  it('gives up when its context changed or appears twice', () => {
    expect(locateAnchor(TEXT.replace('hidrocefalia', 'hidrocefalía'), anchor)).toBeNull();
    const twice = makeAnchor('aaa', 1, 2);
    expect(locateAnchor('xaaaaa', { ...twice, inicio: 0, fin: 0 })).toBeNull();
  });
});

describe('applying suggestions', () => {
  const at = (s: string) => TEXT.indexOf(s);

  it('replaces, inserts and deletes; a comment changes nothing', () => {
    const replace = sugg('s1', 'sustitucion', TEXT, at('severo'), at('severo') + 6, 'grave');
    expect(suggestionChange(TEXT, replace)).toMatchObject({ from: at('severo'), to: at('severo') + 6, insert: 'grave', expect: 'severo' });
    expect(suggestionChange(TEXT, sugg('s2', 'comentario', TEXT, 0, 1))).toBe('none');
    const out = applySuggestions(TEXT, [
      replace,
      sugg('s3', 'insercion', TEXT, at(' del lactante'), at(' del lactante'), ' congénita'),
      sugg('s4', 'supresion', TEXT, at(' El cuadro severo cede.'), at(' El cuadro severo cede.') + 23),
      sugg('s5', 'comentario', TEXT, 0, 1),
    ]);
    expect(out.text).toBe('# Capítulo 3\n\nUn párrafo de entrada, bastante largo.\n\nLa hidrocefalia grave congénita del lactante.\n');
    expect(out.applied).toEqual(['s1', 's3', 's4', 's5']);
    expect(out.skipped).toEqual([]);
  });

  it('leaves out one whose text is gone or another one already changes', () => {
    const first = sugg('a', 'sustitucion', TEXT, at('severo'), at('severo') + 6, 'grave');
    const same = sugg('b', 'supresion', TEXT, at('hidrocefalia severo'), at('hidrocefalia severo') + 19);
    const lost = { ...sugg('c', 'sustitucion', TEXT, 0, 1, 'X'), ancla: { inicio: 0, fin: 3, antes: '', texto: 'zzz', despues: '' } };
    const out = applySuggestions(TEXT, [first, same, lost]);
    expect(out.applied).toEqual(['a']);
    expect(out.skipped).toEqual([{ id: 'b', reason: 'overlap' }, { id: 'c', reason: 'unanchored' }]);
    expect(out.text).toBe(TEXT.replace('severo', 'grave'));
  });

  it('does not take two insertions at the same point', () => {
    const p = at(' del');
    const out = applySuggestions(TEXT, [sugg('a', 'insercion', TEXT, p, p, ' X'), sugg('b', 'insercion', TEXT, p, p, ' Y')]);
    expect(out.applied).toEqual(['a']);
    expect(out.skipped).toEqual([{ id: 'b', reason: 'overlap' }]);
  });
});

describe('carrying an anchor past changes', () => {
  const change = (from: number, to: number, insert: string) => ({ from, to, insert });

  it('moves a range by what changed before it, and gives up on one a change touches', () => {
    expect(shiftRange({ start: 10, end: 14 }, [change(2, 5, 'x'), change(20, 22, '')])).toEqual({ start: 8, end: 12 });
    expect(shiftRange({ start: 10, end: 14 }, [change(5, 10, 'abc')])).toEqual({ start: 8, end: 12 });
    expect(shiftRange({ start: 10, end: 14 }, [change(14, 16, 'abc')])).toEqual({ start: 10, end: 14 });
    expect(shiftRange({ start: 10, end: 14 }, [change(12, 13, 'abc')])).toBeNull();
    expect(shiftRange({ start: 10, end: 14 }, [change(8, 11, '')])).toBeNull();
    expect(shiftRange({ start: 10, end: 10 }, [change(10, 10, 'ab')])).toEqual({ start: 10, end: 10 });
    expect(shiftRange({ start: 10, end: 10 }, [change(8, 10, 'abcd')])).toEqual({ start: 12, end: 12 });
  });

  it('is found where it was carried before its old context', () => {
    const start = TEXT.indexOf('del lactante');
    const old = makeAnchor(TEXT, start, start + 3);
    const at = TEXT.indexOf('severo');
    const next = TEXT.slice(0, at) + 'grave' + TEXT.slice(at + 6);
    expect(locateAnchor(next, old)).toBeNull();
    const moved = reanchor(next, old, shiftRange({ start, end: start + 3 }, [change(at, at + 6, 'grave')])!);
    expect(moved).not.toBeNull();
    expect(locateAnchor(next, old, null, moved)).toEqual({ start: start - 1, end: start + 2 });
    expect(reanchor(next, old, { start: 0, end: 3 })).toBeNull();
  });
});
