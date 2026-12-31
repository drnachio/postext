import { expect, it, vi } from 'vitest';
import type { VDTDocument } from 'postext';
import type { LayoutWorkerHandle } from 'postext/worker';
import { createLayoutService } from './LayoutService.js';

vi.mock('postext/worker', async original => ({
  ...await original<object>(),
  packagedLayoutId: 'native',
  packagedLayoutModule: async () => new WebAssembly.Module(new Uint8Array([0, 97, 115, 109, 1, 0, 0, 0])),
}));
vi.mock('../controls/fonts/fontLoader.js', async original => ({
  ...await original<object>(), configFontUses: () => new Map(),
}));

it('allows a cover to use the same service as the waiting publication', async () => {
  const events: string[] = [];
  const handle: LayoutWorkerHandle = {
    useEngine: async () => ({ engine: 'native' }),
    registerFonts: async () => {}, unregisterFonts: async () => {}, warm: async () => {}, dispose: () => {},
    async build(input) {
      events.push(input.markdown);
      return { pages: [], blocks: [] } as unknown as VDTDocument;
    },
    async publish(_input, options) {
      events.push('composed');
      const cover = await options!.provideCover!({ pages: 28, firstPage: () => undefined });
      events.push('written');
      expect(cover?.bytes).toEqual(Uint8Array.of(7));
      return { bytes: Uint8Array.of(8), pages: 28, diagnostics: [], exportDiagnostics: [] };
    },
  };
  const service = createLayoutService({ handle });
  try {
    const file = await service.publish!({ format: 'epub', source: { content: { markdown: '# Book' } } }, {
      provideCover: async ({ pages }) => {
        await service.build({ clientId: 'jacket', priority: 'pdf', config: {}, content: { markdown: 'Jacket ' + pages } });
        return { bytes: Uint8Array.of(7) };
      },
    });
    expect(file.bytes).toEqual(Uint8Array.of(8));
    expect(events).toEqual(['composed', 'Jacket 28', 'written']);
  } finally { service.dispose(); }
});
