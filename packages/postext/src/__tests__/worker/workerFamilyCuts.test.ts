import { afterEach, describe, expect, it, vi } from 'vitest';
import { createLayoutWorker } from '../../worker/client.js';
import { clearRegisteredFonts, registerFontBytes, registerFontUrl } from '../../svg/fontRegistry.js';
import type { PostextConfig } from '../../types.js';

// #1849: a layout worker has only the faces it is sent. A box set in a
// family of its own asked that family for its regular face alone, and the
// worker made the box's italics from the upright: in the guide's "try"
// boxes (Geist 8.3 pt) *loose* measured 85.00 px on the worker and 82.51
// on the page, which had every face of the bundle. The family's other
// cuts whose files are in hand go with the ones asked for.

/** A stand-in for `Worker` that answers each message as the worker does. */
class FakeWorker {
  sent: { kind: string; id: number; faces?: { family: string; weight: string; style: string }[] }[] = [];
  listeners: ((event: unknown) => void)[] = [];
  addEventListener(type: string, fn: (event: unknown) => void) {
    if (type === 'message') this.listeners.push(fn);
  }
  postMessage(msg: FakeWorker['sent'][number]) {
    this.sent.push(msg);
    if (msg.kind === 'registerFonts') queueMicrotask(() => { for (const fn of this.listeners) fn({ data: { kind: 'fontsRegistered', id: msg.id } }); });
  }
  terminate() {}
}

afterEach(() => {
  clearRegisteredFonts();
  vi.restoreAllMocks();
});

describe('the faces prepareFonts sends a layout worker', () => {
  it('sends a family\'s italic and bold in hand with the regular face that was asked for, and fetches none', async () => {
    const bytes = () => new Uint8Array([1, 2, 3, 4]);
    registerFontBytes('Lora', 400, 'normal', bytes());
    registerFontBytes('Geist', 400, 'normal', bytes());
    registerFontBytes('Geist', 400, 'italic', bytes());
    registerFontBytes('Geist', 700, 'normal', bytes());
    // Held by its address only: not fetched for a face nobody asked for.
    registerFontUrl('Geist', 700, 'italic', 'https://fonts.example/geist-700-italic.woff2');
    const fetched = vi.fn(() => Promise.reject(new Error('no network')));
    vi.stubGlobal('fetch', fetched);
    const fake = new FakeWorker();
    const layout = createLayoutWorker({ worker: fake as unknown as Worker });
    const config = {
      bodyText: { fontFamily: 'Lora' },
      calloutStyles: [{ id: 'try', name: 'Try', body: { fontFamily: 'Geist' } }],
    } as PostextConfig;
    await layout.prepareFonts!({ markdown: ':::callout{type="try"}\nSearch for *loose*.\n:::\n' }, config, { fontSet: null as never });
    const faces = fake.sent.filter((m) => m.kind === 'registerFonts').flatMap((m) => m.faces!).map((f) => `${f.family} ${f.weight} ${f.style}`);
    expect(faces).toContain('Geist 400 normal');
    expect(faces).toContain('Geist 400 italic');
    expect(faces).toContain('Geist 700 normal');
    expect(faces).not.toContain('Geist 700 italic');
    expect(new Set(faces).size).toBe(faces.length);
    expect(fetched).not.toHaveBeenCalled();
    layout.dispose();
  });
});
