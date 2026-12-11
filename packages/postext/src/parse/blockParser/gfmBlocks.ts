// GitHub-flavoured Markdown at the start of a block (#1950): link
// reference definitions (left out), thematic breaks, pipe tables and
// images alone on their line. Part of parseBlocks (blockParser.ts), read
// only under `ParseOptions.gfm`.
import type { LineScan, StepJump } from './lineScan.js';
import type { ParseState } from './parseState.js';
import type { ContentBlock } from '../types.js';
import type { LinkDefinition } from '../gfm/types.js';
import { isThematicBreak } from '../gfm/breaks.js';
import { opensPipeTable, readPipeTable, isTableCaptionLine } from '../gfm/tables.js';
import { blockImageOf } from '../gfm/images.js';
export { collectLinkDefinitions } from '../gfm/links.js';

/** What createGfmBlocks takes from around the loop. */
export interface GfmBlocksDeps {
  parse: ParseState;
  blocks: ContentBlock[];
  rawLines: string[];
  lineOffsets: number[];
  lineEndOffset: (k: number) => number;
  /** The text's link reference definitions, and their lines. */
  defs: { defs: Map<string, LinkDefinition>; lines: Set<number> };
}

export function createGfmBlocks(deps: GfmBlocksDeps) {
  const { parse, blocks, rawLines, lineOffsets, lineEndOffset, defs } = deps;

  /** Reads a definition, break, table or image; `continue` once read. */
  const parseGfmBlock = (lineScan: LineScan): StepJump => {
    const { line, trimmed } = lineScan;
    const i = parse.i;
    // A definition prints nothing: its links read it.
    if (defs.lines.has(i)) {
      parse.i++;
      return 'continue';
    }
    if (isThematicBreak(line)) {
      blocks.push({
        type: 'directive',
        text: '',
        spans: [],
        directiveName: 'space',
        directiveAttrs: {},
        gfm: { construct: 'break' },
        sourceStart: lineOffsets[i]!,
        sourceEnd: lineEndOffset(i),
        sourceMap: [],
      });
      parse.i++;
      return 'continue';
    }
    const table = readPipeTable(rawLines, i, defs.defs);
    if (table) {
      blocks.push({
        type: 'resourceBlock',
        text: '',
        spans: [],
        resourceId: table.resource.id,
        gfm: { construct: 'table', resource: table.resource },
        sourceStart: lineOffsets[table.startLine]!,
        sourceEnd: lineEndOffset(table.endLine - 1),
        sourceMap: [],
      });
      parse.i = table.endLine;
      return 'continue';
    }
    const image = blockImageOf(trimmed, defs.defs);
    if (image) {
      blocks.push({
        type: 'resourceBlock',
        text: '',
        spans: [],
        resourceId: image.id,
        gfm: image,
        sourceStart: lineOffsets[i]!,
        sourceEnd: lineEndOffset(i),
        sourceMap: [],
      });
      parse.i++;
      return 'continue';
    }
    return undefined;
  };

  /** Whether line `k` ends the paragraph above it: a thematic break, a
   *  pipe table's header or its caption line. */
  const gfmInterrupts = (k: number): boolean => {
    const line = rawLines[k]!;
    return isThematicBreak(line) || opensPipeTable(rawLines, k) || (isTableCaptionLine(line) && (opensPipeTable(rawLines, k + 1) || (rawLines[k + 1]?.trim() === '' && opensPipeTable(rawLines, k + 2))));
  };

  return { parseGfmBlock, gfmInterrupts };
}
