import { describe, expect, it } from 'vitest';
import { parseMarkdown } from '../../parse/index.js';
import type { ContentBlock } from '../../parse/index.js';
import { blockAt, caretAt, rangeRects } from '../../geometry/rangeGeometry.js';
import { measureRichBlock } from '../../measure/rich.js';
import { installSizedStub } from '../vertical/stub.js';
import { JUSTIFIED, SETTINGS, build, expectCaretsInOrder, stopAt } from './kit.js';

// #1805: the space and the tab are a line's indentation, and nothing where
// it ends; in print the ideographic space goes with them, as it always
// has. Every other space Unicode has is text wherever it is written, in
// print and in the editing layout. With the editing option the spaces a
// block opens with are typed text too, each with its place in the source,
// its width and its caret stop, and a paragraph of nothing but spaces
// shows them one by one.

installSizedStub();

const NO_BREAK = ' ';
const EM = ' ';
const THIN = ' ';
const IDEOGRAPHIC = '　';
const NARROW_NO_BREAK = ' ';
const SPACES = [NO_BREAK, EM, THIN, NARROW_NO_BREAK];

const typed = (markdown: string): ContentBlock[] => parseMarkdown(markdown, { editing: true });
const brief = (blocks: ContentBlock[]) => blocks.map((b) => [b.type, b.text, b.sourceMap]);

describe('a space that is not the ordinary one', () => {
  for (const read of [parseMarkdown, typed]) {
    const how = read === typed ? 'with the editing option' : 'in print';

    it(`opens a paragraph, a heading, a list item and a quotation ${how}`, () => {
      for (const s of SPACES) {
        expect(brief(read(`One.\n\n${s}two`))).toEqual([['paragraph', 'One.', [0, 1, 2, 3]], ['paragraph', `${s}two`, [6, 7, 8, 9]]]);
        expect(brief(read(`# ${s}Title`))).toEqual([['heading', `${s}Title`, [2, 3, 4, 5, 6, 7]]]);
        expect(brief(read(`- ${s}item`))).toEqual([['listItem', `${s}item`, [2, 3, 4, 5, 6]]]);
        expect(brief(read(`1. ${s}item`))).toEqual([['listItem', `${s}item`, [3, 4, 5, 6, 7]]]);
        expect(brief(read(`> ${s}quoted`))).toEqual([['blockquote', `${s}quoted`, [2, 3, 4, 5, 6, 7, 8]]]);
      }
    });

    it(`ends one ${how}`, () => {
      for (const s of SPACES) {
        expect(brief(read(`two${s}\n\nx`))[0]).toEqual(['paragraph', `two${s}`, [0, 1, 2, 3]]);
        expect(brief(read(`# Title${s}`))).toEqual([['heading', `Title${s}`, [2, 3, 4, 5, 6, 7]]]);
        expect(brief(read(`- item${s}`))).toEqual([['listItem', `item${s}`, [2, 3, 4, 5, 6]]]);
        expect(brief(read(`> q${s}`))).toEqual([['blockquote', `q${s}`, [2, 3]]]);
      }
    });

    it(`is a paragraph when a line holds nothing else ${how}`, () => {
      for (const s of SPACES) {
        expect(brief(read(`One.\n\n${s}\n\nThree`))).toEqual([['paragraph', 'One.', [0, 1, 2, 3]], ['paragraph', s, [6]], ['paragraph', 'Three', [9, 10, 11, 12, 13]]]);
      }
    });

    it(`stays behind the indentation of its line ${how}`, () => {
      expect(brief(read(`\t${NO_BREAK}two`))).toEqual([['paragraph', `${NO_BREAK}two`, [1, 2, 3, 4]]]);
      expect(brief(parseMarkdown(`  \t${NO_BREAK}two  \t `))).toEqual([['paragraph', `${NO_BREAK}two`, [3, 4, 5, 6]]]);
    });
  }

  it('is no indentation of a marker, nor what parts it from the text: the line is a paragraph', () => {
    const read = (markdown: string) => parseMarkdown(markdown).map((b) => [b.type, b.text]);
    for (const s of SPACES) {
      for (const line of [`${s}# Title`, `${s}- item`, `${s}1. item`, `#${s}Title`, `-${s}item`, `1.${s}item`, `-${s}[ ] task`]) {
        expect(read(line)).toEqual([['paragraph', line]]);
      }
    }
  });

  it('sets a line in print: at a paragraph\'s start, at its end and alone', () => {
    for (const s of SPACES) {
      const doc = build(`One.\n\n${s}two${s}\n\n${s}\n\n**bold** two${s}`, JUSTIFIED.config, false);
      expect(doc.blocks.map((b) => b.lines.map((l) => l.text))).toEqual([['One.'], [`${s}two${s}`], [s], [`bold two${s}`]]);
      expectCaretsInOrder(doc, 0, 4, 1);
    }
  });

  it('alone in a text, sets a line of the body', () => {
    const run = (text: string) => ({ text, bold: false, italic: false });
    const F = '10px Test';
    for (const s of SPACES) expect(measureRichBlock([run(s)], F, F, F, F, 200, 14).lines.map((l) => l.text)).toEqual([s]);
    expect(measureRichBlock([run(' \t\n')], F, F, F, F, 200, 14).lines).toEqual([]);
  });
});

