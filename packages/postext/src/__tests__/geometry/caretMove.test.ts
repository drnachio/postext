import { describe, expect, it } from 'vitest';
import { buildDocument } from '../../pipeline/index.js';
import { createMeasurementCache } from '../../measure/index.js';
import { caretAt, caretRect, type CaretLine } from '../../geometry/rangeGeometry.js';
import { caretLineRange, caretNear, moveCaret, type CaretMove, type CaretMoved } from '../../geometry/caretMove.js';
import { caretBlocks, type CaretPosition } from '../../geometry/caretText.js';
import type { VDTBlock, VDTDocument } from '../../vdt.js';
import type { PostextConfig, Resource } from '../../types.js';
import { installSizedStub } from '../vertical/stub.js';

// #1790: an affinity where a line wraps, and the caret moved by what the
// pages show.

installSizedStub();

const pt = (value: number) => ({ value, unit: 'pt' as const });

const PARA = 'The keeper walked the hives at dawn, lifting **each lid** with care and reading the frames for brood, honey and the queen. A hive that hums low in the cold keeps its cluster tight; one that roars at noon wants more room before the flow.';
const LIST = ['- one item', '- two item'].join('\n');
const LATIN = ['# The apiary', '', PARA, '', LIST, '', ...Array.from({ length: 9 }, () => [PARA, '']).flat()].join('\n');

const latinConfig = (extra: Partial<PostextConfig> = {}): PostextConfig => ({
  locale: 'en',
  page: { width: pt(420), height: pt(360), margins: { top: pt(30), bottom: pt(30), left: pt(30), right: pt(30) } },
  layout: { layoutType: 'double' },
  bodyText: { fontSize: pt(10), lineHeight: pt(14), textAlign: 'justify' },
  headings: { balancing: { enabled: false } },
  ...extra,
});

const build = (markdown: string, config: PostextConfig, resources?: Resource[]): VDTDocument =>
  buildDocument({ markdown, ...(resources ? { resources } : {}) }, config, createMeasurementCache());

const rect = (doc: VDTDocument, at: CaretPosition): CaretLine => {
  const r = caretRect(doc, at.offset, { affinity: at.affinity });
  expect(r, `caret at ${at.offset}`).not.toBeNull();
  return r!;
};
const key = (r: CaretLine) => `${r.pageIndex}:${r.from.x.toFixed(2)},${r.from.y.toFixed(2)}`;

/** Press `move` until the caret stops moving, at most `max` times. */
function walk(doc: VDTDocument, markdown: string, from: CaretPosition, move: CaretMove, max: number, until?: (at: CaretMoved) => boolean): CaretMoved[] {
  const out: CaretMoved[] = [];
  let at: CaretPosition = from;
  for (let i = 0; i < max; i++) {
    const next = moveCaret(doc, markdown, at, move);
    if (next.offset === at.offset && next.affinity === at.affinity) break;
    out.push(next);
    at = next;
    if (until?.(next)) break;
  }
  return out;
}

/** A line that ends where the next one starts (a word cut by a hyphen):
 *  its block, its index and the offset of the wrap. */
function findWrap(doc: VDTDocument): { block: VDTBlock; k: number; offset: number } {
  for (const block of caretBlocks(doc)) {
    const k = block.lines.findIndex((l, i) => block.lines[i + 1] !== undefined && l.plainEnd === block.lines[i + 1]!.plainStart);
    if (k >= 0) return { block, k, offset: block.sourceMap![block.lines[k]!.plainEnd! - (block.plainPrefixLen ?? 0)]! };
  }
  throw new Error('no line wraps inside a word');
}

/** The first block of the paragraph that starts at `offset`. */
const blockOf = (doc: VDTDocument, offset: number): VDTBlock => caretBlocks(doc).find((b) => b.sourceStart === offset)!;

const HLM = '此開卷第一回也。作者自云：因曾歷過一番夢幻之後，故將真事隱去，而借通靈之說，撰此石頭記一書也。';
const CJK = [HLM, '', HLM, ''].join('\n');
const cjkConfig: PostextConfig = {
  locale: 'zh-Hant',
  page: { width: pt(240), height: pt(360), margins: { top: pt(30), right: pt(30), bottom: pt(30), left: pt(30) } },
  bodyText: { fontSize: pt(10), lineHeight: pt(16), textAlign: 'justify' },
};

