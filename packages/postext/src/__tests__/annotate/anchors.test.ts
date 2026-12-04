import { describe, expect, it } from 'vitest';
import { applyEdits, mapOffset, resolveAnchor, textAnchor, type TextAnchor } from '../../annotate/index.js';

// #1762: anchors that find their words in a later revision, and edits that
// carry them along.

const MD = '---\ntitle: Winter\n---\n\n# Winter\n\nThe hive is severe in the cold. A severe winter thins the cluster.\n\nIn spring the keeper opens the hive.\n';
const at = (text: string, needle: string, nth = 0) => {
  let i = -1;
  for (let k = 0; k <= nth; k++) i = text.indexOf(needle, i + 1);
  return { start: i, end: i + needle.length };
};

describe('textAnchor', () => {
  it('keeps the text and up to 32 characters each side', () => {
    const a = textAnchor(MD, at(MD, 'severe'));
    expect(a.text).toBe('severe');
    expect(a.before).toBe(MD.slice(a.start - 32, a.start));
    expect(a.after).toBe(MD.slice(a.end, a.end + 32));
  });

  it('clamps to the file and puts a reversed range the right way round', () => {
    const a = textAnchor(MD, { start: 5, end: 2 }, { context: 10 });
    expect(a).toMatchObject({ start: 2, end: 5, before: '--', text: MD.slice(2, 5) });
    expect(textAnchor(MD, { start: MD.length - 2, end: MD.length + 10 }).end).toBe(MD.length);
  });

  it('never keeps half a surrogate pair in its context', () => {
    const text = 'ab😀cdefgh';
    const a = textAnchor(text, { start: 5, end: 6 }, { context: 2 });
    // Two characters back from 5 is the second half of 😀: it is left out.
    expect(a.before).toBe('c');
  });
});

describe('resolveAnchor', () => {
  const anchor = textAnchor(MD, at(MD, 'severe'));

  it('is exact where the text still is', () => {
    expect(resolveAnchor(MD, anchor)).toEqual({ status: 'exact', ...at(MD, 'severe') });
  });

  it('follows the words when text before them changes', () => {
    const edited = MD.replace('# Winter', '# The long winter');
    expect(resolveAnchor(edited, anchor)).toEqual({ status: 'moved', ...at(edited, 'severe') });
  });

  it('finds the words with less context when the context changed too', () => {
    const edited = MD.replace('The hive is severe in the cold.', 'That hive is severe in the deep cold.');
    expect(resolveAnchor(edited, anchor)).toEqual({ status: 'moved', ...at(edited, 'severe') });
  });

  it('never picks between two places', () => {
    // The first "severe" loses all its context; the text alone fits twice.
    const second = textAnchor(MD, at(MD, 'severe'), { context: 3 });
    const edited = MD.replace('is severe in', 'was severe at');
    const r = resolveAnchor(edited, second);
    expect(r.status).toBe('ambiguous');
    expect(r.status === 'ambiguous' && r.candidates).toEqual([at(edited, 'severe'), at(edited, 'severe', 1)]);
  });

  it('is orphaned when the words are gone', () => {
    const edited = MD.replace('The hive is severe in the cold. ', '');
    const only = textAnchor(MD, at(MD, 'is severe in the cold'));
    expect(resolveAnchor(edited, only)).toEqual({ status: 'orphaned' });
  });

  it('finds an insertion point by its context alone', () => {
    const point = textAnchor(MD, { start: at(MD, 'cluster').start, end: at(MD, 'cluster').start });
    const edited = MD.replace('# Winter', '# Winter, again');
    expect(resolveAnchor(edited, point)).toEqual({ status: 'moved', start: at(edited, 'cluster').start, end: at(edited, 'cluster').start });
    expect(resolveAnchor('nothing like it', point)).toEqual({ status: 'orphaned' });
  });

  it('works on Chinese, Arabic and astral text', () => {
    const zh = '此開卷第一回也。作者自云：因曾歷過一番夢幻之後，故將真事隱去。';
    const a = textAnchor(zh, at(zh, '夢幻'));
    expect(resolveAnchor('前言。' + zh, a)).toEqual({ status: 'moved', ...at('前言。' + zh, '夢幻') });
    const ar = 'قال الراوي: كان النحّال يفتح الخلية في الصباح الباكر.';
    const b = textAnchor(ar, at(ar, 'الخلية'));
    expect(resolveAnchor('مقدمة. ' + ar, b)).toEqual({ status: 'moved', ...at('مقدمة. ' + ar, 'الخلية') });
    const emoji = 'Bees 🐝 and more bees 🐝 here.';
    const c = textAnchor(emoji, at(emoji, '🐝', 1));
    expect(resolveAnchor('Intro. ' + emoji, c)).toEqual({ status: 'moved', ...at('Intro. ' + emoji, '🐝', 1) });
  });
});