describe('the ideographic space', () => {
  const read = (markdown: string) => parseMarkdown(markdown).map((b) => [b.type, b.text]);

  it('is indentation in print, where a line begins and where it ends, as it was', () => {
    expect(brief(parseMarkdown(`One.\n\n${IDEOGRAPHIC}${IDEOGRAPHIC}two${IDEOGRAPHIC}`))[1]).toEqual(['paragraph', 'two', [8, 9, 10]]);
    expect(read(`# ${IDEOGRAPHIC}Title${IDEOGRAPHIC}`)).toEqual([['heading', 'Title']]);
    expect(read(`- ${IDEOGRAPHIC}item${IDEOGRAPHIC}`)).toEqual([['listItem', `item${IDEOGRAPHIC}`]]);
    expect(read(`One.\n\n${IDEOGRAPHIC}\n\nThree`)).toEqual([['paragraph', 'One.'], ['paragraph', 'Three']]);
    expect(parseMarkdown(`One.\n\n${IDEOGRAPHIC}two`).some((b) => b.editing)).toBe(false);
  });

  it('indents a marker and parts it from the text, as it did', () => {
    expect(read(`${IDEOGRAPHIC}# Title`)).toEqual([['heading', 'Title']]);
    expect(read(`#${IDEOGRAPHIC}Title`)).toEqual([['heading', 'Title']]);
    expect(read(`${IDEOGRAPHIC}- item`)).toEqual([['listItem', 'item']]);
    expect(read(`-${IDEOGRAPHIC}item`)).toEqual([['listItem', 'item']]);
    expect(read(`1.${IDEOGRAPHIC}item`)).toEqual([['listItem', 'item']]);
  });

  it('stays inside a text', () => {
    expect(read(`第一回${IDEOGRAPHIC}甄士隱`)).toEqual([['paragraph', `第一回${IDEOGRAPHIC}甄士隱`]]);
  });

  it('is typed text with the editing option: where a block begins, where it ends and alone', () => {
    expect(brief(typed(`One.\n\n${IDEOGRAPHIC}two${IDEOGRAPHIC}`))[1]).toEqual(['paragraph', `${IDEOGRAPHIC}two${IDEOGRAPHIC}`, [6, 7, 8, 9, 10]]);
    expect(brief(typed(`# ${IDEOGRAPHIC}Title`))).toEqual([['heading', `${IDEOGRAPHIC}Title`, [2, 3, 4, 5, 6, 7]]]);
    expect(brief(typed(`- ${IDEOGRAPHIC}item`))).toEqual([['listItem', `${IDEOGRAPHIC}item`, [2, 3, 4, 5, 6]]]);
    expect(brief(typed(`One.\n\n${IDEOGRAPHIC}\n\nThree`))).toEqual([['paragraph', 'One.', [0, 1, 2, 3]], ['paragraph', IDEOGRAPHIC, [6]], ['paragraph', 'Three', [9, 10, 11, 12, 13]]]);
    expect(brief(typed(`One.\n\n ${IDEOGRAPHIC} `))[1]).toEqual(['paragraph', ` ${IDEOGRAPHIC} `, [6, 7, 8]]);
    // Before a marker it is indentation still, and the blocks are the
    // ones of print.
    expect(typed(`${IDEOGRAPHIC}# Title`).map((b) => [b.type, b.text])).toEqual([['heading', 'Title']]);
    expect(typed(`${IDEOGRAPHIC}- item`).map((b) => [b.type, b.text])).toEqual([['listItem', 'item']]);
  });

  it('has its width and its stop on the page', () => {
    const { config, a, b } = SETTINGS[3]!;
    for (const markdown of [`${b}\n\n${IDEOGRAPHIC}${a}`, `${b}\n\n${IDEOGRAPHIC}\n\n${a}`, `${b}\n\n${IDEOGRAPHIC}`]) {
      const doc = build(markdown, config);
      const at = b.length + 2;
      const before = stopAt(doc, at);
      const after = stopAt(doc, at + 1);
      expect(after.line).toBe(before.line);
      expect(after.at - before.at).toBeGreaterThan(1);
      expectCaretsInOrder(doc, 0, markdown.length, 1);
    }
  });
});

