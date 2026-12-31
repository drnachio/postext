import { useCallback, useEffect, useId, useMemo, useRef } from 'react';
import type { BuildProgress } from 'postext/worker';

export type { BuildProgress } from 'postext/worker';
import type { PostextConfig, PostextContent, VDTDocument } from 'postext';
import { useLayoutService } from './LayoutServiceContext.js';
import type { LayoutPriority, LayoutService } from './LayoutService.js';

export interface LayoutWorkerApi {
  /** Uses the same worker and font registrations as build. */
  printPdf?: LayoutService['printPdf'];
  /**
   * Build a VDT document on the sandbox's shared worker. Cancels any
   * in-flight build of this component (last-wins). Returns the new doc, or
   * rejects with an `AbortError` if cancelled.
   */
  build(
    content: PostextContent,
    config: PostextConfig,
    opts?: { onProgress?: (progress: BuildProgress) => void; cacheKey?: string; tapesKey?: string },
  ): Promise<VDTDocument>;
  /**
   * Warm the worker's document cache for `cacheKey` without receiving the
   * document. Warm requests queue up (they do not supersede one another)
   * and are cancelled with the component.
   */
  warm(content: PostextContent, config: PostextConfig, cacheKey: string): Promise<void>;
}

/**
 * A component's handle on the shared layout service: one client id for
 * its lifetime, its builds at `priority`, cancelled when it unmounts.
 */
export function useLayoutWorker(priority: LayoutPriority = 'preview'): LayoutWorkerApi {
  const service = useLayoutService();
  const clientId = useId();

  const publication = useRef<AbortController | null>(null);
  useEffect(() => {
    return () => {
      publication.current?.abort();
      service.cancel(clientId);
    };
  }, [service, clientId]);

  const printPdf = useCallback<NonNullable<LayoutService['printPdf']>>(async (input, options) => {
    publication.current?.abort();
    const job = new AbortController();
    publication.current = job;
    const stop = () => job.abort();
    if (options?.signal?.aborted) stop();
    else options?.signal?.addEventListener('abort', stop, { once: true });
    try {
      return await service.printPdf!(input, { ...options, signal: job.signal });
    } finally {
      options?.signal?.removeEventListener('abort', stop);
      if (publication.current === job) publication.current = null;
    }
  }, [service]);

  const build = useCallback(
    (content: PostextContent, config: PostextConfig, opts?: { onProgress?: (progress: BuildProgress) => void; cacheKey?: string; tapesKey?: string }) =>
      service.build({ clientId, priority, content, config, cacheKey: opts?.cacheKey, onProgress: opts?.onProgress, ...(opts?.tapesKey !== undefined ? { tapesKey: opts.tapesKey } : {}) }),
    [service, clientId, priority],
  );
  const warm = useCallback(
    (content: PostextContent, config: PostextConfig, cacheKey: string) =>
      service.build({ clientId: `${clientId}:warm:${cacheKey}`, priority, content, config, cacheKey, warmOnly: true }).then(() => undefined),
    [service, clientId, priority],
  );

  return useMemo(() => ({ build, warm, ...(service.printPdf ? { printPdf } : {}) }), [build, warm, printPdf, service]);
}