describe('applyEdits', () => {
  const severe = textAnchor(MD, at(MD, 'severe', 1));
  const cluster = textAnchor(MD, at(MD, 'cluster'));
  const keeper = textAnchor(MD, at(MD, 'keeper'));

  it('applies edits given in any order and carries the anchors', () => {
    const edits = [
      { ...at(MD, 'keeper'), text: 'beekeeper' },
      { ...at(MD, 'severe'), text: 'harsh' },
      { start: at(MD, 'winter').start, end: at(MD, 'winter').start, text: 'long ' },
    ];
    const r = applyEdits(MD, edits, [severe, cluster, keeper]);
    expect(r.markdown).toContain('The hive is harsh in the cold. A severe long winter thins the cluster.');
    expect(r.markdown).toContain('the beekeeper opens');
    const [s, c, k] = r.anchors;
    expect(s!.touched).toBe(false);
    expect(r.markdown.slice(s!.anchor.start, s!.anchor.end)).toBe('severe');
    expect(c!.touched).toBe(false);
    expect(r.markdown.slice(c!.anchor.start, c!.anchor.end)).toBe('cluster');
    expect(k!.touched).toBe(true);
    expect(r.markdown.slice(k!.anchor.start, k!.anchor.end)).toBe('beekeeper');
    for (const { anchor } of r.anchors) expect(resolveAnchor(r.markdown, anchor).status).toBe('exact');
  });

  it('keeps text inserted at an anchor\'s ends out of it', () => {
    const r = applyEdits(MD, [{ start: cluster.start, end: cluster.start, text: 'bee ' }, { start: cluster.end, end: cluster.end, text: "'s core" }], [cluster]);
    expect(r.markdown.slice(r.anchors[0]!.anchor.start, r.anchors[0]!.anchor.end)).toBe('cluster');
    expect(r.anchors[0]!.touched).toBe(false);
  });

  it('refuses overlapping edits and edits outside the file', () => {
    expect(() => applyEdits(MD, [{ start: 10, end: 20, text: '' }, { start: 15, end: 25, text: '' }])).toThrow(RangeError);
    expect(() => applyEdits(MD, [{ start: MD.length, end: MD.length + 1, text: '' }])).toThrow(RangeError);
  });

  it('maps offsets with a bias at insertions and inside replacements', () => {
    const { map } = applyEdits('abcdef', [{ start: 2, end: 2, text: 'XY' }, { start: 3, end: 5, text: 'Z' }]);
    expect(mapOffset(map, 1)).toBe(1);
    expect(mapOffset(map, 2, 'before')).toBe(2);
    expect(mapOffset(map, 2, 'after')).toBe(4);
    expect(mapOffset(map, 4, 'before')).toBe(5);
    expect(mapOffset(map, 4, 'after')).toBe(6);
    expect(mapOffset(map, 5)).toBe(6);
    expect(mapOffset(map, 6)).toBe(7);
  });

  it('passes two insertions at one point with bias after', () => {
    const { markdown, map } = applyEdits('ab', [{ start: 1, end: 1, text: 'X' }, { start: 1, end: 1, text: 'Y' }]);
    expect(markdown).toBe('aXYb');
    expect(mapOffset(map, 1, 'after')).toBe(3);
    expect(mapOffset(map, 1, 'before')).toBe(1);
  });

  it('carries anchors that no edit touches so that they resolve exact (random edits)', () => {
    let seed = 7;
    const rand = (n: number) => { seed = (seed * 1103515245 + 12345) % 2147483648; return seed % n; };
    const words = MD.split(/(?<=\s)/);
    for (let round = 0; round < 200; round++) {
      // Anchors on three words; edits elsewhere, never overlapping them.
      const anchors: TextAnchor[] = [];
      const taken: Array<[number, number]> = [];
      let pos = 0;
      for (const w of words) {
        const word = w.trim();
        if (word.length > 3 && rand(5) === 0 && anchors.length < 3) {
          anchors.push(textAnchor(MD, { start: pos, end: pos + word.length }));
          taken.push([pos, pos + word.length]);
        }
        pos += w.length;
      }
      const edits = [];
      let last = 0;
      for (let k = 0; k < 4; k++) {
        const start = last + rand(Math.max(1, Math.floor((MD.length - last) / 3)));
        const end = Math.min(MD.length, start + rand(6));
        if (taken.some(([a, b]) => start < b && end > a) || taken.some(([a, b]) => start === end && start > a && start < b)) continue;
        edits.push({ start, end, text: ['', 'new ', 'x', 'á'][rand(4)]! });
        last = end + 1;
        if (last >= MD.length) break;
      }
      const r = applyEdits(MD, edits, anchors);
      r.anchors.forEach(({ anchor, touched }, i) => {
        expect(touched).toBe(false);
        expect(anchor.text).toBe(anchors[i]!.text);
        expect(resolveAnchor(r.markdown, anchor).status).toBe('exact');
      });
    }
  });
});