describe('the affinity where a line wraps', () => {
  const doc = build(CJK, cjkConfig);
  const { block, k, offset } = findWrap(doc);

  it('draws the end of the line upstream and the start of the next downstream', () => {
    const up = rect(doc, { offset, affinity: 'upstream' });
    const down = rect(doc, { offset, affinity: 'downstream' });
    expect(up.from.y).toBeCloseTo(block.lines[k]!.bbox.y, 6);
    expect(down.from.y).toBeCloseTo(block.lines[k + 1]!.bbox.y, 6);
    expect(down.from.x).toBeLessThan(up.from.x);
    // Without an affinity the answer is the one it always was.
    expect(caretRect(doc, offset)).toEqual(up);
  });

  it('is answered by a point on either line', () => {
    const up = rect(doc, { offset, affinity: 'upstream' });
    const down = rect(doc, { offset, affinity: 'downstream' });
    const onEnd = caretAt(doc, 0, up.from.x - 1, (up.from.y + up.to.y) / 2)!;
    const onStart = caretAt(doc, 0, down.from.x + 1, (down.from.y + down.to.y) / 2)!;
    expect(onEnd).toMatchObject({ offset, affinity: 'upstream' });
    expect(onStart).toMatchObject({ offset, affinity: 'downstream' });
  });
});

