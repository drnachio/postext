/**
 * Multi-chapter Rayon parallel Markdown pre-parser over the native N-API
 * engine (`prs_parse_chapters_batch`, #2409).
 *
 * When `postext-native` is active, parses all eligible chapters of a book in
 * parallel across CPU cores in a single native call, then decodes each arena
 * with the exact same decoder and post-passes as sequential `parseBlocksWasm`
 * so the output is 100% bit-exact regardless of thread count.
 */

import { getNativeBatchExports } from '../../knuthPlass/wasm/engine.js';
import type { ContentBlock, ParseIssue, ParseOptions } from '../types.js';
import { blankSectionBreaks } from '../blockParser/sectionBreaks.js';
import { conditionsPass, extractIndexMarks } from '../indexMarks.js';
import { OPT_EDITING, OPT_INDENTED_CODE, encodeOptions, stats } from './abi.js';
import { decodeNativeParsedChapter, type WasmParseResult } from './index.js';

export type ParseMemoTable = Map<string, Map<string, { blocks: ContentBlock[]; issues: ParseIssue[] }>>;

/**
 * Parses all eligible uncached chapters in parallel via native Rayon threads
 * and populates `memos`. No-op when running on WebAssembly or < 2 chapters.
 */
export function prewarmChaptersNative(
  sources: readonly string[],
  optionsFor: (source: string) => ParseOptions | undefined,
  optionsKey: (options: ParseOptions | undefined) => string,
  memos: ParseMemoTable,
  finish: (wasm: WasmParseResult, cleanMd: string, options: ParseOptions | undefined) => { blocks: ContentBlock[]; issues: ParseIssue[] },
  threads?: number,
): number {
  if (sources.length < 2) return 0;
  const native = getNativeBatchExports();
  if (!native) return 0;

  const eligibleSources: string[] = [];
  const eligibleClean: string[] = [];
  const eligibleOptions: (ParseOptions | undefined)[] = [];
  const eligibleKeys: string[] = [];
  const eligibleFlags: number[] = [];

  for (let i = 0; i < sources.length; i++) {
    const source = sources[i]!;
    const options = optionsFor(source);
    const key = optionsKey(options);
    if (memos.get(key)?.has(source)) continue;
    const optFlags = encodeOptions(options);
    if ((optFlags & (OPT_EDITING | OPT_INDENTED_CODE)) !== 0) continue;
    const markdown = blankSectionBreaks(source);
    const read = conditionsPass(markdown, options);
    if (read.toOriginal) continue;
    const marks = extractIndexMarks(read.text, { fences: options?.fences !== false });
    if (marks) continue;
    eligibleSources.push(source);
    eligibleClean.push(markdown);
    eligibleOptions.push(options);
    eligibleKeys.push(key);
    eligibleFlags.push(optFlags);
  }

  if (eligibleClean.length < 2) return 0;

  const flagArr = new Uint32Array(eligibleFlags);
  const rawResults = native.prs_parse_chapters_batch(eligibleClean, flagArr, threads);
  let stored = 0;
  for (let i = 0; i < rawResults.length; i++) {
    const ch = rawResults[i];
    if (!ch) {
      stats.chaptersFallback++;
      continue;
    }
    const cleanMd = eligibleClean[i]!;
    const opts = eligibleOptions[i];
    const key = eligibleKeys[i]!;
    let memo = memos.get(key);
    if (!memo) memos.set(key, (memo = new Map()));
    memo.set(eligibleSources[i]!, finish(decodeNativeParsedChapter(cleanMd, opts, ch), cleanMd, opts));
    stored++;
  }
  return stored;
}
