// The old facsimile names the resource even when the chapter supplies
// the words. An in-range position in the catalog proves no ownership.
import type { ExportMap } from '../anchors/types.js';
import { figureSources } from '../figureWords.js';
import type { BlockView } from './blocks.js';

export function protectedFigures(map: ExportMap, source: (chapter: number) => string | undefined) {
  const owners = new Map<string, Set<number>>();
  const missing = new Set<number>();
  if (map.fragments.some(f => f.target.kind === 'resource' &&
      (f.target.field === 'caption' || f.target.field === 'note'))) {
    for (let i = 0; i < map.chapters.length; i++) {
      const markdown = source(i);
      if (markdown === undefined) {
        missing.add(i);
        continue;
      }
      for (const [id, words] of figureSources(markdown)) {
        for (const field of ['caption', 'note'] as const) {
          if (!words[field]) continue;
          const key = field + ':' + id;
          let group = owners.get(key);
          if (!group) owners.set(key, (group = new Set()));
          group.add(i);
        }
      }
    }
  }
  return (v: BlockView): boolean => {
    const t = v.target;
    if (t.kind !== 'resource' || (t.field !== 'caption' && t.field !== 'note')) return false;
    const known = owners.get(t.field + ':' + t.resourceId);
    return v.frags.some(f => {
      const c = f.figureChapter;
      return c === undefined ? !!known || !!missing.size :
        !Number.isInteger(c) || !map.chapters[c] || missing.has(c) || known?.has(c);
    });
  };
}