describe('moveCaret on a justified two-column page', () => {
  const doc = build(LATIN, latinConfig());
  const first = LATIN.indexOf(PARA);
  const block = blockOf(doc, first);
  const plainLength = block.sourceMap!.length;

  it('lays the text in two columns', () => {
    expect(doc.pages[0]!.columns.filter((c) => c.blocks.length > 0).length).toBe(2);
  });

  it('walks right over every character once, never stopping on a mark', () => {
    const end = block.sourceEnd!;
    const steps = walk(doc, LATIN, { offset: first }, 'right', 400, (at) => at.offset >= end);
    expect(steps.length).toBe(plainLength);
    let before = key(rect(doc, { offset: first, affinity: 'downstream' }));
    for (const at of steps) {
      const now = key(rect(doc, at));
      expect(now, `caret at ${at.offset}`).not.toBe(before);
      before = now;
    }
    // Back again: as many presses.
    const back = walk(doc, LATIN, steps[steps.length - 1]!, 'left', 400, (at) => at.offset <= first);
    expect(back.length).toBe(plainLength);
    expect(back[back.length - 1]!.offset).toBe(first);
  });

  it('keeps the side of a mark it came from in the offset', () => {
    const bold = LATIN.indexOf('**each lid**');
    const afterD = bold + '**each lid'.length;
    // Walking through the bold word: after its last letter, inside it.
    const into = moveCaret(doc, LATIN, { offset: afterD - 1 }, 'right');
    expect(into.offset).toBe(afterD);
    // Coming back from the text after it: before the space, outside it.
    const out = moveCaret(doc, LATIN, { offset: afterD + 3 }, 'left');
    expect(out.offset).toBe(afterD + 2);
    // Both are drawn at the same place.
    expect(key(rect(doc, into))).toBe(key(rect(doc, out)));
    // And one more press from either moves on.
    expect(moveCaret(doc, LATIN, out, 'left').offset).toBe(afterD - 1);
    expect(moveCaret(doc, LATIN, into, 'right').offset).toBe(afterD + 3);
  });

  it('moves down a line at the goal position and into the next column', () => {
    const start: CaretPosition = { offset: first + 12, affinity: 'downstream' };
    const x0 = rect(doc, start).from.x;
    const left = doc.pages[0]!.columns[0]!.bbox.x;
    const second = doc.pages[0]!.columns.find((c) => c.blocks.length > 0 && c.bbox.x > left)!;
    let at: CaretMoved = { ...start, affinity: 'downstream' };
    let goal: number | undefined;
    let crossed: CaretLine | undefined;
    // The nearest place is within half the widest gap between two: a
    // space a justified line stretched.
    const HALF = 14;
    let under = 0;
    for (let i = 0; i < 40 && !crossed; i++) {
      const before = rect(doc, at);
      at = moveCaret(doc, LATIN, at, 'down', { goal });
      goal = at.goal;
      const now = rect(doc, at);
      if (now.from.x > second.bbox.x - 1) crossed = now;
      else {
        // A line down in the same column: under where it started, or at
        // the end of a line that stops short of it.
        expect(now.from.y).toBeGreaterThan(before.from.y);
        expect(now.from.x - x0).toBeLessThan(HALF);
        if (x0 - now.from.x < HALF) under++;
        else expect(moveCaret(doc, LATIN, at, 'lineEnd').offset).toBe(at.offset);
      }
    }
    expect(crossed).toBeDefined();
    expect(under).toBeGreaterThan(8);
    // The top of the second column, as far into it as the goal.
    expect(crossed!.from.y).toBeCloseTo(second.bbox.y, 0);
    expect(Math.abs(crossed!.from.x - second.bbox.x - (x0 - left))).toBeLessThan(HALF);
    // And back up: the last line of the first column.
    const back = rect(doc, moveCaret(doc, LATIN, at, 'up', { goal }));
    expect(back.from.x).toBeLessThan(second.bbox.x);
    expect(Math.abs(back.from.x - x0)).toBeLessThan(HALF);
  });

  it('keeps to the ends of the lines after the end of a line', () => {
    const end = moveCaret(doc, LATIN, { offset: first + 3 }, 'lineEnd');
    expect(end.goal).toBe(Infinity);
    expect(end.affinity).toBe('upstream');
    const down = moveCaret(doc, LATIN, end, 'down', { goal: end.goal });
    expect(down.offset).toBeGreaterThan(end.offset);
    expect(down.goal).toBe(Infinity);
    expect(moveCaret(doc, LATIN, down, 'lineEnd')).toMatchObject({ offset: down.offset, affinity: 'upstream' });
    expect(rect(doc, down).from.y).toBeCloseTo(block.lines[1]!.bbox.y, 6);
  });

  it('goes to the start and the end of the line, by its affinity at a wrap', () => {
    const wrapped = build(CJK, cjkConfig);
    const { block: cut, k, offset } = findWrap(wrapped);
    const lineStart = cut.sourceMap![cut.lines[k]!.plainStart!]!;
    expect(moveCaret(wrapped, CJK, { offset, affinity: 'upstream' }, 'lineStart').offset).toBe(lineStart);
    expect(moveCaret(wrapped, CJK, { offset, affinity: 'downstream' }, 'lineStart')).toEqual({ offset, affinity: 'downstream' });
    expect(moveCaret(wrapped, CJK, { offset, affinity: 'upstream' }, 'lineEnd')).toMatchObject({ offset, affinity: 'upstream' });
    // A press on from the wrap moves in the text, whichever side it was on.
    expect(moveCaret(wrapped, CJK, { offset, affinity: 'upstream' }, 'right').offset).toBe(offset + 1);
    expect(moveCaret(wrapped, CJK, { offset, affinity: 'downstream' }, 'left').offset).toBe(offset - 1);
    // Where a space was taken by the wrap, the two sides are two offsets.
    const second = block.lines[1]!;
    const head = block.sourceMap![second.plainStart!]!;
    expect(moveCaret(doc, LATIN, { offset: head }, 'left')).toEqual({ offset: head - 1, affinity: 'upstream' });
    expect(moveCaret(doc, LATIN, { offset: head - 1 }, 'right')).toEqual({ offset: head, affinity: 'downstream' });
  });

  it('moves by words, through a mark and into the next paragraph', () => {
    expect(moveCaret(doc, LATIN, { offset: first }, 'wordRight').offset).toBe(first + 'The'.length);
    expect(moveCaret(doc, LATIN, { offset: first }, 'wordRight', { wordStop: 'start' }).offset).toBe(first + 'The '.length);
    expect(moveCaret(doc, LATIN, { offset: first + 'The kee'.length }, 'wordLeft').offset).toBe(first + 'The '.length);
    const bold = LATIN.indexOf('**each lid**');
    expect(moveCaret(doc, LATIN, { offset: bold - 1 }, 'nextWord').offset).toBe(bold + '**each'.length);
    expect(moveCaret(doc, LATIN, { offset: bold + '**each lid** w'.length }, 'previousWord').offset).toBe(bold + '**each lid** '.length);
    expect(moveCaret(doc, LATIN, { offset: bold + '**each lid** '.length }, 'previousWord').offset).toBe(bold + '**each '.length);
    // From the last word of the paragraph: the first of the list.
    const item = LATIN.indexOf('one item');
    expect(moveCaret(doc, LATIN, { offset: block.sourceEnd! }, 'wordRight').offset).toBe(item + 'one'.length);
    expect(moveCaret(doc, LATIN, { offset: item }, 'wordLeft').offset).toBe(first + PARA.lastIndexOf('flow'));
  });

  it('goes to the edges of the paragraph, then of its neighbours, and of the text', () => {
    const item = LATIN.indexOf('one item');
    expect(moveCaret(doc, LATIN, { offset: first + 40 }, 'blockStart').offset).toBe(first);
    expect(moveCaret(doc, LATIN, { offset: first + 40 }, 'blockEnd').offset).toBe(block.sourceEnd!);
    expect(moveCaret(doc, LATIN, { offset: block.sourceEnd! }, 'wordDown').offset).toBe(item + 'one item'.length);
    expect(moveCaret(doc, LATIN, { offset: first }, 'wordUp').offset).toBe(LATIN.indexOf('The apiary'));
    expect(moveCaret(doc, LATIN, { offset: first + 40 }, 'textStart').offset).toBe(LATIN.indexOf('The apiary'));
    const last = moveCaret(doc, LATIN, { offset: first + 40 }, 'textEnd');
    expect(last.offset).toBe(LATIN.trimEnd().length);
    // No line above the first one, none under the last: the edge of the text.
    expect(moveCaret(doc, LATIN, { offset: LATIN.indexOf('apiary') }, 'up').offset).toBe(LATIN.indexOf('The apiary'));
    expect(moveCaret(doc, LATIN, last, 'down').offset).toBe(last.offset);
    expect(moveCaret(doc, LATIN, last, 'right')).toEqual({ offset: last.offset, affinity: last.affinity });
  });

  it('crosses onto the next page', () => {
    const blocks = caretBlocks(doc);
    const lastOnFirst = [...blocks].reverse().find((b) => b.pageIndex === 0)!;
    const end = lastOnFirst.sourceMap![lastOnFirst.lines[lastOnFirst.lines.length - 1]!.plainStart! - (lastOnFirst.plainPrefixLen ?? 0)]!;
    const from: CaretPosition = { offset: end, affinity: 'downstream' };
    expect(rect(doc, from).pageIndex).toBe(0);
    const down = moveCaret(doc, LATIN, from, 'down');
    expect(rect(doc, down).pageIndex).toBe(1);
    expect(rect(doc, moveCaret(doc, LATIN, down, 'up', { goal: down.goal })).pageIndex).toBe(0);
    // A caret from the blank line between two paragraphs moves too.
    const blank = block.sourceEnd! + 1;
    expect(moveCaret(doc, LATIN, { offset: blank }, 'left').offset).toBeLessThan(block.sourceEnd!);
  });

  it('answers the line the caret is on, and the caret nearest a point off the text', () => {
    const line = caretLineRange(doc, { offset: first + 5 })!;
    expect(LATIN.slice(line.start, line.end)).toBe(LATIN.slice(first, first + line.end - line.start));
    expect(line.start).toBe(first);
    // As it reads: the marks of the Markdown left out.
    const bold = caretLineRange(doc, { offset: LATIN.indexOf('each lid') }, { markdown: LATIN })!;
    expect(bold.text).toContain('each lid');
    expect(bold.text).not.toContain('*');
    const page = doc.pages[0]!;
    // In the left margin beside the paragraph's second line: its start.
    const second = block.lines[1]!;
    const near = caretNear(doc, 0, 2, second.bbox.y + 2, { markdown: LATIN })!;
    expect(caretAt(doc, 0, 2, second.bbox.y + 2)).toBeNull();
    expect(near.offset).toBe(block.sourceMap![second.plainStart!]);
    expect(near.affinity).toBe('downstream');
    // Under the last line of the page: a place on it.
    const foot = caretNear(doc, 0, page.width - 40, page.height - 2)!;
    expect(rect(doc, foot).pageIndex).toBe(0);
  });
});

