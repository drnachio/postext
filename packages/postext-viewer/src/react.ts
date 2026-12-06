/**
 * `<PostextViewer>`: the viewer as a React component (postext-viewer/react).
 * Props are applied to the live viewer as they change (the options
 * through `setOptions`); the handlers may be new functions on every render. A ref gets the viewer's handle (`PostextViewer` from the main entry).
 */
import { createElement, forwardRef, useEffect, useImperativeHandle, useRef, useState, type CSSProperties } from 'react';
import type { Annotation } from 'postext/annotate';
import type { TextRange, VDTDocument } from 'postext';
import { createViewer } from './viewer.js';
import type { CaretInput, PostextViewer as ViewerHandle, ViewerEvents, ViewerLayer, ViewerOptions, ViewerZoom } from './types.js';
import { readSelection, sameCaret } from './selection.js';
import { LIVE_KEYS } from './live.js';

type Handler<K extends keyof ViewerEvents> = (event: ViewerEvents[K]) => void;

export interface PostextViewerProps extends Omit<ViewerOptions, 'document' | 'markdown' | 'annotations' | 'zoom' | 'layers'> {
  document: VDTDocument;
  markdown?: string;
  annotations?: readonly Annotation[];
  zoom?: ViewerZoom;
  layers?: readonly ViewerLayer[];
  /**
   * The selection to show: a range, or an anchor and a focus. Kept in
   * step from `onSelectionChange` it follows what the person does. With
   * `controlledSelection` it is the only selection the viewer shows: the
   * person's gestures arrive in `onSelectionRequest` and nothing changes
   * until this prop does; it is then applied without events.
   */
  selection?: TextRange | CaretInput | null;
  className?: string;
  style?: CSSProperties;
  onSelectionChange?: Handler<'selectionchange'>;
  onSelect?: Handler<'select'>;
  onCaretChange?: Handler<'caretchange'>;
  onSelectionRequest?: Handler<'selectionrequest'>;
  onPointerDown?: Handler<'pointerdown'>;
  onDoubleClick?: Handler<'dblclick'>;
  onClick?: Handler<'click'>;
  onHover?: Handler<'hover'>;
  onAnnotationClick?: Handler<'annotationclick'>;
  onPageChange?: Handler<'pagechange'>;
  onZoomChange?: Handler<'zoomchange'>;
  onScroll?: Handler<'scroll'>;
  onRender?: Handler<'render'>;
  onError?: Handler<'error'>;
  onDocumentChange?: Handler<'documentchange'>;
  /** What the person did to the text (`editable`). */
  onEdit?: Handler<'edit'>;
}

const EVENTS = {
  selectionchange: 'onSelectionChange',
  select: 'onSelect',
  caretchange: 'onCaretChange',
  selectionrequest: 'onSelectionRequest',
  pointerdown: 'onPointerDown',
  dblclick: 'onDoubleClick',
  click: 'onClick',
  hover: 'onHover',
  annotationclick: 'onAnnotationClick',
  pagechange: 'onPageChange',
  zoomchange: 'onZoomChange',
  scroll: 'onScroll',
  render: 'onRender',
  error: 'onError',
  documentchange: 'onDocumentChange',
  edit: 'onEdit',
} as const satisfies { [K in keyof ViewerEvents]: keyof PostextViewerProps };

export const PostextViewer = forwardRef<ViewerHandle | null, PostextViewerProps>(function PostextViewer(props, ref) {
  const host = useRef<HTMLDivElement>(null);
  const latest = useRef(props);
  latest.current = props;
  const [viewer, setViewer] = useState<ViewerHandle | null>(null);
  useImperativeHandle(ref, () => viewer as ViewerHandle, [viewer]);

  // Made once; the options that cannot change later are read here.
  useEffect(() => {
    if (!host.current) return;
    const p = latest.current;
    const v = createViewer(host.current, { ...p, annotations: p.annotations ?? [] });
    if (p.selection) v.setSelection(p.selection, { silent: !!p.controlledSelection });
    const offs = (Object.keys(EVENTS) as (keyof ViewerEvents)[]).map((type) =>
      v.on(type, (e) => (latest.current[EVENTS[type]] as ((x: unknown) => void) | undefined)?.(e)),
    );
    setViewer(v);
    return () => {
      offs.forEach((off) => off());
      v.destroy();
      setViewer(null);
    };
  }, []);

  // A new document takes the Markdown, the marks and the selection of the
  // same render with it: one pass, one painting (#1789).
  const first = useRef(true);
  const marks = useRef(props.annotations);
  useEffect(() => {
    if (!viewer) return;
    if (first.current) {
      first.current = false;
      return;
    }
    marks.current = props.annotations;
    viewer.setDocument(props.document, {
      ...(props.markdown !== undefined ? { markdown: props.markdown } : {}),
      ...(props.annotations ? { annotations: props.annotations } : {}),
      ...(props.selection !== undefined ? { selection: props.selection } : {}),
    });
  }, [viewer, props.document]);
  useEffect(() => {
    if (viewer && viewer.markdown !== props.markdown) viewer.setMarkdown(props.markdown);
  }, [viewer, props.markdown]);
  // The options that can change on a live viewer: those given with
  // another value are applied. Plain data is compared by what it holds;
  // a function is another one when it is another object, so `paintPage`
  // wants a stable one (a new one paints the pages again).
  useEffect(() => {
    if (!viewer) return;
    const live: Record<string, unknown> = {};
    for (const key of LIVE_KEYS) if (key in props) live[key] = props[key];
    viewer.setOptions(live);
  });
  useEffect(() => {
    if (!viewer || !props.annotations || marks.current === props.annotations) return;
    marks.current = props.annotations;
    viewer.setAnnotations(props.annotations);
  }, [viewer, props.annotations]);
  useEffect(() => {
    if (viewer && props.zoom !== undefined) viewer.setZoom(props.zoom);
  }, [viewer, props.zoom]);
  useEffect(() => {
    if (!viewer || !props.layers) return;
    const offs = props.layers.map((l) => viewer.addLayer(l));
    return () => offs.forEach((off) => off());
  }, [viewer, props.layers]);
  const given = props.selection;
  const wanted = given === undefined ? undefined : readSelection(given, null);
  useEffect(() => {
    if (!viewer || given === undefined) return;
    // A range says nothing of its direction: the one held stands.
    const held = viewer.selection;
    const same = given && 'focus' in given ? sameCaret(viewer.caret, wanted!) : held?.start === given?.start && held?.end === given?.end;
    if (!same) viewer.setSelection(given, { silent: !!props.controlledSelection });
  }, [viewer, given === null, given && 'focus' in given, wanted?.anchor, wanted?.focus, wanted?.affinity]);

  return createElement('div', { ref: host, className: props.className, style: { position: 'relative', ...props.style } });
});
