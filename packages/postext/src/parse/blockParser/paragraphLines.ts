// Paragraphs: the run of lines up to the next blank line or block start.
// Part of parseBlocks (blockParser.ts), split out of its loop in #1276.
import type { ParseState } from './parseState.js';
import type { ContentBlock } from '../types.js';
import { HEADING_RE, LIST_ITEM_RE, isFenceLine, FOOTNOTE_DEF_RE, INTERRUPTING_MATH_SINGLE_RE, BLOCK_MATH_FENCE_RE } from '../blockParser.js';
import { codeFenceOpen } from '../codeFence.js';
import { typedEnd, typedLine, typedOnBlankLine } from '../editing.js';
import { trimLine } from '../edges.js';
import { parseAttrBlobStrict } from '../attrs.js';
import { parseGivenBreaks, type GivenLineBreak } from '../../measure/breaks/givenBreaks.js';
import { endsInSpaceBreak } from './verse.js';

const TRAILING_ATTRS_RE = /(?:\s|^)\{([^{}]+)\}\s*$/;

/** What createParagraphLines takes from around the loop. */
export interface ParagraphLinesDeps {
  parse: ParseState;
  fences: boolean;
  blocks: ContentBlock[];
  rawLines: string[];
  lineOffsets: number[];
  lineEndOffset: (k: number) => number;
  breakingRun: (lines: readonly string[], srcStart: number, srcEnd: number, lineFeedAfter?: boolean, quoted?: boolean, spaced?: readonly boolean[]) => ReturnType<(raw: string, srcStart: number, srcEnd: number, hardBreaks?: boolean, report?: boolean, icons?: boolean) => { text: string; spans: ContentBlock["spans"]; sourceMap: number[]; }> & { literalBreaks?: ContentBlock["literalBreaks"]; };
  isPageFenceLine: (pl: string) => boolean;
  hasClosingFence: (k: number) => boolean;
  /** `ParseOptions.editing` (see `parse/editing.ts`). */
  editing?: boolean;
  /** Under `ParseOptions.gfm` (#1950): whether line `k` opens a block of
   *  GitHub-flavoured Markdown that ends the paragraph (a thematic break,
   *  a pipe table). */
  gfmInterrupts?: (k: number) => boolean;
  /** `ParseOptions.spaceBreaks` (#2431). */
  spaceBreaks?: boolean;
}

