// Source of a chapter's printed caption and note. Preserve the word
// object even when the displayed text cannot be assigned a safe range.
import { extractFrontmatter } from '../parse/frontmatter.js';
import { parseMarkdownWithIssues } from '../parse/index.js';
import type { FigureWord } from '../parse/types.js';
import { firstFigureWords } from '../pipeline/resources/figureWords.js';

export interface WordSource {
  text: string;
  /** Absolute UTF-16 position, or -1 for a transformed value. */
  start: number;
}

export type FigureSources = Map<string, { caption?: WordSource; note?: WordSource }>;

export function wordSource(markdown: string, offset: number, word: FigureWord): WordSource {
  const start = offset + word.sourceStart;
  const end = offset + word.sourceEnd;
  const valid = start >= 0 && end <= markdown.length && markdown.slice(start, end) === word.text;
  return { text: word.text, start: valid ? start : -1 };
}

export function figureSources(markdown: string): FigureSources {
  if (!markdown.includes(':::') || !markdown.includes('figure')) return new Map();
  const offset = extractFrontmatter(markdown).contentOffset;
  const { blocks } = parseMarkdownWithIssues(markdown.slice(offset));
  return firstFigureWords(blocks, words => {
    const pair: { caption?: WordSource; note?: WordSource } = {};
    if (words.caption) pair.caption = wordSource(markdown, offset, words.caption);
    if (words.note) pair.note = wordSource(markdown, offset, words.note);
    return pair;
  });
}
