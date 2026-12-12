// What the JATS writer last wrote on the page (#2006), in two slots: the
// JATS tab's file (the open chapter's article, or the book's BITS) and the
// article the Checks panel reads (the whole book as Export JATS… writes
// it). `JatsBuilder` fills them; the writer itself loads on first use.

import { useSyncExternalStore } from 'react';
import type { PostextConfig, Resource } from 'postext';
import type { JatsBuilt } from './jatsBuild.js';
import { sameSpec, type JatsBuildSpec } from './jatsInputs.js';

export type JatsSlotName = 'pane' | 'checks';

export interface JatsSlot {
  spec: JatsBuildSpec | null;
  result: JatsBuilt | null;
  error: string | null;
  building: boolean;
}

const EMPTY: JatsSlot = { spec: null, result: null, error: null, building: false };
const slots: Record<JatsSlotName, JatsSlot> = { pane: EMPTY, checks: EMPTY };
const runs: Record<JatsSlotName, number> = { pane: 0, checks: 0 };
const inputsOf: Record<JatsSlotName, { config: PostextConfig; resources: Resource[]; locale: string } | null> = { pane: null, checks: null };
let version = 0;
const listeners = new Set<() => void>();

function set(name: JatsSlotName, next: Partial<JatsSlot>): void {
  slots[name] = { ...slots[name], ...next };
  version++;
  for (const cb of listeners) cb();
}

export function jatsSlot(name: JatsSlotName): JatsSlot {
  return slots[name];
}

/** Bumped by every change of either slot (part of the Checks key). */
export function jatsVersion(): number {
  return version;
}

export function onJatsChange(cb: () => void): () => void {
  listeners.add(cb);
  return () => listeners.delete(cb);
}

export function useJatsSlot(name: JatsSlotName): JatsSlot {
  return useSyncExternalStore(onJatsChange, () => slots[name], () => slots[name]);
}

/** Empty a slot (the book is no article, the tab closed). */
export function clearJatsSlot(name: JatsSlotName): void {
  runs[name]++;
  inputsOf[name] = null;
  if (slots[name] !== EMPTY) {
    slots[name] = EMPTY;
    version++;
    for (const cb of listeners) cb();
  }
}

/** Whether `spec` with these inputs is what the slot holds or is writing. */
export function jatsSlotHolds(name: JatsSlotName, spec: JatsBuildSpec, config: PostextConfig, resources: Resource[], locale: string): boolean {
  const s = slots[name];
  const i = inputsOf[name];
  return !!s.spec && !!i && i.config === config && i.resources === resources && i.locale === locale && sameSpec(s.spec, spec);
}

/** Write `spec` into the slot; a later request wins over this one. The
 *  other slot's result for the same file is taken as it is. */
export async function buildJatsSlot(name: JatsSlotName, spec: JatsBuildSpec, config: PostextConfig, resources: Resource[], locale: string): Promise<void> {
  const run = ++runs[name];
  inputsOf[name] = { config, resources, locale };
  const other: JatsSlotName = name === 'pane' ? 'checks' : 'pane';
  if (jatsSlotHolds(other, spec, config, resources, locale) && slots[other].result && !slots[other].building) {
    set(name, { spec, result: slots[other].result, error: null, building: false });
    return;
  }
  set(name, { spec, building: true });
  try {
    const { buildJats } = await import('./jatsBuild.js');
    const result = await buildJats(spec, config, resources, locale);
    if (run === runs[name]) set(name, { result, error: null, building: false });
  } catch (e) {
    if (run === runs[name]) set(name, { error: e instanceof Error ? e.message : String(e), building: false });
  }
}