export function createParagraphLines(deps: ParagraphLinesDeps) {
  const {
    parse, fences, blocks, rawLines, lineOffsets, lineEndOffset, breakingRun, isPageFenceLine,
    hasClosingFence, editing, gfmInterrupts, spaceBreaks
  } = deps;
  /** Reads a paragraph. */
  const parseParagraph = (): void => {
    // Paragraph — collect consecutive non-blank, non-special lines. The first
    // line is always taken (it may itself be an unknown `:::name` or a stray
    // `:::` that fell through); after that, any fence line ends the run so a
    // directive or container fence glued under a paragraph is not swallowed.
    const paraLines: string[] = [];
    // Which of them end in two spaces or more (#2431).
    const spaced: boolean[] = [];
    const startIdx = parse.i;
    let lastIdx = parse.i;
    while (parse.i < rawLines.length) {
      const rawLine = rawLines[parse.i]!;
      const pl = trimLine(rawLine);
      if (pl === '') {
        // The spaces typed on the empty line a forced break opens are the
        // paragraph's (#1809); the line is still the blank one after it.
        const spaces = editing && paraLines.length > 0 && paraLines[paraLines.length - 1]!.endsWith('\\') ? typedOnBlankLine(rawLine) : '';
        if (spaces !== '') {
          paraLines.push(spaces);
          spaced.push(false);
          lastIdx = parse.i;
        }
        break;
      }
      if (pl.match(HEADING_RE) || pl.startsWith('>') || rawLine.match(LIST_ITEM_RE)) break;
      if (parse.i > startIdx && (isFenceLine(pl) || isPageFenceLine(pl))) break;
      // A code fence interrupts the paragraph (#624).
      if (parse.i > startIdx && fences && codeFenceOpen(rawLine)) break;
      // A footnote definition opens a paragraph of its own.
      if (parse.i > startIdx && FOOTNOTE_DEF_RE.test(pl)) break;
      // So do a thematic break and a pipe table (#1950).
      if (parse.i > startIdx && gfmInterrupts?.(parse.i)) break;
      // A display formula on its own line interrupts the paragraph, blank
      // line or not: the text before it is a paragraph that leads into it,
      // the text right after it continues that paragraph (EF-85). Only a
      // whole display: one formula on the line, or a `$$` fence closed
      // before the next blank line.
      if (
        parse.i > startIdx
        && (INTERRUPTING_MATH_SINGLE_RE.test(rawLine) || (BLOCK_MATH_FENCE_RE.test(rawLine) && hasClosingFence(parse.i)))
      ) {
        parse.interruptingDisplayAt = parse.i;
        break;
      }
      // The spaces a paragraph opens with are typed text in the editing
      // layout (#1805); a footnote's definition opens with its marker. So
      // are the ones a line begins with after a forced break (#1809).
      const opens = paraLines.length === 0 ? !FOOTNOTE_DEF_RE.test(pl) : paraLines[paraLines.length - 1]!.endsWith('\\');
      paraLines.push(editing ? typedLine(rawLine, opens) : pl);
      spaced.push(spaceBreaks === true && endsInSpaceBreak(rawLine));
      lastIdx = parse.i;
      parse.i++;
    }
    if (paraLines.length > 0) {
      // The spaces after a `\\` that ends the paragraph are typed (#1809).
      if (editing && lastIdx === parse.i - 1 && paraLines[paraLines.length - 1]!.endsWith('\\')) {
        const opens = paraLines.length === 1 ? !FOOTNOTE_DEF_RE.test(trimLine(rawLines[lastIdx]!)) : paraLines[paraLines.length - 2]!.endsWith('\\');
        paraLines[paraLines.length - 1] = typedLine(rawLines[lastIdx]!, opens, true);
      }
      let srcStart = lineOffsets[startIdx]!;
      // `[^id]: text`: the definition of a footnote. The marker is left out
      // of the text, which starts past it.
      const def = FOOTNOTE_DEF_RE.exec(paraLines[0]!);
      if (def) {
        paraLines[0] = paraLines[0]!.slice(def[0].length);
        srcStart += rawLines[startIdx]!.indexOf(def[0]) + def[0].length;
      }
      let srcEnd = lineEndOffset(lastIdx);
      let givenBreaks: GivenLineBreak[] | undefined;
      if (paraLines.length > 0) {
        const lastLine = paraLines[paraLines.length - 1]!;
        const tm = TRAILING_ATTRS_RE.exec(lastLine);
        if (tm) {
          const parsed = parseAttrBlobStrict(tm[1]!);
          const breaksToken = parsed?.find((t) => t.key === 'breaks');
          if (breaksToken?.value) {
            const brks = parseGivenBreaks(breaksToken.value);
            if (brks) {
              givenBreaks = brks;
              const prefix = lastLine.slice(0, tm.index);
              if (prefix.trim() === '' && paraLines.length > 1) {
                paraLines.pop();
                spaced.pop();
                lastIdx--;
                srcEnd = lineEndOffset(lastIdx);
              } else {
                paraLines[paraLines.length - 1] = prefix;
                srcEnd -= lastLine.length - prefix.length;
              }
            }
          }
        }
      }
      const mapping = breakingRun(paraLines, srcStart, srcEnd, lastIdx + 1 < rawLines.length, false, spaceBreaks ? spaced : undefined);
      blocks.push({
        type: 'paragraph',
        text: mapping.text,
        spans: mapping.spans,
        ...(mapping.literalBreaks ? { literalBreaks: mapping.literalBreaks } : {}),
        ...(givenBreaks ? { givenBreaks } : {}),
        ...(startIdx === parse.lastDisplayEnd + 1 && !def ? { continuesParagraph: true } : {}),
        ...(def ? { footnoteDef: def[1]! } : {}),
        ...typedEnd(editing, mapping.text, srcStart, srcEnd, lineOffsets[lastIdx + 1]),
        sourceMap: mapping.sourceMap,
      });
    }
  };
  return { parseParagraph };
}
