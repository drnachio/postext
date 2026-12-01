// The WebMCP tools that copy a book or write it to a file meet the same
// refusal as the Sandbox's own doors (storage/takeOut.ts): a book that may
// not leave the tab (a proofreader's, a reader's) is not exported, copied,
// kept as a design or drawn as page pictures for an agent. Reading its
// text, as a reader reads it on screen, stays open.

import { canTakeOut, guardTakeOut, TakeOutRefused } from '../storage/takeOut.js';
import { ToolError, type WebMcpTool } from './modelContext.js';

type Args = Record<string, unknown>;

/** The book a project-or-sample argument names: a project's id, null for
 *  a sample. */
const named = (book: unknown): string | null => {
  const b = book as { kind?: unknown; id?: unknown } | undefined;
  return b?.kind === 'project' && typeof b.id === 'string' ? b.id : null;
};

/** The book a call of tool `name` with `args` would copy or write out
 *  (`onScreen` when it is the one on screen; null for a sample), or
 *  undefined when the call takes no book out. */
export function bookTakenOut(name: string, args: Args, onScreen: string | null): string | null | undefined {
  switch (name) {
    case 'sandbox_export':
      return args.book !== undefined ? named(args.book) : onScreen;
    case 'sandbox_save_book':
      if (args.action === 'copy_current') return onScreen;
      if (args.action === 'duplicate') return args.kind === 'project' && typeof args.id === 'string' ? args.id : null;
      return undefined;
    case 'sandbox_save_design':
      return typeof args.from === 'string' ? args.from : onScreen;
    case 'sandbox_export_design':
      return args.design === undefined ? onScreen : undefined;
    case 'sandbox_cover_export':
    case 'sandbox_render_page':
      return onScreen;
    default:
      return undefined;
  }
}

/** Whether a call may run: false when it would take out a book that may
 *  not leave the tab. */
export function toolMayRun(name: string, args: Args, onScreen: string | null): boolean {
  const book = bookTakenOut(name, args, onScreen);
  return book === undefined || canTakeOut(book);
}

/** `tools`, each refusing (a ToolError with the line the reader is shown)
 *  a call that would take out a book that may not leave the tab. */
export function guardTakeOutTools(tools: WebMcpTool[], onScreen: () => string | null): WebMcpTool[] {
  return tools.map((tool) => ({
    ...tool,
    execute: (args, options) => {
      const book = bookTakenOut(tool.name, args ?? {}, onScreen());
      if (book !== undefined) {
        try {
          guardTakeOut(book);
        } catch (err) {
          if (err instanceof TakeOutRefused) throw new ToolError(err.message);
          throw err;
        }
      }
      return tool.execute(args, options);
    },
  }));
}
