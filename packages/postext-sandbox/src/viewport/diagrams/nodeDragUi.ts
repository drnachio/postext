/**
 * Moving a diagram's boxes by hand in the previews (#1972), the DOM half of
 * `nodeDrag.ts`. In Design mode a press on a node of a graph diagram, moved
 * past a few pixels, carries a dashed copy of the node's box; letting go
 * writes where it went as a layout hint (`nudge`): on the resource for a
 * diagram of the book's resources, else in the fence's attributes, one step
 * of the undo history. A double click puts the node back where the layout
 * puts it. Escape cancels a drag. Outside Design mode the pointer is the
 * page's, as before.
 *
 * The Canvas and the HTML previews give each page element one, listening
 * in the capture phase as the label editor does.
 */
import type { Dispatch, MutableRefObject } from 'react';
import type { VDTDocument } from 'postext';
import type { SandboxAction } from '../../context/SandboxContext.js';
import type { ComposedBook } from '../../book/types.js';
import type { SandboxLabels } from '../../types/labels.js';
import { editModeNow } from '../../editing/editMode.js';
import { applyViewerEdit } from '../../editor/viewerEdits.js';
import { templateEditorHost } from '../../templates/editorStore.js';
import { diagramNodeAt, diagramNodesOnPage, fenceHintsEdit, hintsAfterMove, resourceWithHints, type PageDiagramNode } from './nodeDrag.js';

export interface DiagramNodeDragRefs {
  docRef: MutableRefObject<VDTDocument | null>;
  dispatchRef: MutableRefObject<Dispatch<SandboxAction>>;
  labelsRef?: MutableRefObject<SandboxLabels>;
  /** The book the page was laid out from: the Markdown a fence's hint is
   *  written in. */
  sourceOfPage?: (pageIndex: number) => ComposedBook | null;
}

/** Screen px a press travels before it is a drag. */
const DRAG_START_PX = 4;
const SVG_NS = 'http://www.w3.org/2000/svg';

/** Write the hints a move (or a put back) of `hit` makes. */
export function commitNodeMove(hit: PageDiagramNode, dx: number, dy: number, refs: DiagramNodeDragRefs, pageIndex: number, reset = false): boolean {
  const hints = hintsAfterMove(hit, dx, dy, reset);
  const stored = templateEditorHost()?.getState().resources.find((r) => r.id === hit.resourceId);
  if (stored?.kind === 'diagram') {
    const next = resourceWithHints(stored, hints);
    if (next) refs.dispatchRef.current({ type: 'UPSERT_RESOURCE', payload: next, history: { merge: false } });
    return next !== null;
  }
  const edit = fenceHintsEdit(refs.sourceOfPage?.(pageIndex) ?? null, hit.resourceId, hints, hit.resource.diagram?.source);
  if (edit) applyViewerEdit(refs.dispatchRef.current, edit.chapterId, edit.changes, edit.baseLength);
  return edit !== null;
}