describe('the spaces a block opens with', () => {
  it('are indentation in print', () => {
    expect(brief(parseMarkdown('One.\n\n  two'))[1]).toEqual(['paragraph', 'two', [8, 9, 10]]);
    expect(brief(parseMarkdown('#  Title'))).toEqual([['heading', 'Title', [3, 4, 5, 6, 7]]]);
    expect(brief(parseMarkdown('-  item'))).toEqual([['listItem', 'item', [3, 4, 5, 6]]]);
    expect(brief(parseMarkdown('>  quoted'))).toEqual([['blockquote', 'quoted', [3, 4, 5, 6, 7, 8]]]);
    for (const markdown of ['One.\n\n  two', '#  Title', '-  item', '>  quoted']) expect(parseMarkdown(markdown).some((b) => b.editing)).toBe(false);
  });

  it('are typed text with the editing option, each with its place in the source', () => {
    expect(brief(typed('One.\n\n  two'))[1]).toEqual(['paragraph', '  two', [6, 7, 8, 9, 10]]);
    expect(typed('One.\n\n  two')[1]!.editing).toBe(true);
    // After the one space that belongs to the marker.
    expect(brief(typed('#  Title'))).toEqual([['heading', ' Title', [2, 3, 4, 5, 6, 7]]]);
    expect(brief(typed('-  item'))).toEqual([['listItem', ' item', [2, 3, 4, 5, 6]]]);
    expect(brief(typed('1.   item'))).toEqual([['listItem', '  item', [3, 4, 5, 6, 7, 8]]]);
    expect(brief(typed('- [ ]  task'))).toEqual([['listItem', ' task', [6, 7, 8, 9, 10]]]);
    expect(brief(typed('>  quoted'))).toEqual([['blockquote', ' quoted', [2, 3, 4, 5, 6, 7, 8]]]);
    expect(brief(typed('>  a\n>  b'))).toEqual([['blockquote', ' a b', [2, 3, 4, 8]]]);
  });

  it('stand before the marks of the text, each at its own place', () => {
    expect(brief(typed('  **b** c'))).toEqual([['paragraph', '  b c', [0, 1, 4, 7, 8]]]);
    expect(brief(typed('  \\- x'))).toEqual([['paragraph', '  - x', [0, 1, 3, 4, 5]]]);
  });

  it('a heading that ends in spaces keeps its places in print', () => {
    expect(brief(parseMarkdown('  ## Title   '))).toEqual([['heading', 'Title', [5, 6, 7, 8, 9]]]);
    expect(brief(typed('  ## Title'))).toEqual([['heading', 'Title', [5, 6, 7, 8, 9]]]);
  });

  it('what stands before a tab among them is indentation still, and so is what a later line of the block opens with', () => {
    expect(brief(typed('\t x'))).toEqual([['paragraph', ' x', [1, 2]]]);
    expect(brief(typed(' \t x'))).toEqual([['paragraph', ' x', [2, 3]]]);
    expect(brief(typed(' \tx'))).toEqual([['paragraph', 'x', [2]]]);
    expect(brief(typed('# \t x'))).toEqual([['heading', ' x', [3, 4]]]);
    expect(brief(typed('#  \tx'))).toEqual([['heading', 'x', [4]]]);
    expect(brief(typed('- \t x'))).toEqual([['listItem', ' x', [3, 4]]]);
    expect(brief(typed('-  \tx'))).toEqual([['listItem', 'x', [4]]]);
    expect(brief(typed('>\t\tq'))).toEqual([['blockquote', 'q', [3]]]);
    expect(brief(typed('>  \t q'))).toEqual([['blockquote', ' q', [4, 5]]]);
    // The places after it stay exact: the title's end and its attributes.
    const heading = typed('# \t**T**\t{style="x"}')[0]!;
    expect([heading.text, heading.sourceMap, heading.sourceEnd, heading.attrSources]).toEqual(['T', [5], 8, { style: { start: 17, end: 18 } }]);
    expect(parseMarkdown('# \t**T**\t{style="x"}')[0]).toMatchObject({ text: 'T', sourceMap: [5], sourceEnd: 8, attrSources: { style: { start: 17, end: 18 } } });
    expect(brief(typed('x\n  y'))).toEqual([['paragraph', 'x y', [0, 1, 4]]]);
    expect(typed('x\n  y')).toEqual(parseMarkdown('x\n  y'));
  });

  it('are the text of a paragraph that holds nothing else', () => {
    expect(brief(typed('One.\n\n   \n\nTwo'))).toEqual([['paragraph', 'One.', [0, 1, 2, 3]], ['paragraph', '   ', [6, 7, 8]], ['paragraph', 'Two', [11, 12, 13]]]);
    expect(brief(typed('One.\n\n '))).toEqual([['paragraph', 'One.', [0, 1, 2, 3]], ['paragraph', ' ', [6]]]);
    expect(typed('One.\n\n ')[1]).toMatchObject({ sourceStart: 6, sourceEnd: 7, editing: true });
    expect(brief(parseMarkdown('One.\n\n   \n\nTwo'))).toEqual([['paragraph', 'One.', [0, 1, 2, 3]], ['paragraph', 'Two', [11, 12, 13]]]);
  });

  it('a footnote\'s definition and a blank line are read as ever', () => {
    expect(typed('  [^n]: x\n\ny[^n]')).toEqual(parseMarkdown('  [^n]: x\n\ny[^n]'));
    expect(typed('One.\n\n\nTwo')).toEqual(typed('One.\n\n\nTwo'));
  });
});

