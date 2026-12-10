// Ids a bundle gives twice (#1931).
//
// A `.postext` built outside Postext (a converter that assembles chapters
// from documents) may list two resources under one id. Hosts key resources
// by id — the Sandbox stores them that way — so the second silently took the
// first one's place: a figure showed another's picture or caption. The
// reader keeps both and says so: an exact copy is left out, a different
// resource is kept under a fresh id. A chapter's reference cannot say which
// of the two it meant, so references keep pointing at the first; the
// warning names both for the author to sort out in the source.

import type { ResourceType } from '../../types.js';
import type { BundleResourceSpec } from '../types.js';

/** JSON with object keys sorted, so two specs written in another key order
 *  compare equal. */
function canonical(value: unknown): string {
  if (Array.isArray(value)) return `[${value.map(canonical).join(',')}]`;
  if (value && typeof value === 'object') {
    const entries = Object.entries(value as Record<string, unknown>).filter(([, v]) => v !== undefined).sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0));
    return `{${entries.map(([k, v]) => `${JSON.stringify(k)}:${canonical(v)}`).join(',')}}`;
  }
  return JSON.stringify(value);
}

/** `specs` with every id given once: an exact copy of an earlier resource
 *  is dropped, a different one sharing its id is renamed `<id>-2` (or the
 *  first free number). Each case is reported through `onWarning`. */
export function uniqueResourceSpecs(specs: readonly BundleResourceSpec[], onWarning?: (message: string) => void): BundleResourceSpec[] {
  const taken = new Set(specs.map((s) => s.id));
  const first = new Map<string, string>();
  const out: BundleResourceSpec[] = [];
  for (const spec of specs) {
    const seen = first.get(spec.id);
    if (seen === undefined) {
      first.set(spec.id, canonical(spec));
      out.push(spec);
      continue;
    }
    if (seen === canonical(spec)) {
      onWarning?.(`${spec.id}: listed twice with the same file and wording, the copy is left out`);
      continue;
    }
    let n = 2;
    while (taken.has(`${spec.id}-${n}`)) n++;
    const id = `${spec.id}-${n}`;
    taken.add(id);
    onWarning?.(`${spec.id}: two different resources share this id; the second${spec.file ? ` ("${spec.file}")` : ''} is kept as "${id}", and the text still cites the first`);
    out.push({ ...spec, id });
  }
  return out;
}

/** `types` with every id given once (the first kept, with a warning for
 *  each one left out), and a warning for each name several types share:
 *  the Resources panel and the captions cannot tell them apart. */
export function uniqueResourceTypes(types: readonly ResourceType[], onWarning?: (message: string) => void): ResourceType[] {
  const ids = new Set<string>();
  const out: ResourceType[] = [];
  for (const type of types) {
    if (ids.has(type.id)) {
      onWarning?.(`resource type ${type.id}: listed twice, the second is left out`);
      continue;
    }
    ids.add(type.id);
    out.push(type);
  }
  const byName = new Map<string, string[]>();
  for (const type of out) {
    const name = type.name?.trim();
    if (name) byName.set(name, [...(byName.get(name) ?? []), type.id]);
  }
  for (const [name, sharing] of byName) {
    if (sharing.length > 1) onWarning?.(`resource types ${sharing.join(', ')} share the name "${name}"`);
  }
  return out;
}
