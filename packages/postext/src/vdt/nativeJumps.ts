// Expose the source blocks of a pending story to consumers of the 1.x
// chapter API. Rust determines its route, its break and the original
// fence to transport. Reconstitute only the selected logical story here.
import type { StoryJump } from '../composed/carryTypes.js';
import { parseMarkdown } from '../parse/index.js';
import type { ContentBlock } from '../parse/types.js';
import { codeParseOptions } from '../pipeline/code/codeBlocks.js';
import { hasAnchorRefs } from '../pipeline/references/crossRefs.js';
import { moveSourcePlaces } from '../pipeline/build/passMade.js';
import type { ResolvedConfig } from './document.js';

export function exposeStories(jumps: StoryJump[], config: ResolvedConfig): void {
  for (const [i, jump] of jumps.entries()) {
    const file = jump.native;
    if (!file) continue;
    const parsed = parseMarkdown(file.source, codeParseOptions(config));
    const blocks = file.indices.flatMap(n => parsed[n] ?? []);
    jump.bodyOffset = file.body ?? 0;
    const delta = file.start - jump.bodyOffset;
    if (delta) moveSourcePlaces(blocks, 0, delta, new Set());
    if (file.notes?.length) {
      const defs = new Map(parsed.filter(b => b.footnoteDef).map(b => [b.footnoteDef, b]));
      jump.footnotes = file.notes.map(({ key, number, start }) => {
        const def = defs.get(key);
        if (def) moveSourcePlaces([def], 0, start - jump.bodyOffset - def.sourceStart, new Set());
        return { id: key, number: number ?? '', ...(def ? { def } : {}) };
      });
    }
    const containerId = 1_800_000_000 + i;
    const attrs = { type: '__postext-frame', placement: 'here', span: 'column', __frame: jump.head };
    const marker = (type: 'containerStart' | 'containerEnd', offset: number): ContentBlock => ({
      type, text: '', spans: [], containerName: 'callout', containerId,
      sourceStart: offset, sourceEnd: offset, sourceMap: [],
      ...(type === 'containerStart' ? { containerAttrs: attrs } : {}),
    });
    jump.blocks = [
      marker('containerStart', blocks[0]?.sourceStart ?? delta),
      ...blocks,
      marker('containerEnd', blocks.at(-1)?.sourceEnd ?? delta),
    ];
    if (hasAnchorRefs(blocks, new Set())) jump.outline = true;
  }
}
