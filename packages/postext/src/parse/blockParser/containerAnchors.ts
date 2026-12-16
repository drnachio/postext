import type { ContentBlock } from '../types.js';

/** Text blocks an anchor can sit in. */
const ANCHOR_HOSTS = new Set<ContentBlock['type']>(['heading', 'paragraph', 'blockquote', 'listItem']);

/**
 * A container opened with an identifier (`:::callout{#box}`, #261) is an
 * anchor on the first character of its first text block — where a
 * reference to it jumps and whose page it prints.
 */
export function attachContainerAnchors<T extends { blocks: ContentBlock[] }>(result: T): T {
  const { blocks } = result;
  for (let i = 0; i < blocks.length; i++) {
    const b = blocks[i]!;
    const id = b.type === 'containerStart' ? b.containerAttrs?.id?.trim() : undefined;
    if (!id) continue;
    // For a composed page (`::::page{#id}`), only attach to a text block inside
    // that page so an empty composed page never leaks its anchor onto the next page (#2287).
    let scopeEnd = blocks.length;
    if (b.containerName === 'composedPage' && b.containerId !== undefined) {
      const endIdx = blocks.findIndex((x, k) => k > i && x.type === 'containerEnd' && x.containerId === b.containerId);
      if (endIdx >= 0) scopeEnd = endIdx;
    }
    const host = blocks.slice(i + 1, scopeEnd).find((x) => ANCHOR_HOSTS.has(x.type));
    if (!host) continue;
    const mark = {
      anchorId: id,
      ...(b.containerAttrs?.title ? { text: b.containerAttrs.title } : {}),
      sourceStart: b.sourceStart,
      sourceEnd: b.sourceEnd,
      anchor: host.sourceMap[0] ?? host.sourceStart,
      attach: 'after' as const,
    };
    host.anchorMarks = [mark, ...(host.anchorMarks ?? [])];
  }
  return result;
}
