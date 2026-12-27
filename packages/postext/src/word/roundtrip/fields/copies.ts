import type { BlockView } from '../blocks.js';
import { targetKey } from './targets.js';

/** Distinct logical blocks can print one source value. Equal changed
 *  copies propose one edit. Different readings must never be merged hunk
 *  by hunk, even when their individual hunks do not overlap. */
export function fieldCopies(blocks: readonly BlockView[], skipped: ReadonlySet<BlockView>, fixed: boolean) {
  const groups = new Map<string, Map<string, BlockView>>();
  const decisions = new Map<BlockView, 'repeat' | 'heading-copies' | 'figure-copies' | 'callout-copies'>();
  for (const v of blocks) {
    if (v.target.kind === 'generated' || v.missing || skipped.has(v) || v.O === v.N) continue;
    const heading = !fixed && v.field?.marker !== undefined && v.target.kind === 'markdown' &&
      v.frags.every(f => f.role?.startsWith('attr:heading:'));
    const figure = v.frags.every(f => f.role === 'caption' || f.role === 'note');
    if (!heading && !figure && v.directive?.kind !== 'callout') continue;
    // Manual line breaks create separate source ranges in one field.
    const key = JSON.stringify([targetKey(v.target), ...v.range]);
    let group = groups.get(key);
    if (!group) groups.set(key, (group = new Map()));
    if (group.has(v.N)) decisions.set(v, 'repeat');
    else group.set(v.N, v);
  }
  for (const group of groups.values()) {
    if (group.size > 1) for (const v of group.values()) {
      decisions.set(v, v.directive?.kind === 'callout' ? 'callout-copies' : v.frags[0]?.role?.startsWith('attr:heading:') ? 'heading-copies' : 'figure-copies');
    }
  }
  return decisions;
}
