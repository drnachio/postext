import type { BuildStats, LayoutWorkerHandle } from 'postext/worker';
import { fallbackReasonNoted } from '../engineFallback.js';
import { layoutEngine, settledLayoutEngine } from '../layoutEngine.js';

/** The native engine in a layout service (#2805): its worker takes the
 *  module before the first build, and every document of another engine has
 *  its reason. Both do nothing when the TypeScript engine is asked for. */
export function serviceEngine(send: (module: WebAssembly.Module) => ReturnType<NonNullable<LayoutWorkerHandle['useEngine']>>) {
  let taken: Promise<void> | undefined;
  // Why the worker did not take the module.
  let refused: string | undefined;

  const take = async (): Promise<void> => {
    const { module } = await settledLayoutEngine();
    if (!module) return;
    try {
      const set = await send(module);
      if (set.engine !== 'native') refused = set.reason ?? 'the layout worker did not take its module';
    } catch (err) {
      refused = err instanceof Error ? err.message : String(err);
    }
  };

  return {
    /** Resolves when the worker has its engine; null when there is nothing
     *  to wait for. */
    ready(): Promise<void> | null {
      return layoutEngine()?.engine === 'typescript' ? null : (taken ??= take());
    },
    /** Why the native engine did not lay out the document that `stats` are
     *  of; undefined when it did, or was not asked to. */
    reason(stats: BuildStats | null, markdown: string): string | undefined {
      if (layoutEngine()?.engine !== 'native' || stats?.engine === 'native') return undefined;
      // The worker's stored documents come without their reason.
      return stats?.engineReason ?? refused ?? fallbackReasonNoted(markdown) ?? 'no reason given';
    },
  };
}