describe('moveCaret on a right-to-left page', () => {
  const ARABIC = 'كان النحال يمشي بين الخلايا عند الفجر ويرفع كل غطاء بعناية ويقرأ الإطارات بحثا عن الحضنة والعسل والملكة ثم يعود إلى بيته قبل أن تشتد الشمس';
  const MIXED = 'يسمي النحالون هذا النوع Apis mellifera في الكتب العلمية القديمة';
  const markdown = [ARABIC, '', MIXED, '', ARABIC, ''].join('\n');
  const doc = build(markdown, { locale: 'ar', direction: 'rtl', page: { width: pt(300), height: pt(360), margins: { top: pt(30), bottom: pt(30), left: pt(30), right: pt(30) } }, bodyText: { fontSize: pt(10), lineHeight: pt(16), textAlign: 'justify' } });

  it('walks leftwards through Arabic text and rightwards back', () => {
    const steps = walk(doc, markdown, { offset: 0 }, 'left', 60);
    const start = rect(doc, { offset: 0, affinity: 'downstream' });
    let x = start.from.x;
    let offset = 0;
    for (const at of steps.slice(0, 10)) {
      const r = rect(doc, at);
      expect(at.offset).toBeGreaterThan(offset);
      expect(r.from.x).toBeLessThan(x);
      x = r.from.x;
      offset = at.offset;
    }
    // Rightwards at the very start: nowhere to go.
    expect(moveCaret(doc, markdown, { offset: 0 }, 'right').offset).toBe(0);
    expect(moveCaret(doc, markdown, steps[4]!, 'right').offset).toBe(steps[3]!.offset);
    // Down a line, on the same page.
    const down = moveCaret(doc, markdown, steps[4]!, 'down');
    expect(rect(doc, down).from.y).toBeGreaterThan(start.from.y);
  });

  it('walks a line of two directions by what is painted, every place once', () => {
    const from = markdown.indexOf(MIXED);
    const to = from + MIXED.length;
    const steps = walk(doc, markdown, { offset: from, affinity: 'downstream' }, 'left', 200, (at) => at.offset >= to);
    expect(steps[steps.length - 1]!.offset).toBe(to);
    expect(steps.length).toBeLessThanOrEqual(MIXED.length);
    expect(steps.length).toBeGreaterThan(MIXED.length - 4);
    const seen = new Set<string>();
    let before = key(rect(doc, { offset: from, affinity: 'downstream' }));
    for (const at of steps) {
      const id = `${at.offset}:${at.affinity}`;
      expect(seen.has(id), id).toBe(false);
      seen.add(id);
      const now = key(rect(doc, at));
      expect(now, id).not.toBe(before);
      before = now;
    }
    // Inside the Latin words the caret goes back through the text: they
    // run rightwards on the sheet.
    const latin = markdown.indexOf('Apis');
    const inside = steps.filter((at) => at.offset > latin && at.offset < latin + 'Apis mellifera'.length);
    expect(inside.length).toBeGreaterThan(8);
    expect(inside[0]!.offset).toBeGreaterThan(inside[inside.length - 1]!.offset);
    // In the order of the text the walk never turns.
    const logical = walk(doc, markdown, { offset: from }, 'next', 200, (at) => at.offset >= to);
    expect(logical.length).toBe(MIXED.length);
    logical.reduce((a, b) => { expect(b.offset).toBeGreaterThan(a); return b.offset; }, from);
  });

  it('moves by words leftwards in Arabic', () => {
    expect(moveCaret(doc, markdown, { offset: 0 }, 'wordLeft').offset).toBe('كان'.length);
    expect(moveCaret(doc, markdown, { offset: 'كان النحال'.length }, 'wordRight').offset).toBe('كان '.length);
  });
});

