// Edition and chapter-style configuration layer operations (`useGeneral`,
// `promote`, `useGeneralIn`), mirroring `ConfigScopeProvider` (#1209, #1521).

import { overridePaths, sameConfig } from 'postext';
import type { PostextConfig } from 'postext';
import { chapterStyleView } from '../../../editions/chapterStyleEdit.js';
import {
  editionOverride, generalSettingsView, promoteFields, rebaseEdition, recordSharedConfig, removePaths, withoutOwnFields,
} from '../../../editions/configLayers.js';
import { toSummary, updateProject } from '../../../storage/projects.js';
import { dispatchAndWait, writeDesignAndWait, type SandboxToolHost } from '../../host.js';
import { ToolError } from '../../modelContext.js';
import { layoutAnswer } from '../book.js';

/** The style `id` of `config`, or a refusal naming the ones it has. */
export function styleIn(config: PostextConfig, id: unknown): string {
  const styles = config.chapterStyles ?? [];
  if (typeof id === 'string' && styles.some((st) => st.id === id)) return id;
  throw new ToolError(`No chapter style ${JSON.stringify(id)}. The book's: ${styles.map((st) => st.id).join(', ') || 'none'}; make one with sandbox_chapter_styles (action create).`);
}

/** Edition and chapter-style layer actions (`useGeneral`, `promote`,
 *  `useGeneralIn`), mirroring `ConfigScopeProvider` (#1209, #1521). */
export async function applyConfigLayerOp(
  host: SandboxToolHost,
  args: {
    op: 'useGeneral' | 'promote' | 'useGeneralIn';
    paths: readonly string[];
    edition?: string;
    chapterStyle?: string;
    wait?: boolean;
  },
  signal?: AbortSignal,
): Promise<Record<string, unknown>> {
  const { store } = host;
  const { op, paths, edition, chapterStyle, wait } = args;
  if (!Array.isArray(paths) || paths.length === 0 || !paths.every((p) => typeof p === 'string' && p.trim().length > 0)) {
    throw new ToolError('layerOp needs a non-empty list of setting paths.');
  }
  const state = store.getSnapshot();

  if (chapterStyle !== undefined) {
    if (op === 'useGeneralIn') {
      throw new ToolError('useGeneralIn is for an edition of a multilingual book, not a chapter style.');
    }
    const book = state.configLayers?.scope === 'all'
      ? generalSettingsView(state.configLayers.shared, state.config)
      : state.config;
    const styleId = styleIn(book, chapterStyle);
    const style = book.chapterStyles!.find((st) => st.id === styleId)!;
    if (op === 'useGeneral') {
      const own = removePaths(style.config, paths);
      const nextStyles = (book.chapterStyles ?? []).map((st) => (st.id === styleId ? { ...st, config: own } : st));
      await writeDesignAndWait(host, { type: 'UPDATE_CONFIG', payload: { chapterStyles: nextStyles }, history: { merge: false } });
    } else {
      const { chapterStyles, ...bookRest } = book;
      const { chapterStyles: _v, ...viewRest } = chapterStyleView(book, styleId);
      void _v;
      const promoted = {
        ...promoteFields(bookRest as PostextConfig, viewRest as PostextConfig, paths),
        chapterStyles: (chapterStyles ?? []).map((st) => (st.id === styleId ? { ...st, config: removePaths(style.config, paths) } : st)),
      } as PostextConfig;
      await writeDesignAndWait(host, { type: 'SET_CONFIG', payload: promoted, history: { merge: false } });
    }
    return { op, chapterStyle: styleId, paths: [...paths], ...(await layoutAnswer(host, wait, signal)) };
  }

  const layers = state.configLayers;
  if (!layers) {
    throw new ToolError('This book is in one language: it has no general settings layers to promote or reset to.');
  }
  const project = state.projects.find((p) => p.id === state.activeProjectId);
  const applied = state.activeProjectId === null ? state.presetApplied : null;
  const here = project?.locale ?? (applied?.locale || undefined) ?? state.config.locale ?? '';

  if (op === 'useGeneral' || (op === 'useGeneralIn' && (!edition || edition === here))) {
    const next = withoutOwnFields(layers.shared, state.config, paths);
    await dispatchAndWait(host, { type: 'SET_CONFIG', payload: next, history: { merge: false } });
    return {
      op,
      ...(edition ? { edition } : {}),
      paths: [...paths],
      ownFields: overridePaths(editionOverride(layers.shared, store.getSnapshot().config)),
      ...(await layoutAnswer(host, wait, signal)),
    };
  }

  if (op === 'promote') {
    const shared = promoteFields(layers.shared, state.config, paths);
    const next = rebaseEdition(layers.shared, shared, state.config);
    await dispatchAndWait(host, { type: 'SET_CONFIG', payload: next, shared, history: { merge: false } });
    return {
      op,
      paths: [...paths],
      ownFields: overridePaths(editionOverride(shared, store.getSnapshot().config)),
      ...(await layoutAnswer(host, wait, signal)),
    };
  }

  // op === 'useGeneralIn' on another edition of a saved project.
  if (!edition) {
    throw new ToolError('useGeneralIn needs "edition": the language tag of the edition whose fields should follow the general settings.');
  }
  if (!state.activeProjectId) {
    throw new ToolError('Only a saved project\'s other editions can be changed aside from the edition on screen.');
  }
  let foundEdition = false;
  let changed = false;
  const record = await updateProject(state.activeProjectId, (existing) => {
    const base = recordSharedConfig(existing);
    const target = existing.editions?.[edition];
    if (!base || !target) return null;
    foundEdition = true;
    const nextCfg = withoutOwnFields(base, target.config, paths);
    if (sameConfig(nextCfg, target.config)) return null;
    changed = true;
    return { editions: { ...existing.editions, [edition]: { ...target, config: nextCfg } }, editionsRev: Date.now() };
  });
  if (!foundEdition) {
    throw new ToolError(`No edition ${JSON.stringify(edition)} found in this project.`);
  }
  if (record) {
    await dispatchAndWait(host, { type: 'UPSERT_PROJECT_SUMMARY', payload: toSummary(record) });
  }
  return { op, edition, paths: [...paths], changed };
}
