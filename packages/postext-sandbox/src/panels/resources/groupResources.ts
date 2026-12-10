import type { Resource, ResourceType } from 'postext';

export interface ResourceGroup {
  /** Stable identity: the type id, or the untyped bucket. Two types may share
   *  a display name, so this (not `name`) is what keys the group. */
  key: string;
  name: string;
  items: Resource[];
}

export const UNTYPED_GROUP_KEY = '__untyped__';

/** Groups resources by their resource type, in first-seen order. Resources
 *  whose typeId is unknown fall into one untyped group so they remain
 *  reachable. */
export function groupResources(resources: Resource[], types: ResourceType[], untypedName: string): ResourceGroup[] {
  const typeById = new Map(types.map((t) => [t.id, t]));
  const groups = new Map<string, ResourceGroup>();
  for (const r of resources) {
    const type = typeById.get(r.typeId);
    const key = type ? type.id : UNTYPED_GROUP_KEY;
    const group = groups.get(key);
    if (group) group.items.push(r);
    else groups.set(key, { key, name: type ? type.name : untypedName, items: [r] });
  }
  return [...groups.values()];
}