describe('moveCaret on a vertical page', () => {
  const LINE = '吾輩は:ruby[猫]{rt="ねこ"}である。名前はまだ無い。どこで生れたかとんと:ruby[見当]{rt="けんとう"}がつかぬ。何でも薄暗いじめじめした所でニャーニャー泣いていた事だけは記憶している。';
  const markdown = [LINE, '', LINE, ''].join('\n');
  const doc = build(markdown, {
    locale: 'ja',
    page: { width: pt(300), height: pt(420), margins: { top: pt(30), right: pt(30), bottom: pt(30), left: pt(30) } },
    bodyText: { fontSize: pt(10), lineHeight: pt(18), textAlign: 'justify' },
    layout: { writingMode: 'vertical-rl' },
  });

  it('walks down the line and through a ruby base, letter by letter', () => {
    expect(doc.pages[0]!.flow?.writingMode).toBe('vertical-rl');
    const steps = walk(doc, markdown, { offset: 0 }, 'down', 12);
    let y = rect(doc, { offset: 0, affinity: 'downstream' }).from.y;
    for (const at of steps) {
      const r = rect(doc, at);
      expect(r.from.y).toBeGreaterThan(y);
      y = r.from.y;
    }
    // 吾 輩 は, then the base 猫 inside its brackets, then で.
    const base = markdown.indexOf('猫');
    expect(steps.slice(0, 5).map((at) => at.offset)).toEqual([1, 2, 3, base + 1, markdown.indexOf('である') + 1]);
    expect(moveCaret(doc, markdown, steps[4]!, 'up').offset).toBe(markdown.indexOf('である'));
    expect(moveCaret(doc, markdown, { offset: markdown.indexOf('である') }, 'up').offset).toBe(base);
    // A base of two letters is walked letter by letter.
    const two = markdown.indexOf('見当');
    expect(moveCaret(doc, markdown, { offset: two }, 'down').offset).toBe(two + 1);
    expect(moveCaret(doc, markdown, { offset: two + 1 }, 'down').offset).toBe(two + 2);
  });

  it('changes line with Left and Right: the next line stands to the left', () => {
    const from: CaretPosition = { offset: 2, affinity: 'downstream' };
    const here = rect(doc, from);
    const left = moveCaret(doc, markdown, from, 'left');
    const there = rect(doc, left);
    expect(there.from.x).toBeLessThan(here.from.x);
    // Within half a character's cell of where it was.
    expect(Math.abs(there.from.y - here.from.y)).toBeLessThan(22);
    expect(left.offset).toBeGreaterThan(from.offset);
    expect(moveCaret(doc, markdown, left, 'right', { goal: left.goal }).offset).toBe(from.offset);
    // Up at the head of a line: the foot of the line before it.
    const head = moveCaret(doc, markdown, left, 'lineStart');
    const up = moveCaret(doc, markdown, head, 'up');
    expect(up.offset).toBe(head.offset - 1);
    expect(rect(doc, up).from.x).toBeGreaterThan(rect(doc, head).from.x);
  });

  it('walks a tate-chu-yoko run digit by digit and a warichu note in reading order', () => {
    const md = '平成:tcy[25]年の春、寶玉:warichu[注釋の小字]道と云う。\n';
    const page = build(md, {
      locale: 'ja',
      page: { width: pt(300), height: pt(420), margins: { top: pt(30), right: pt(30), bottom: pt(30), left: pt(30) } },
      bodyText: { fontSize: pt(10), lineHeight: pt(18), textAlign: 'justify' },
      layout: { writingMode: 'vertical-rl' },
    });
    const steps = walk(page, md, { offset: 0 }, 'down', 16);
    const digits = md.indexOf('25');
    const note = md.indexOf('注');
    expect(steps.map((at) => at.offset)).toEqual([
      1, 2, digits + 1, digits + 2, ...[...'年の春、寶玉'].map((c) => md.indexOf(c) + 1),
      note + 1, note + 2, note + 3, note + 4, note + 5, md.indexOf('道') + 1,
    ]);
    // Each press shows the caret somewhere else; the note's second small line
    // starts back at the note's head.
    for (let i = 1; i < steps.length; i++) expect(key(rect(page, steps[i]!))).not.toBe(key(rect(page, steps[i - 1]!)));
    expect(rect(page, steps[13]!).from.y).toBeLessThan(rect(page, steps[12]!).from.y);
    expect(rect(page, steps[15]!).from.y).toBeGreaterThan(rect(page, steps[12]!).from.y);
  });
});

