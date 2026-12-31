'use client';

// Keeps the JATS slots (#2006) in step with the book: a moment after the
// text, the settings or the resources stop changing, the JATS tab's file
// is written again while the tab is on screen, and the article's checks
// while the book is a journal article (its first chapter's front matter
// has `article`). Nothing runs on a keystroke; the writer loads with the
// first build.

import { useEffect, useMemo, useRef, useSyncExternalStore } from 'react';
import { bundleStart } from 'postext/bundle';
import { useSandboxSelector, useSandboxStore } from '../../context/SandboxContext.js';
import { withConditionsOutput } from '../../book/conditionsOutput.js';
import { useJatsPrefs } from './jatsPrefs.js';
import { isArticleBook, jatsSpec, type JatsBuildSpec } from './jatsInputs.js';
import { buildJatsSlot, clearJatsSlot, jatsSlot, jatsSlotHolds } from './jatsStore.js';

/** How long the book has to rest before the XML is written again. */
export const JATS_DEBOUNCE_MS = 700;

let forced = 0;
const forceListeners = new Set<() => void>();
const onForce = (cb: () => void) => {
  forceListeners.add(cb);
  return () => forceListeners.delete(cb);
};

/** Write the JATS tab's file again now (its Regenerate, an agent's). */
export function rebuildJats(): void {
  forced++;
  for (const cb of forceListeners) cb();
}

/** Whether `spec` writes another file than the slot's (another chapter,
 *  the book instead of the chapter), not the same one after an edit. */
function another(spec: JatsBuildSpec, held: JatsBuildSpec | null): boolean {
  return !held || held.kind !== spec.kind || held.chapters.map((c) => c.id).join() !== spec.chapters.map((c) => c.id).join();
}

export function JatsBuilder() {
  const chapters = useSandboxSelector((s) => s.chapters);
  const rawConfig = useSandboxSelector((s) => s.config);
  const resources = useSandboxSelector((s) => s.resources);
  const activeChapterId = useSandboxSelector((s) => s.activeChapterId);
  const paneOn = useSandboxSelector((s) => s.activeViewport === 'jats');
  const uiLocale = useSandboxSelector((s) => s.locale);
  const storeReady = useSandboxSelector((s) => s.storeReady);
  const bookKey = useSandboxSelector((s) => s.activeProjectId ?? '');
  const { scope } = useJatsPrefs();
  const bookStart = useSandboxSelector((s) => s.bookStart);
  const store = useSandboxStore();
  // A chapter preview starts after the preceding chapters. The checks
  // and whole-book writer always start at the beginning of the edition.
  const before = useSandboxSelector((s) => s.activeViewport === 'jats' && scope === 'chapter'
    ? store.getPlan(s).byId[s.activeChapterId]?.continuation : undefined);
  const force = useSyncExternalStore(onForce, () => forced, () => forced);
  const doneForce = useRef(0);
  // As the export writes it: the book's version for the web (#1960).
  const config = useMemo(() => withConditionsOutput(rawConfig, 'html'), [rawConfig]);
  const article = useMemo(() => isArticleBook(chapters), [chapters]);

  useEffect(() => {
    if (!storeReady) return;
    if (!article) clearJatsSlot('checks');
    if (!paneOn) clearJatsSlot('pane');
    if (!article && !paneOn) return;
    const locale = config.locale ?? uiLocale;
    const checks = article ? jatsSpec(bookKey, chapters, 'article', activeChapterId, undefined, bookStart) : null;
    const pane = paneOn ? jatsSpec(bookKey, chapters, scope, activeChapterId, undefined, bundleStart(before) ?? bookStart) : null;
    const wantChecks = checks && !jatsSlotHolds('checks', checks, config, resources, locale);
    const forcedNow = force !== doneForce.current;
    doneForce.current = force;
    const wantPane = pane && (forcedNow || !jatsSlotHolds('pane', pane, config, resources, locale));
    if (!wantChecks && !wantPane) return;
    // A slot's first file, another file (a chapter switch, the book) or
    // one asked for is written at once; one after an edit once the book
    // rests.
    const first = forcedNow || (wantPane && another(pane, jatsSlot('pane').spec)) || (wantChecks && !jatsSlot('checks').result);
    const timer = setTimeout(() => {
      void (async () => {
        if (wantChecks) await buildJatsSlot('checks', checks, config, resources, locale);
        if (wantPane) await buildJatsSlot('pane', pane, config, resources, locale);
      })();
    }, first ? 0 : JATS_DEBOUNCE_MS);
    return () => clearTimeout(timer);
  }, [storeReady, article, paneOn, chapters, config, resources, activeChapterId, scope, bookKey, bookStart, before, uiLocale, force]);

  return null;
}
