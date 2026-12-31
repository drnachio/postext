/** Let the event loop turn: `scheduler.yield()` where it exists, else a
 *  message-channel hop (a `setTimeout(0)` is clamped to 4 ms once nested). */
export function yieldToEventLoop(): Promise<void> {
  const scheduler = (globalThis as { scheduler?: { yield?: () => Promise<void> } }).scheduler;
  return scheduler?.yield ? scheduler.yield() : nextTask();
}

/** Let what already waits in the event loop go first, messages too. */
export function nextTask(): Promise<void> {
  if (typeof MessageChannel !== 'undefined') {
    return new Promise((resolve) => {
      const channel = new MessageChannel();
      channel.port1.onmessage = () => {
        channel.port1.close();
        resolve();
      };
      channel.port2.postMessage(null);
    });
  }
  return new Promise((resolve) => setTimeout(resolve, 0));
}

/** Run a pass driver to completion synchronously. */
export function drainPasses<R>(gen: Generator<void, R, void>): R {
  for (;;) {
    const step = gen.next();
    if (step.done) return step.value;
  }
}
