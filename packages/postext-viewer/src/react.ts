/**
 * `<PostextViewer>`: the viewer as a React component (postext-viewer/react).
 * Props are applied to the live viewer as they change; the handlers may be
 * new functions on every render. A ref gets the viewer's handle (`PostextViewer` from the main entry).
 */
import { createElement, forwardRef, useEffect, useImperativeHandle, useRef, useState, type CSSProperties } from 'react';
import type { Annotation } from 'postext/annotate';
import type { TextRange, VDTDocument } from 'postext';
import { createViewer } from './viewer.js';
import type { PostextViewer as ViewerHandle, ViewerEvents, ViewerLayer, ViewerOptions, ViewerZoom } from './types.js';

type Handler<K extends keyof ViewerEvents> = (event: ViewerEvents[K]) => void;

export interface PostextViewerProps extends Omit<ViewerOptions, 'document' | 'markdown' | 'annotations' | 'zoom' | 'layers'> {
  document: VDTDocument;
  markdown?: string;
  annotations?: readonly Annotation[];
  zoom?: ViewerZoom;
  layers?: readonly ViewerLayer[];
  /** A controlled selection: set it, and keep it in step from `onSelectionChange`. */
  selection?: TextRange | null;
  className?: string;
  style?: CSSProperties;
  onSelectionChange?: Handler<'selectionchange'>;
  onSelect?: Handler<'select'>;
  onCaretChange?: Handler<'caretchange'>;
  onClick?: Handler<'click'>;
  onHover?: Handler<'hover'>;
  onAnnotationClick?: Handler<'annotationclick'>;
  onPageChange?: Handler<'pagechange'>;
  onZoomChange?: Handler<'zoomchange'>;
  onRender?: Handler<'render'>;
  onDocumentChange?: Handler<'documentchange'>;
}

const EVENTS = {
  selectionchange: 'onSelectionChange',
  select: 'onSelect',
  caretchange: 'onCaretChange',
  click: 'onClick',
  hover: 'onHover',
  annotationclick: 'onAnnotationClick',
  pagechange: 'onPageChange',
  zoomchange: 'onZoomChange',
  render: 'onRender',
  documentchange: 'onDocumentChange',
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
    if (p.selection) v.setSelection(p.selection);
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
  useEffect(() => {
    if (!viewer || props.selection === undefined) return;
    const now = viewer.selection;
    const next = props.selection;
    if (now?.start !== next?.start || now?.end !== next?.end) viewer.setSelection(next);
  }, [viewer, props.selection?.start, props.selection?.end]);

  return createElement('div', { ref: host, className: props.className, style: { position: 'relative', ...props.style } });
});
