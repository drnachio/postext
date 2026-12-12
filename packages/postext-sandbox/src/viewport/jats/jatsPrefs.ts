// The JATS tab's two choices (#2006), kept between visits: what it writes
// (the open chapter as a JATS article, or the whole book in BITS) and how
// it shows it (the XML, or the XML drawn as a page). The tab bar's switch
// and the pane read the same store.

import { useSyncExternalStore } from 'react';
import { getStorage, JATS_SCOPE_KEY, JATS_VIEW_KEY } from '../../storage/persistence/storage.js';

export type JatsScope = 'chapter' | 'book';
export type JatsView = 'xml' | 'rendered';
export const JATS_SCOPES: readonly JatsScope[] = ['chapter', 'book'];
export const JATS_VIEWS: readonly JatsView[] = ['xml', 'rendered'];

export interface JatsPrefs {
  scope: JatsScope;
  view: JatsView;
}

function read<T extends string>(key: string, list: readonly T[], fallback: T): T {
  try {
    const v = getStorage()?.getItem(key);
    return list.includes(v as T) ? (v as T) : fallback;
  } catch {
    return fallback;
  }
}

let prefs: JatsPrefs | null = null;
const listeners = new Set<() => void>();

/** The choices as they stand (read from storage on first use). */
export function jatsPrefs(): JatsPrefs {
  prefs ??= { scope: read(JATS_SCOPE_KEY, JATS_SCOPES, 'chapter'), view: read(JATS_VIEW_KEY, JATS_VIEWS, 'xml') };
  return prefs;
}

export function setJatsPrefs(next: Partial<JatsPrefs>): void {
  const cur = jatsPrefs();
  const merged = { ...cur, ...next };
  if (merged.scope === cur.scope && merged.view === cur.view) return;
  prefs = merged;
  try {
    getStorage()?.setItem(JATS_SCOPE_KEY, merged.scope);
    getStorage()?.setItem(JATS_VIEW_KEY, merged.view);
  } catch { /* full or blocked: the choice lasts the visit */ }
  for (const cb of listeners) cb();
}

export function onJatsPrefsChange(cb: () => void): () => void {
  listeners.add(cb);
  return () => listeners.delete(cb);
}

export function useJatsPrefs(): JatsPrefs {
  return useSyncExternalStore(onJatsPrefsChange, jatsPrefs, jatsPrefs);
}
