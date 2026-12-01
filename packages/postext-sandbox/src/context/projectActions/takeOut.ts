// The project actions that copy a book or write it to a file, refused for a
// book that may not leave the tab (storage/takeOut.ts): a copy of the book
// on screen, a duplicate, its .postext (downloaded or packed) and a
// compiled PDF, HTML or EPUB. Whatever calls them (a panel, a menu, a
// WebMCP tool) meets the same refusal.

import { guardTakeOut } from '../../storage/takeOut.js';
import type { DuplicateSource, ProjectActions } from './types.js';

/** The book a target names: a project's id, none for a sample, the book
 *  on screen when there is no target. */
const bookOf = (target: DuplicateSource | undefined, onScreen: string | null): string | null =>
  target ? (target.kind === 'project' ? target.id : null) : onScreen;

export function guardedProjectActions(actions: ProjectActions, onScreen: () => string | null): ProjectActions {
  return {
    ...actions,
    create: async (opts) => {
      if (opts.from === 'current') guardTakeOut(onScreen());
      return actions.create(opts);
    },
    duplicate: async (source) => {
      guardTakeOut(bookOf(source, onScreen()));
      return actions.duplicate(source);
    },
    exportProject: async (target) => {
      guardTakeOut(bookOf(target, onScreen()));
      return actions.exportProject(target);
    },
    packProject: async (target) => {
      guardTakeOut(bookOf(target, onScreen()));
      return actions.packProject(target);
    },
    compile: async (id, format, opts) => {
      guardTakeOut(id);
      return actions.compile(id, format, opts);
    },
  };
}
