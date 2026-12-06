/**
 * The host layers' own DOM over a page (#1797). Each layer that mounts
 * has an element of its own over the page: in page px (scaled with the
 * zoom) or in screen px. A mount stays while its page is in the painted
 * window; a layer with `update` is told what changed in place of being
 * mounted again, so what it built keeps its state and the focus.
 */
import type { PageView, ViewerState } from './state.js';
import type { LayerPageInfo, ViewerLayer } from './types.js';

/**
 * Why the mounts of a page are looked at again. `'page'`: another page
 * is in the box (a new layout changed it). `'marks'`: the Markdown or the
 * annotations were set. `'refresh'`: the host asked (`refreshLayers`).
 * `'tell'`: the zoom changed, or a page that stands got other marks with
 * a new document. `'layers'`: a layer was added or removed.
 */
export type MountReason = 'page' | 'marks' | 'refresh' | 'tell' | 'layers';

export interface MountStep {
  id: string;
  /** `remount`: the clean-up, then `mount` in a new element. */
  step: 'mount' | 'update' | 'remount' | 'unmount' | 'keep';
}

/**
 * What to do with each mount of a page, the layers in their order first.
 * A layer with `update` is never mounted again while it is the same
 * layer. One without is mounted again where the viewer of 0.2 did so (a
 * changed page, new marks, `refreshLayers`) and left alone otherwise.
 */
export function planMounts(mounted: ReadonlyMap<string, ViewerLayer>, layers: readonly ViewerLayer[], reason: MountReason): MountStep[] {
  const steps: MountStep[] = [];
  const wanted = new Set<string>();
  for (const layer of layers) {
    if (!layer.mount) continue;
    wanted.add(layer.id);
    const held = mounted.get(layer.id);
    if (!held) steps.push({ id: layer.id, step: 'mount' });
    else if (held !== layer) steps.push({ id: layer.id, step: 'remount' });
    else if (reason === 'layers') steps.push({ id: layer.id, step: 'keep' });
    else if (layer.update) steps.push({ id: layer.id, step: 'update' });
    else steps.push({ id: layer.id, step: reason === 'tell' ? 'keep' : 'remount' });
  }
  for (const id of mounted.keys()) if (!wanted.has(id)) steps.push({ id, step: 'unmount' });
  return steps;
}

export function layerInfo(s: ViewerState, i: number): LayerPageInfo {
  return { pageIndex: i, page: s.doc.pages[i]!, document: s.doc, zoom: s.zoom, inset: s.inset, revision: s.views[i]!.revision };
}

/** Run something of a layer's; a throw is told and stops nothing else. */
export function guarded(s: ViewerState, pageIndex: number, layer: string, run: () => void): void {
  try {
    run();
  } catch (error) {
    s.emit('error', { pageIndex, error, layer });
  }
}

/** Size and place a mount for the zoom: a page mount is the sheet,
 *  scaled; a screen mount is the page's box as it is shown. */
function placeMount(s: ViewerState, i: number, layer: ViewerLayer, host: HTMLElement): void {
  const page = s.doc.pages[i];
  if (!page) return;
  const style = host.style;
  const zoom = String(s.zoom);
  if (style.getPropertyValue('--pv-zoom') !== zoom) style.setProperty('--pv-zoom', zoom);
  if (layer.space === 'screen') return;
  const width = `${page.width}px`;
  const height = `${page.height}px`;
  if (style.width !== width) style.width = width;
  if (style.height !== height) style.height = height;
  const transform = `translate(${-s.inset * s.zoom}px, ${-s.inset * s.zoom}px) scale(${s.zoom})`;
  if (style.transform !== transform) style.transform = transform;
}

/** The mounts of a page follow the zoom and the page's size. */
export function placeMounts(s: ViewerState, i: number): void {
  for (const m of s.views[i]?.mounted.values() ?? []) placeMount(s, i, m.layer, m.host);
}

function unmount(s: ViewerState, i: number, v: PageView, id: string): void {
  const m = v.mounted.get(id);
  if (!m) return;
  v.mounted.delete(id);
  if (typeof m.off === 'function') guarded(s, i, id, m.off);
  m.host.remove();
}

function mount(s: ViewerState, i: number, v: PageView, layer: ViewerLayer): void {
  const host = s.root.ownerDocument.createElement('div');
  host.className = layer.space === 'screen' ? 'pv-host pv-screen' : 'pv-host';
  host.dataset.layer = layer.id;
  placeMount(s, i, layer, host);
  // In the layers' order: before the mount of the first layer after it.
  const order = s.layers.map((l) => l.id);
  const at = order.indexOf(layer.id);
  const next = order.slice(at + 1).map((id) => v.mounted.get(id)?.host).find((h) => h);
  v.element.insertBefore(host, next ?? null);
  const held: { layer: ViewerLayer; host: HTMLElement; off: void | (() => void) } = { layer, host, off: undefined };
  v.mounted.set(layer.id, held);
  guarded(s, i, layer.id, () => {
    held.off = layer.mount!(host, layerInfo(s, i));
  });
}

/** Bring the mounts of an open page up to date. */
export function syncMounts(s: ViewerState, i: number, reason: MountReason): void {
  const v = s.views[i];
  if (!v?.marks) return;
  const mounted = new Map([...v.mounted].map(([id, m]) => [id, m.layer]));
  for (const { id, step } of planMounts(mounted, s.layers, reason)) {
    const layer = s.layers.find((l) => l.id === id);
    if (step === 'unmount' || step === 'remount') unmount(s, i, v, id);
    if ((step === 'mount' || step === 'remount') && layer) mount(s, i, v, layer);
    if (step === 'update' && layer) {
      const m = v.mounted.get(id)!;
      placeMount(s, i, layer, m.host);
      guarded(s, i, id, () => layer.update!(m.host, layerInfo(s, i)));
    }
  }
}

/** Take every mount of a page away (it left the painted window). */
export function releaseMounts(v: PageView): void {
  for (const m of v.mounted.values()) {
    if (typeof m.off === 'function') {
      try {
        m.off();
      } catch {
        // A clean-up that throws must not keep the others from running.
      }
    }
    m.host.remove();
  }
  v.mounted.clear();
}