const WRAPS = [
  { name: 'a paragraph', open: '' },
  { name: 'a heading', open: '## ' },
  { name: 'a list item', open: '- ' },
  { name: 'a quotation', open: '> ' },
];

describe('a space typed where a block begins, on the page', () => {
  for (const setting of SETTINGS) {
    for (const wrap of WRAPS) {
      it(`${setting.name}, ${wrap.name}: has a stop of its own and moves the text by its width`, () => {
        const { config, sign } = setting;
        const text = wrap.open === '' ? setting.long : setting.a;
        const markdown = `${setting.b}\n\n${wrap.open} ${text}\n\n${setting.b}`;
        const at = setting.b.length + 2 + wrap.open.length;
        const doc = build(markdown, config);
        const before = stopAt(doc, at);
        const after = stopAt(doc, at + 1);
        expect(after.line).toBe(before.line);
        const width = (after.at - before.at) * sign;
        expect(width).toBeGreaterThan(1);
        // The text starts where the space ends, a space further than
        // without it.
        const plain = build(`${setting.b}\n\n${wrap.open}${text}\n\n${setting.b}`, config);
        const first = stopAt(plain, at);
        expect(before.line).toBe(first.line);
        if (config.bodyText?.textAlign !== 'center') expect(before.at).toBeCloseTo(first.at, 6);
        // The point after it reads back as its offset, and the space is a
        // piece of a range.
        expect(caretAt(doc, after.caret.pageIndex, after.x, after.y)?.offset).toBe(at + 1);
        const [piece, ...rest] = rangeRects(doc, { start: at, end: at + 1 });
        expect(rest).toEqual([]);
        expect(setting.name === 'vertical' ? piece!.rect.height : piece!.rect.width).toBeCloseTo(width, 6);
        expectCaretsInOrder(doc, 0, markdown.length, sign);
        // It is a space of the page's text, as it is of the source.
        const block = doc.blocks.find((b) => b.lines[0]?.text.startsWith(' '))!;
        expect(block.lines[0]!.text.startsWith(` ${text.slice(0, 2)}`)).toBe(true);
        // The lines after the first hold the words they held without it.
        if (wrap.open === '') {
          const words = (d: typeof doc) => d.blocks[1]!.lines.map((l) => l.text.trim()).join(' ');
          expect(words(doc)).toBe(words(plain));
        }
      });
    }

    it(`${setting.name}: three of them are three stops, each as wide`, () => {
      const { config, sign } = setting;
      const markdown = `${setting.b}\n\n   ${setting.a}`;
      const doc = build(markdown, config);
      const at = setting.b.length + 2;
      const stops = [0, 1, 2, 3].map((k) => stopAt(doc, at + k));
      expect(new Set(stops.map((s) => s.line)).size).toBe(1);
      const one = (stops[1]!.at - stops[0]!.at) * sign;
      expect(one).toBeGreaterThan(1);
      expect((stops[2]!.at - stops[1]!.at) * sign).toBeCloseTo(one, 6);
      expect((stops[3]!.at - stops[2]!.at) * sign).toBeCloseTo(one, 6);
      expectCaretsInOrder(doc, 0, markdown.length, sign);
    });

    it(`${setting.name}: a paragraph of nothing but spaces shows them one by one`, () => {
      const { config, sign } = setting;
      const markdown = `${setting.a}\n\n   \n\n${setting.b}`;
      const doc = build(markdown, config);
      const at = setting.a.length + 2;
      const stops = [0, 1, 2, 3].map((k) => stopAt(doc, at + k));
      expect(new Set(stops.map((s) => s.line)).size).toBe(1);
      expect(stops[0]!.line).not.toBe(stopAt(doc, 0).line);
      for (let k = 1; k < 4; k++) expect((stops[k]!.at - stops[k - 1]!.at) * sign).toBeGreaterThan(1);
      expect(caretAt(doc, stops[2]!.caret.pageIndex, stops[2]!.x, stops[2]!.y)?.offset).toBe(at + 2);
      expect(blockAt(doc, stops[0]!.caret.pageIndex, stops[0]!.x, stops[0]!.y)).toMatchObject({ start: at, end: at + 3 });
      // The paragraph is as tall as an empty one.
      const empty = build(`${setting.a}\n\n\n\n${setting.b}`, config);
      const tall = (d: typeof doc) => d.blocks[1]!.lines.map((l) => [l.bbox.y, l.bbox.height]);
      if (setting.name !== 'vertical') expect(tall(doc)).toEqual(tall(empty));
      expectCaretsInOrder(doc, 0, markdown.length, sign);
    });

    it(`${setting.name}: Enter and then a space leave the caret one space in`, () => {
      const { config, sign } = setting;
      const markdown = `${setting.a}\n\n `;
      const doc = build(markdown, config);
      const at = setting.a.length + 2;
      const before = stopAt(doc, at);
      const after = stopAt(doc, at + 1);
      expect(after.line).toBe(before.line);
      expect((after.at - before.at) * sign).toBeGreaterThan(1);
      // The empty paragraph's caret is where it was before the space.
      expect(stopAt(build(`${setting.a}\n\n`, config), at).at).toBeCloseTo(before.at, 6);
    });
  }

  it('sets the lines of a paragraph that keeps nothing else as without the space, a space further in', () => {
    const { config, long } = JUSTIFIED;
    const doc = build(` ${long}`, config);
    const plain = build(long, config, false);
    expect(doc.blocks[0]!.lines.slice(1).map((l) => [l.text, l.bbox])).toEqual(plain.blocks[0]!.lines.slice(1).map((l) => [l.text, l.bbox]));
    expect(doc.blocks[0]!.lines[0]!.text).toBe(` ${plain.blocks[0]!.lines[0]!.text}`);
  });

  it('keeps the spaces typed after it and at the block\'s end', () => {
    const markdown = '  **b**  c ';
    const doc = build(markdown, JUSTIFIED.config);
    expect(doc.blocks[0]!.lines[0]!.text).toBe('  b  c');
    const stops = Array.from({ length: markdown.length + 1 }, (_, k) => stopAt(doc, k).at);
    // Two spaces, the opening mark, the letter, the closing mark, two
    // spaces, the letter, the space that hangs.
    const steps = stops.slice(1).map((x, k) => x - stops[k]! > 1);
    expect(steps).toEqual([true, true, false, false, true, false, false, true, true, true, true]);
  });

  it('lays a text that opens no block with a space out as without the change', () => {
    const markdown = `# ${JUSTIFIED.a}\n\n${JUSTIFIED.long}  \n\n- ${JUSTIFIED.b}\n\n\n\n> ${JUSTIFIED.a} `;
    const lines = (d: ReturnType<typeof build>) => d.blocks.map((b) => b.lines.map((l) => [l.text, l.bbox, l.hangingSpaces]));
    expect(lines(build(markdown, JUSTIFIED.config)).flat().some(([text]) => (text as string).includes(NO_BREAK))).toBe(false);
  });
});
