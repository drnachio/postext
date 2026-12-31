import { extractFrontmatter } from '../../../parse/frontmatter.js';
import { parseMarkdownWithIssues } from '../../../parse/index.js';
import type { ContentBlock } from '../../../parse/types.js';

export type PageKind = 'composedPage' | 'comicPage' | 'strip';

/** The kind of page a block opens, if it is one. */
export function pageKindOf(b: ContentBlock): PageKind | undefined {
  if (b.type === 'containerStart' && b.containerName === 'composedPage') return 'composedPage';
  if (b.type === 'directive' && b.directiveName === 'page' && b.comic) return 'comicPage';
  if (b.type === 'directive' && b.directiveName === 'strip') return 'strip';
  return undefined;
}

/**
 * The Word variant that suits a book (#1444): `formatted` when most of its
 * text is in composed or comic pages, whose design only the formatted
 * document keeps (the semantic one writes their text as flowing text);
 * `semantic` otherwise. A book with a
 * single composed page or strip among its chapters stays semantic.
 */
export function preferredWordVariant(chapters: ReadonlyArray<{ markdown: string }>): 'semantic' | 'formatted' {
  let total = 0;
  let pages = 0;
  for (const c of chapters) {
    // Cheap test first: no page fence, nothing to parse.
    if (!/^\s*:{3,}\s*(?:page|strip)\b/m.test(c.markdown)) {
      total += c.markdown.length;
      continue;
    }
    const body = c.markdown.slice(extractFrontmatter(c.markdown).contentOffset);
    total += body.length;
    const { blocks } = parseMarkdownWithIssues(body);
    for (let i = 0; i < blocks.length; i++) {
      const b = blocks[i]!;
      const kind = pageKindOf(b);
      if (!kind) continue;
      if (kind !== 'composedPage') {
        pages += b.sourceEnd - b.sourceStart;
        continue;
      }
      const id = b.containerId;
      let end = b.sourceEnd;
      for (let k = i + 1; k < blocks.length; k++) {
        end = Math.max(end, blocks[k]!.sourceEnd);
        if (blocks[k]!.type === 'containerEnd' && blocks[k]!.containerId === id) {
          i = k;
          break;
        }
      }
      pages += end - b.sourceStart;
    }
  }
  return total > 0 && pages / total >= 0.5 ? 'formatted' : 'semantic';
}