describe('moveCaret round a table and a figure', () => {
  const sentence = 'The heap needs a cubic metre of mixed waste before it holds its heat.';
  const para = (n: number) => Array.from({ length: n }, () => sentence).join(' ');
  const table: Resource = {
    id: 't', typeId: 'table', kind: 'table', placement: { position: 'here' }, createdAt: 0, updatedAt: 0,
    table: { model: { rows: [[{ content: 'a' }, { content: 'b' }], [{ content: 'c' }, { content: 'd' }]] } },
  } as never;
  const figure: Resource = {
    id: 'fig', typeId: 'figure', kind: 'svg', caption: 'A bed.', createdAt: 0, updatedAt: 0,
    svg: { fileId: 'fig.svg', width: 400, height: 300 },
    placement: { position: 'here', wrap: 'right', width: 0.4 },
  } as never;
  const config: PostextConfig = {
    locale: 'en',
    page: { dpi: 72, width: pt(300), height: pt(500), margins: { top: pt(20), bottom: pt(20), left: pt(20), right: pt(20) } },
    layout: { layoutType: 'single' },
    bodyText: { fontSize: pt(10), lineHeight: pt(14), firstLineIndent: pt(0), textAlign: 'justify', hyphenation: { enabled: false } },
  };

  it('passes over a table: its cells are not text of the file', () => {
    const markdown = [para(2), '', '::resource{id="t"}', '', para(2), ''].join('\n');
    const doc = build(markdown, config, [table]);
    const second = markdown.lastIndexOf(para(2));
    const end = para(2).length;
    expect(moveCaret(doc, markdown, { offset: end }, 'right')).toEqual({ offset: second, affinity: 'downstream' });
    expect(moveCaret(doc, markdown, { offset: second }, 'left')).toEqual({ offset: end, affinity: 'upstream' });
    const down = moveCaret(doc, markdown, { offset: end - 3 }, 'down');
    expect(down.offset).toBeGreaterThanOrEqual(second);
    expect(rect(doc, down).from.y).toBeGreaterThan(doc.blocks.find((b) => b.type === 'resource')!.bbox.y);
    expect(moveCaret(doc, markdown, down, 'up', { goal: down.goal }).offset).toBeLessThanOrEqual(end);
  });

  it('keeps the goal down the lines a figure shortens', () => {
    const markdown = [para(1), '', '::resource{id="fig"}', '', para(8), ''].join('\n');
    const doc = build(markdown, config, [figure]);
    // The region the picture takes from the lines beside it.
    const picture = { bbox: doc.pages[0]!.columns[0]!.exclusions![0]! };
    expect(picture.bbox.width).toBeLessThan(200);
    const start: CaretPosition = { offset: 6, affinity: 'downstream' };
    const x0 = rect(doc, start).from.x;
    let at: CaretMoved = { offset: 6, affinity: 'downstream' };
    let goal: number | undefined;
    for (let i = 0; i < 14; i++) {
      at = moveCaret(doc, markdown, at, 'down', { goal });
      goal = at.goal;
      const r = rect(doc, at);
      expect(Math.abs(r.from.x - x0)).toBeLessThan(8);
      // Never on the picture.
      const onPicture = r.from.x > picture.bbox.x && r.from.y >= picture.bbox.y && r.to.y <= picture.bbox.y + picture.bbox.height;
      expect(onPicture).toBe(false);
    }
    // A press on the picture lands on the line beside it.
    const y = picture.bbox.y + picture.bbox.height / 2;
    const near = caretNear(doc, 0, picture.bbox.x + picture.bbox.width / 2, y, { markdown })!;
    const beside = rect(doc, near);
    expect(beside.from.y).toBeLessThanOrEqual(y);
    expect(beside.to.y).toBeGreaterThanOrEqual(y);
    expect(beside.from.x).toBeLessThan(picture.bbox.x + 0.01);
    expect(moveCaret(doc, markdown, near, 'lineEnd')).toMatchObject({ offset: near.offset });
  });
});
