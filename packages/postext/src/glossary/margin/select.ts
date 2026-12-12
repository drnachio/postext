// Which uses of a glossary set their entry's definition in the margin
// (#1989): read from the index marks the uses pass leaves at each use, in
// the order of the text, with the entry's count of uses the uses pass
// keeps too (`marginUseKey`).

import type { ContentBlock } from '../../parse/index.js';
import type { GlossaryCarry, GlossaryEntry, ResolvedGlossaryMarginConfig } from '../../types/structure/glossary.js';
import { documentEntries } from '../list.js';
import { GLOSSARY_INDEX } from '../uses.js';
import { marginNoteMarkdown, marginUseKey } from './definition.js';

/** A use whose definition goes in the margin. */
export interface MarginUse {
  /** The entry's id. */
  id: string;
  /** The use's number among the entry's uses in the text (from 1). */
  n: number;
  /** `marginUseKey(id, n)`. */
  key: string;
  entry: GlossaryEntry;
  /** The note's text, inline Markdown. */
  markdown: string;
  /** Where the use is in the document (frontmatter included): the
   *  character its index mark is attached to. */
  at: number;
  /** The index mark's place, for the warnings. */
  sourceStart: number;
  sourceEnd: number;
}

/** The id an index mark names: the uses pass writes `term="<id>"` with
 *  `"` and `!` taken out. */
const markId = (id: string): string => id.replace(/["!]/g, '');

/**
 * The uses of `blocks` (the parsed body) that get a margin definition, in
 * the order of the text. `bodyOffset`: where the body begins in the
 * document. The uses set as footnotes (`carry.marginFootnotes`) and the
 * entries with nothing to define are left out.
 */
export function marginUses(
  blocks: readonly ContentBlock[],
  bodyOffset: number,
  margin: ResolvedGlossaryMarginConfig,
  carry: GlossaryCarry | undefined,
  bookScope: boolean,
): MarginUse[] {
  const marks = blocks.flatMap((b) => b.indexMarks ?? []).filter((m) => m.index === GLOSSARY_INDEX && m.path.length > 0);
  if (marks.length === 0) return [];
  marks.sort((a, b) => a.sourceStart - b.sourceStart);
  const byId = new Map<string, GlossaryEntry>();
  for (const e of documentEntries(blocks, carry)) byId.set(markId(e.id), e);
  // A chapter opens at each level-1 heading (`firstPerChapter`).
  const chapters = blocks.filter((b) => b.type === 'heading' && b.level === 1).map((b) => b.sourceStart).sort((a, b) => a - b);
  const footnoted = new Set(carry?.marginFootnotes ?? []);
  // The entries whose first use an earlier chapter read (scope `book`).
  const before = new Set(bookScope ? carry?.used ?? [] : []);
  const count = new Map<string, number>();
  let seen = new Set<string>();
  let chapter = 0;
  const out: MarginUse[] = [];
  for (const mark of marks) {
    const entry = byId.get(mark.path[0]!);
    if (!entry) continue;
    const n = (count.get(entry.id) ?? 0) + 1;
    count.set(entry.id, n);
    if (margin.use === 'firstPerChapter') {
      while (chapter < chapters.length && chapters[chapter]! <= mark.sourceStart) {
        chapter++;
        seen = new Set();
      }
    }
    const first = !seen.has(entry.id) && (margin.use !== 'first' || !before.has(entry.id));
    seen.add(entry.id);
    if (margin.use !== 'every' && !first) continue;
    const key = marginUseKey(entry.id, n);
    if (footnoted.has(key) || mark.anchor < 0) continue;
    const markdown = marginNoteMarkdown(entry, margin.headword);
    if (markdown === undefined) continue;
    out.push({ id: entry.id, n, key, entry, markdown, at: mark.anchor + bodyOffset, sourceStart: mark.sourceStart + bodyOffset, sourceEnd: mark.sourceEnd + bodyOffset });
  }
  return out;
}
