import { describe, it, expect, afterEach } from 'vitest';
import { parseMarkdown, parseMarkdownWithIssues } from '../../parse/blockParser.js';
import { BREAK_PLACEHOLDER } from '../../parse/inlineFormatting.js';
import { useWasmMarkdownParser } from '../../parse/wasm/abi.js';
import { endsInSpaceBreak } from '../../parse/blockParser/verse.js';
import { codeParseOptions } from '../../pipeline/code/codeBlocks.js';
import { resolveAllConfig } from '../../pipeline/config.js';
import { literalBreaksFor } from '../../pipeline/text/hardBreaks.js';

const on = { gfm: true, spaceBreaks: true };
const B = BREAK_PLACEHOLDER;

/** Each character of the block's text against the source it maps to. */
function mapped(md: string, i = 0, options = on) {
  const b = parseMarkdown(md, options)[i]!;
  return { text: b.text, at: b.sourceMap.map((o) => md[o] ?? '∅') };
}

describe('two trailing spaces as a forced break (#2431)', () => {
  afterEach(() => useWasmMarkdownParser(true));

  it('reads a line ending in two spaces or more, after text', () => {
    expect(endsInSpaceBreak('Title  ')).toBe(true);
    expect(endsInSpaceBreak('Title    ')).toBe(true);
    expect(endsInSpaceBreak('Title ')).toBe(false);
    expect(endsInSpaceBreak('Title\t  ')).toBe(false);
    expect(endsInSpaceBreak('   ')).toBe(false);
  });

  it('breaks a paragraph after each such line, as a backslash does', () => {
    const md = 'A Long Title  \nJane Doe   \nDecember 2026';
    for (const wasm of [true, false]) {
      useWasmMarkdownParser(wasm);
      const p = parseMarkdown(md, on)[0]!;
      expect(p.text).toBe(`A Long Title${B}Jane Doe${B}December 2026`);
      expect(parseMarkdown('A Long Title\\\nJane Doe\\\nDecember 2026', on)[0]!.text).toBe(p.text);
    }
  });

  it('maps the break to the spaces it stands for, every letter to its own', () => {
    const md = 'one  \ntwo';
    const m = mapped(md);
    expect(m.text).toBe(`one${B}two`);
    expect(parseMarkdown(md, on)[0]!.sourceMap).toEqual([0, 1, 2, 3, 6, 7, 8]);
    const crlf = mapped('one  \r\ntwo');
    expect(crlf.at).toEqual(['o', 'n', 'e', ' ', 't', 'w', 'o']);
  });

  it('breaks a quotation the same way, in both parsers', () => {
    const md = '> first  \n> second';
    for (const wasm of [true, false]) {
      useWasmMarkdownParser(wasm);
      const q = parseMarkdown(md, on)[0]!;
      expect(q.type).toBe('blockquote');
      expect(q.text).toBe(`first${B}second`);
      expect(q.sourceMap[5]).toBe(7);
    }
  });

  it('keeps the TypeScript and Rust readings of a whole text equal', () => {
    const md = '# Paper\n\nAuthor One  \nAuthor Two  \n\nBody text that *runs*  \non. Last  \n\n> quote  \n> more\n\n- item  \n- next\n';
    useWasmMarkdownParser(false);
    const ts = parseMarkdownWithIssues(md, on);
    useWasmMarkdownParser(true);
    const wasm = parseMarkdownWithIssues(md, on);
    expect(JSON.stringify(wasm)).toBe(JSON.stringify(ts));
    expect(ts.blocks[1]!.text).toBe(`Author One${B}Author Two`);
    expect(ts.blocks[2]!.text).toBe(`Body text that runs${B}on. Last`);
  });

  it('breaks nothing at the end of a block, nor with one space', () => {
    expect(parseMarkdown('end  \n\nnext', on)[0]!.text).toBe('end');
    expect(parseMarkdown('one \ntwo', on)[0]!.text).toBe('one two');
  });

  it('is off without GitHub-flavoured Markdown or with the option off', () => {
    const md = 'one  \ntwo';
    expect(parseMarkdown(md, { gfm: true })[0]!.text).toBe('one two');
    expect(parseMarkdown(md, { gfm: false, spaceBreaks: true })[0]!.text).toBe('one two');
    expect(codeParseOptions(resolveAllConfig({}))?.spaceBreaks).toBe(true);
    expect(codeParseOptions(resolveAllConfig({ markdown: { trailingSpaceBreaks: false } }))?.spaceBreaks).toBeUndefined();
    expect(codeParseOptions(resolveAllConfig({ markdown: { compat: 'none' } }))?.spaceBreaks).toBeUndefined();
  });

  it('joins the lines with a space under bodyText.hardLineBreaks: false', () => {
    const blocks = parseMarkdown('one  \ntwo', on);
    const literal = literalBreaksFor(blocks, resolveAllConfig({ bodyText: { hardLineBreaks: false } }));
    expect(literal[0]!.text).toBe('one two');
  });

  it('gives every typed character a place in the editing layout', () => {
    const md = 'one  \ntwo';
    const p = parseMarkdown(md, { ...on, editing: true })[0]!;
    expect(p.text).toBe(`one${B}two`);
    expect(p.sourceMap).toEqual([0, 1, 2, 3, 6, 7, 8]);
  });
});