/** The node drag of one page element of the Canvas or the HTML preview. */
export function attachDiagramNodeDrag(slot: HTMLElement, pageIndex: number, pageWidthPx: number, pageHeightPx: number, refs: DiagramNodeDragRefs): void {
  let cache: { doc: VDTDocument; nodes: PageDiagramNode[] } | null = null;
  const nodes = (): PageDiagramNode[] => {
    const doc = refs.docRef.current;
    if (!doc) return [];
    if (cache?.doc !== doc) cache = { doc, nodes: diagramNodesOnPage(doc, pageIndex) };
    return cache.nodes;
  };
  const active = () => editModeNow() === 'design' && nodes().length > 0;
  const locate = (ev: MouseEvent): { x: number; y: number } | null => {
    const r = slot.getBoundingClientRect();
    if (r.width === 0 || r.height === 0) return null;
    return { x: (ev.clientX - r.left) * (pageWidthPx / r.width), y: (ev.clientY - r.top) * (pageHeightPx / r.height) };
  };
  let press: { hit: PageDiagramNode; pointerId: number; x: number; y: number; cx: number; cy: number; moved: boolean; dx: number; dy: number } | null = null;
  let handled = false;
  let ghost: SVGSVGElement | null = null;
  let hovering = false;

  const clearGhost = () => {
    ghost?.remove();
    ghost = null;
  };
  const paintGhost = (hit: PageDiagramNode, dx: number, dy: number) => {
    if (!ghost) {
      ghost = document.createElementNS(SVG_NS, 'svg');
      ghost.setAttribute('viewBox', `0 0 ${pageWidthPx} ${pageHeightPx}`);
      ghost.setAttribute('preserveAspectRatio', 'none');
      ghost.setAttribute('aria-hidden', 'true');
      Object.assign(ghost.style, { position: 'absolute', left: '0', top: '0', width: '100%', height: '100%', pointerEvents: 'none', zIndex: '7', overflow: 'visible' } satisfies Partial<CSSStyleDeclaration>);
      slot.appendChild(ghost);
    }
    const w = Math.max(1, slot.getBoundingClientRect().width);
    const stroke = (2 * pageWidthPx) / w;
    ghost.innerHTML = '';
    for (const [x, y, dash, fill] of [[hit.x, hit.y, '', 'none'], [hit.x + dx, hit.y + dy, `${stroke * 3} ${stroke * 2}`, 'var(--brand-soft, rgba(80,120,255,.15))']] as const) {
      const rect = document.createElementNS(SVG_NS, 'rect');
      for (const [k, v] of Object.entries({ x, y, width: hit.width, height: hit.height, fill, stroke: 'var(--brand, #3355ff)', 'stroke-width': stroke, 'stroke-dasharray': dash, opacity: dash ? 1 : 0.5 })) rect.setAttribute(k, String(v));
      ghost.appendChild(rect);
    }
  };
  const onEscape = (ev: KeyboardEvent) => {
    if (ev.key !== 'Escape' || !press) return;
    ev.stopPropagation();
    ev.preventDefault();
    end(press.pointerId);
  };
  const end = (pointerId: number) => {
    press = null;
    clearGhost();
    window.removeEventListener('keydown', onEscape, true);
    try { slot.releasePointerCapture(pointerId); } catch { /* not captured */ }
  };

  slot.addEventListener('pointerdown', (ev) => {
    handled = false;
    if (ev.button !== 0 || !active()) return;
    const at = locate(ev);
    const hit = at ? diagramNodeAt(nodes(), at.x, at.y) : null;
    if (!at || !hit) return;
    ev.preventDefault();
    ev.stopImmediatePropagation();
    handled = true;
    press = { hit, pointerId: ev.pointerId, x: at.x, y: at.y, cx: ev.clientX, cy: ev.clientY, moved: false, dx: 0, dy: 0 };
    try { slot.setPointerCapture(ev.pointerId); } catch { /* not capturable */ }
    window.addEventListener('keydown', onEscape, true);
  }, true);

  slot.addEventListener('pointermove', (ev) => {
    if (press && ev.pointerId === press.pointerId) {
      ev.stopImmediatePropagation();
      ev.preventDefault();
      if (!press.moved && Math.hypot(ev.clientX - press.cx, ev.clientY - press.cy) < DRAG_START_PX) return;
      press.moved = true;
      const at = locate(ev);
      if (!at) return;
      press.dx = at.x - press.x;
      press.dy = at.y - press.y;
      paintGhost(press.hit, press.dx, press.dy);
      return;
    }
    const at = active() ? locate(ev) : null;
    const over = at ? diagramNodeAt(nodes(), at.x, at.y) !== null : false;
    if (over) {
      ev.stopImmediatePropagation();
      slot.style.cursor = 'move';
      slot.title = refs.labelsRef?.current.canvasDiagramNodeMove ?? '';
      hovering = true;
    } else if (hovering) {
      slot.style.cursor = '';
      slot.removeAttribute('title');
      hovering = false;
    }
  }, true);

  const up = (ev: PointerEvent) => {
    const p = press;
    if (!p || ev.pointerId !== p.pointerId) return;
    ev.stopImmediatePropagation();
    end(ev.pointerId);
    if (ev.type === 'pointerup' && p.moved) commitNodeMove(p.hit, p.dx, p.dy, refs, pageIndex);
  };
  slot.addEventListener('pointerup', up, true);
  slot.addEventListener('pointercancel', up, true);
  // A press the drag took is not a click on the page.
  for (const type of ['click', 'mousedown', 'mouseup'] as const) {
    slot.addEventListener(type, (ev) => {
      if (!handled) return;
      if (type === 'click') handled = false;
      ev.stopImmediatePropagation();
      ev.preventDefault();
    }, true);
  }
  // A double click puts the node back where the layout puts it.
  slot.addEventListener('dblclick', (ev) => {
    if (!active()) return;
    const at = locate(ev);
    const hit = at ? diagramNodeAt(nodes(), at.x, at.y) : null;
    if (!hit || !hit.resource.diagram?.nudge?.[hit.node.id]) return;
    ev.stopImmediatePropagation();
    ev.preventDefault();
    commitNodeMove(hit, 0, 0, refs, pageIndex, true);
  }, true);
}
