import { describe, expect, it } from 'vitest';
import { LIST_ITEM_RE, ORDERED_LIST_ITEM_RE, TASK_ITEM_RE, parseMarkdownWithIssues } from '../../parse/blockParser.js';
import { codeFenceOpen } from '../../parse/codeFence.js';
import { mayHaveCodeFences } from '../../bundle/configVersion/contentChecks.js';

// A source saved with CRLF line endings (#1785): Notepad, PowerShell's `>`,
// a git checkout with core.autocrlf. It must read as its LF copy does.
const LF = [
  '# A heading {#top}',
  '',
  'A paragraph',
  'that wraps, with `code` and $x^2$.',
  '',
  '- first',
  '- second',
  '  1. nested one',
  '  2. nested two',
  '',
  '1. one',
  '2. two',
  '',
  '- [ ] open task',
  '- [x] done task',
  '',
  '> a quote',
  '> on two lines',
  '',
  '```js title="x.js"',
  'const x = 1;',
  '',
  'const y = 2;',
  '```',
  '',
  '~~~',
  'tilde fence',
  '~~~',
  '',
  ':::callout{title="Note"}',
  'Inside the box.',
  ':::',
  '',
  ':::paragraphs{style="verse"}',
  'A line of verse',
  'and another',
  ':::',
  '',
  '$$',
  'x^2 + y^2',
  '$$',
  '',
  '| a | b |',
  '|---|---|',
  '| 1 | 2 |',
  '',
  'Ends here.[^n] :index[term]',
  '',
  '[^n]: The note.',
  '',
].join('\n');

const CRLF = LF.replace(/\n/g, '\r\n');

/** The CRLF offset of an LF offset: one more per line feed before it. */
function crlfOffset(o: number): number {
  let n = 0;
  for (let i = 0; i < o && i < LF.length; i++) if (LF[i] === '\n') n++;
  return o + n;
}

type Json = null | boolean | number | string | Json[] | { [k: string]: Json };

/** The parse with every source offset moved to the CRLF copy, so the two
 *  parses compare equal when the CRLF one points at the same characters. */
function asCrlf(value: Json, key = ''): Json {
  if (Array.isArray(value)) return /sourceMap|lineStarts|sourceOffsets/.test(key) ? value.map((o) => crlfOffset(o as number)) : value.map((v) => asCrlf(v, key));
  // Inline code ranges are source offsets too.
  if (key === 'inlineCode' && value && typeof value === 'object') {
    const r = value as { start: number; end: number };
    return { start: crlfOffset(r.start), end: crlfOffset(r.end) };
  }
  if (value && typeof value === 'object') {
    const out: { [k: string]: Json } = {};
    for (const [k, v] of Object.entries(value)) {
      out[k] = typeof v === 'number' && /^(sourceStart|sourceEnd|textStart|textEnd|headingSource|anchor)$/.test(k) ? crlfOffset(v) : asCrlf(v, k);
    }
    return out;
  }
  return value;
}

describe('CRLF sources (#1785)', () => {
  const lf = parseMarkdownWithIssues(LF);
  const crlf = parseMarkdownWithIssues(CRLF);

  it('reads the same blocks as the LF copy', () => {
    expect(crlf.blocks.map((b) => b.type)).toEqual(lf.blocks.map((b) => b.type));
    expect(crlf.blocks.filter((b) => b.type === 'listItem')).toHaveLength(8);
    expect(crlf.blocks.some((b) => b.type === 'code')).toBe(true);
    const strip = (blocks: typeof lf.blocks) => JSON.parse(JSON.stringify(blocks, (k, v) => (/source|start$|end$|anchor|lineStarts|sourceMap/i.test(k) ? undefined : v)));
    expect(strip(crlf.blocks)).toEqual(strip(lf.blocks));
    expect(JSON.stringify(crlf.blocks)).not.toContain('\\r');
  });

  it('keeps every offset pointing into the CRLF source', () => {
    const moved = asCrlf(JSON.parse(JSON.stringify(lf)) as Json) as unknown as typeof lf;
    // A wrapped line's joining space maps to its line break: "\n" in the LF
    // copy, the "\n" of "\r\n" in the CRLF one.
    const breakFix = (o: number) => (CRLF[o] === '\r' ? o + 1 : o);
    for (const b of moved.blocks) b.sourceMap = b.sourceMap.map(breakFix);
    for (const b of crlf.blocks) b.sourceMap = b.sourceMap.map(breakFix);
    expect(crlf).toEqual(moved);
  });
});

describe('index marks keep container attribute sources (#1785)', () => {
  it.each(['\n', '\r\n'])('remaps every code line after inline marks with %j endings', (sep) => {
    const md = ['Start :index[here] 🦉.', '', '```js {title="Line"}', 'return true;', '', 'next();', '```'].join(sep);
    const block = parseMarkdownWithIssues(md).blocks.find((b) => b.type === 'code')!;
    const start = md.indexOf('return true;');
    expect(block.code!.lineStarts).toEqual([start, start + 'return true;'.length + sep.length, md.indexOf('next();')]);
    expect(block.code!.lineStarts[0]).toBe(block.sourceMap[0]);
  });

  it('maps a container attribute back past an earlier :index mark', () => {
    const md = 'A :index[mark] here.\n\n:::paragraphs{style="verse"}\nA line\n:::\n';
    const start = parseMarkdownWithIssues(md).blocks.find((b) => b.type === 'containerStart')!;
    const range = start.containerAttrSources!.style!;
    expect(md.slice(range.sourceStart, range.sourceEnd)).toBe('verse');
  });
});

describe('line patterns on a CRLF line (#1785)', () => {
  it('read the line without its carriage return', () => {
    expect(LIST_ITEM_RE.exec('- item\r')?.[3]).toBe('item');
    expect(ORDERED_LIST_ITEM_RE.exec('2. item\r')?.[4]).toBe('item');
    expect(TASK_ITEM_RE.exec('- [x] item\r')?.[4]).toBe('item');
    expect(codeFenceOpen('```js\r')).toEqual({ indent: 0, marker: '```', info: 'js' });
  });

  it('finds a code fence in CRLF content before the configuration is migrated', () => {
    expect(mayHaveCodeFences('Text\r\n\r\n```js\r\nx\r\n```\r\n')).toBe(true);
  });
});
