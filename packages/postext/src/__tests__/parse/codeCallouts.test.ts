import { describe, expect, it } from 'vitest';
import { parseMarkdown } from '../../parse/index.js';
import { readLineMarkers } from '../../parse/codeCallouts/markers.js';

const md = [
  '```java {#lst:point callouts}',
  'public record Point(int x, int y) {        // <1>',
  '  if (x < 0) throw new X(); // check <2>',
  '  static Point origin() { return null; } // <3> <4>',
  '  List<1> keep; \\<1>',
  '}',
  '```',
  '',
  '1. A record.',
  '2. A check.',
  '3. A factory.',
  '',
  'See :conum[2] and :conum[3].',
].join('\n');

describe('code callouts (#2010)', () => {
  it('reads markers out of the code and binds the list after the listing', () => {
    const blocks = parseMarkdown(md);
    const code = blocks.find((b) => b.type === 'code')!;
    expect(code.code!.lines).toEqual([
      'public record Point(int x, int y) {',
      '  if (x < 0) throw new X(); // check',
      '  static Point origin() { return null; }',
      '  List<1> keep; <1>',
      '}',
    ]);
    expect(code.code!.callouts!.markers).toEqual([
      { line: 0, numbers: [1] }, { line: 1, numbers: [2] }, { line: 2, numbers: [3, 4] },
    ]);
    expect(code.code!.callouts!.id).toBe('lst:point');
    // Each kept character maps to its source character.
    const src = md;
    for (let i = 0; i < code.text.length; i++) {
      if (code.text[i] === '\n') continue;
      expect(src[code.sourceMap[i]!]).toBe(code.text[i]);
    }
    const items = blocks.filter((b) => b.codeCalloutItem);
    expect(items.map((b) => b.codeCalloutItem!.number)).toEqual([1, 2, 3]);
    expect(code.code!.callouts!.problems).toEqual([{ problem: 'missingItem', number: 4 }]);
    expect(code.anchorMarks!.map((a) => a.anchorId)).toEqual(['lst:point', 'lst:point-1', 'lst:point-2', 'lst:point-3', 'lst:point-4']);
    const prose = blocks[blocks.length - 1]!;
    const conums = prose.spans.filter((s) => s.chip?.conum);
    expect(conums.map((s) => s.links?.[0]?.href)).toEqual(['#lst:point-2', '#lst:point-3']);
  });

  it('leaves listings without the attribute as written', () => {
    const blocks = parseMarkdown('```cpp\nvector<int> v; // <1>\n```');
    expect(blocks[0]!.code!.lines).toEqual(['vector<int> v; // <1>']);
    expect(blocks[0]!.code!.callouts).toBeUndefined();
  });

  it('reads every listing when the book turns callouts on', () => {
    const blocks = parseMarkdown('```py\nx = 1  # <.>\ny = 2  # <.>\n```', { codeCallouts: { enabled: true, stripComment: true } });
    expect(blocks[0]!.code!.lines).toEqual(['x = 1', 'y = 2']);
    expect(blocks[0]!.code!.callouts!.markers.map((m) => m.numbers)).toEqual([[1], [2]]);
    expect(blocks[0]!.code!.callouts!.problems).toEqual([{ problem: 'noList' }]);
  });

  it('places markers from the fence', () => {
    const blocks = parseMarkdown('```json {callouts="2,4-5"}\n{\n  "a": 1,\n  "b": [\n    2,\n    3]\n}\n```\n\n1. One.\n2. Two.');
    expect(blocks[0]!.code!.callouts!.markers).toEqual([{ line: 1, numbers: [1] }, { line: 3, numbers: [2], lastLine: 4 }]);
    expect(blocks[0]!.code!.lines[1]).toBe('  "a": 1,');
    expect(blocks.find((b) => b.codeCalloutItem?.number === 2)!.codeCalloutItem!.lines).toEqual([3, 4]);
  });

  it('reads each marker form', () => {
    expect(readLineMarkers('x = 1 // <1>', true, undefined, 'js')).toEqual({ keep: 5, marks: ['1'] });
    expect(readLineMarkers('x = 1 // <1>', false, undefined, 'js')).toEqual({ keep: 8, marks: ['1'] });
    expect(readLineMarkers('<a/> <!--1--> <!--2-->', true)).toEqual({ keep: 4, marks: ['1', '2'] });
    expect(readLineMarkers('int x; /* <3> */', true, undefined, 'c')).toEqual({ keep: 6, marks: ['3'] });
    expect(readLineMarkers('x: 1  # (1)!', true, undefined, 'yaml')).toEqual({ keep: 4, marks: ['1'] });
    expect(readLineMarkers('x: 1  # the x (2)', true, undefined, 'yaml')).toEqual({ keep: 13, marks: ['2'] });
    expect(readLineMarkers('f(1)', true, undefined, 'js')).toBeUndefined();
    expect(readLineMarkers('vector<1>', true, undefined, 'cpp')).toBeUndefined();
    expect(readLineMarkers("url = 'http://x' -- <1>", true, undefined, 'sql')).toEqual({ keep: 16, marks: ['1'] });
    expect(readLineMarkers('x = 1 % <1>', true, '%')).toEqual({ keep: 5, marks: ['1'] });
    expect(readLineMarkers('echo hi <1>', true, undefined, 'bash')).toEqual({ keep: 7, marks: ['1'] });
  });

  it('reads the end-of-line comments of more languages (#2140)', () => {
    expect(readLineMarkers('x = 5 ! <1>', true, undefined, 'fortran')).toEqual({ keep: 5, marks: ['1'] });
    expect(readLineMarkers('let x = 5 " <1>', true, undefined, 'vim')).toEqual({ keep: 9, marks: ['1'] });
    expect(readLineMarkers('x =: 5 NB. <1>', true, undefined, 'j')).toEqual({ keep: 6, marks: ['1'] });
    expect(readLineMarkers('5 CONSTANT x \\ <1>', true, undefined, 'forth')).toEqual({ keep: 12, marks: ['1'] });
    expect(readLineMarkers('x 5 def % <1>', true, undefined, 'postscript')).toEqual({ keep: 7, marks: ['1'] });
    expect(readLineMarkers('key = 1 ; <1>', true, undefined, 'ini')).toEqual({ keep: 7, marks: ['1'] });
    expect(readLineMarkers('key = 1 # <1>', true, undefined, 'ini')).toEqual({ keep: 7, marks: ['1'] });
  });

  it('drops the comment that holds only the markers when the opener comes earlier too (#2140)', () => {
    // `"` opens a Vimscript string as well as a comment.
    expect(readLineMarkers('let s = "a b" " <1>', true, undefined, 'vim')).toEqual({ keep: 13, marks: ['1'] });
    // A note in a comment stays; the empty comment after it goes.
    expect(readLineMarkers('x = 1 // note // <1>', true, undefined, 'js')).toEqual({ keep: 13, marks: ['1'] });
    expect(readLineMarkers('x = 1 // note <1>', true, undefined, 'js')).toEqual({ keep: 13, marks: ['1'] });
  });
});
