/**
 * postext-viewer (#1764): an embeddable page viewer for Postext
 * documents, for hosts such as content management and review systems.
 */
export { createViewer } from './viewer.js';
export { DEFAULT_LABELS } from './labels.js';
export { viewerStyles } from './styles.js';
export type {
  PostextViewer,
  ViewerOptions,
  ViewerLiveOptions,
  ViewerErrorEvent,
  ViewerZoom,
  ViewerLayer,
  LayerPageInfo,
  ViewerLabels,
  ViewerEvents,
  ViewerPointerEvent,
  ViewerPressEvent,
  ViewerDoubleClickEvent,
  ViewerCancelable,
  ViewerSelectionEvent,
  ViewerSelectionRequest,
  ViewerSource,
  ViewerCaret,
  ViewerCaretEvent,
  CaretInput,
  ViewerDocumentEvent,
  SetDocumentOptions,
  RevealOptions,
  ViewerScrollPosition,
  ViewerScrollEvent,
  ViewerZoomSource,
} from './types.js';
export type { ViewerEditOptions, ViewerEditEvent, ViewerEditEvents, ViewerEditing } from './edit/types.js';
