import type { TextRange, TextRect, VDTDocument } from 'postext';
import type { Annotation, AnnotationShape } from 'postext/annotate';
import type { PageSize, TrackLayout } from './layout.js';
import type { ViewerEvents, ViewerLabels, ViewerLayer, ViewerOptions, ViewerZoom } from './types.js';

/** A page's elements; the canvases and the overlay only while the page
 *  is in the painted window. */
export interface PageView {
  element: HTMLElement;
  paint: HTMLCanvasElement | null;
  marks: HTMLCanvasElement | null;
  overlay: HTMLElement | null;
  /** Device px per page px the painting was made at; 0 when none. */
  paintedAt: number;
  /** Host mounts' clean-ups, by layer id. */
  mounted: Map<string, () => void>;
}

export interface ViewerState {
  options: ViewerOptions;
  labels: ViewerLabels;
  doc: VDTDocument;
  markdown: string | undefined;
  annotations: readonly Annotation[];
  shapes: Map<number, AnnotationShape[]>;
  zoomMode: ViewerZoom;
  zoom: number;
  gap: number;
  inset: number;
  sizes: PageSize[];
  layout: TrackLayout;
  views: PageView[];
  window: [number, number] | null;
  pageIndex: number;
  selection: TextRange | null;
  selectionRects: Map<number, TextRect[]>;
  layers: ViewerLayer[];
  root: HTMLElement;
  scroller: HTMLElement;
  track: HTMLElement;
  live: HTMLElement;
  frame: number;
  destroyed: boolean;
  emit<K extends keyof ViewerEvents>(type: K, event: ViewerEvents[K]): void;
}
