import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { buildDocument, type PostextConfig, type Resource, type VDTDocument } from 'postext';
import { attachPageInteraction } from '../interaction.js';
import { setEditMode } from '../../../../editing/editMode.js';
import { clearPageSelection } from '../../../../selection/selectionStore.js';
import type { ResourceLocation } from '../geometry.js';

class StubCtx {
  font = '';
  measureText(s: string): { width: number } {
    return { width: s.length * 7 };
  }
}
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): StubCtx {
    return new StubCtx();
  }
};

const pt = (value: number) => ({ value, unit: 'pt' as const });

class FakeSlot {
  style: Record<string, string> = {};
  isConnected = true;
  private listeners = new Map<string, Array<(ev: unknown) => void>>();
  addEventListener(type: string, fn: (ev: unknown) => void): void {
    const list = this.listeners.get(type) ?? [];
    list.push(fn);
    this.listeners.set(type, list);
  }
  contains(): boolean {
    return false;
  }
  dispatch(type: string, init: Record<string, unknown> = {}): { prevented: boolean; stopped: boolean } {
    let prevented = false;
    let stopped = false;
    const ev = {
      type,
      detail: 1,
      button: 0,
      metaKey: false,
      ctrlKey: false,
      altKey: false,
      clientX: 0,
      clientY: 0,
      pointerType: 'mouse',
      target: null,
      ...init,
      preventDefault: () => { prevented = true; },
      stopPropagation: () => { stopped = true; },
    };
    for (const fn of this.listeners.get(type) ?? []) fn(ev);
    return { prevented, stopped };
  }
}

function makeDoc(): VDTDocument {
  const logo: Resource = {
    id: 'logo',
    typeId: 'figure',
    kind: 'bitmap',
    altText: 'Brand',
    link: 'https://postext.dev',
    bitmap: { fileId: 'file-logo', format: 'png', width: 40, height: 20 },
    placement: { position: 'here', width: 0.4 },
    createdAt: 0,
    updatedAt: 0,
  };
  const config: PostextConfig = {
    page: { width: pt(360), height: pt(240), margins: { top: pt(36), bottom: pt(36), left: pt(24), right: pt(24) } },
    layout: { layoutType: 'single' },
    locale: 'en-us',
    header: {
      elements: [
        {
          kind: 'image',
          id: 'hdr-logo',
          resourceId: 'logo',
          placement: { anchor: { to: 'container', edge: 'bottom-left' }, size: { width: pt(24), height: pt(12) } },
        },
      ],
    },
    footer: {
      elements: [
        {
          kind: 'text',
          id: 'folio',
          content: '{pageNumber}',
          fontSize: pt(9),
          link: '#toc',
          placement: { anchor: { to: 'container', edge: 'top' }, size: { width: 'auto', height: 'auto' } },
        },
      ],
    },
  };
  const filler = Array.from({ length: 10 }, (_, i) => `Paragraph ${i + 1} `.repeat(12)).join('\n\n');
  return buildDocument({ markdown: `:::toc\n\n# Chapter One\n\n${filler}\n\n# Chapter Two\n\n::resource{id="logo"}`, resources: [logo] }, config);
}

describe('Canvas & HTML preview page interaction on linked design elements (#1948)', () => {
  const openSpy = vi.fn();
  const prevWindow = (globalThis as { window?: unknown }).window;

  beforeEach(() => {
    setEditMode('content');
    clearPageSelection();
    openSpy.mockReset();
    (globalThis as { window?: unknown }).window = {
      getSelection: () => null,
      open: openSpy,
      addEventListener: () => {},
      removeEventListener: () => {},
    };
  });

  afterEach(() => {
    setEditMode('content');
    (globalThis as { window?: unknown }).window = prevWindow;
  });

  it('follows internal folio links on plain click in Content mode, and external links on Cmd/Ctrl+click without propagating', () => {
    const doc = makeDoc();
    const lastPage = doc.pages[doc.pages.length - 1]!;
    const folioBox = lastPage.footer!.blocks.find((b) => b.elementId === 'folio')!.bbox;
    const logoBox = lastPage.header!.blocks.find((b) => b.elementId === 'hdr-logo')!.bbox;

    const slot = new FakeSlot();
    const showLocation = vi.fn<(d: VDTDocument, loc: ResourceLocation) => void>();
    const setCursor = vi.fn();
    let hitPoint = { pageIndex: lastPage.index, x: folioBox.x + folioBox.width / 2, y: folioBox.y + folioBox.height / 2 };

    attachPageInteraction(slot as unknown as HTMLElement, {
      locate: () => hitPoint,
      docRef: { current: doc },
      dispatchRef: { current: vi.fn() },
      activePanelRef: { current: 'markdown' },
      sourceRef: { current: null },
      showLocation,
      setCursor,
    });

    // Hovering a linked folio shows pointer cursor in Content mode.
    slot.dispatch('pointermove');
    expect(setCursor).toHaveBeenLastCalledWith('pointer');

    // Plain click on the folio jumps to `#toc` (page 0) before design selection intercepts it.
    const r1 = slot.dispatch('click');
    expect(r1).toEqual({ prevented: true, stopped: true });
    expect(showLocation).toHaveBeenCalledTimes(1);
    expect(showLocation.mock.calls[0]![1].pageIndex).toBe(0);

    // Cmd+click on the header logo opens its external URL and stops propagation (no double-open in HTML preview).
    hitPoint = { pageIndex: lastPage.index, x: logoBox.x + logoBox.width / 2, y: logoBox.y + logoBox.height / 2 };
    const r2 = slot.dispatch('click', { metaKey: true });
    expect(r2).toEqual({ prevented: true, stopped: true });
    expect(openSpy).toHaveBeenCalledWith('https://postext.dev', '_blank', 'noopener,noreferrer');

    // In Design mode, plain click selects the folio instead of navigating, while Ctrl+click follows it.
    setEditMode('design');
    hitPoint = { pageIndex: lastPage.index, x: folioBox.x + folioBox.width / 2, y: folioBox.y + folioBox.height / 2 };
    slot.dispatch('click');
    expect(showLocation).toHaveBeenCalledTimes(1);

    const r3 = slot.dispatch('click', { ctrlKey: true });
    expect(r3).toEqual({ prevented: true, stopped: true });
    expect(showLocation).toHaveBeenCalledTimes(2);
    expect(showLocation.mock.calls[1]![1].pageIndex).toBe(0);
  });
});
