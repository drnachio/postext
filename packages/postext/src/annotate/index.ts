/**
 * `postext/annotate` (#1762, #1763): what a host needs to keep notes on a
 * book's text and draw them on its pages. Anchors that find their words
 * again in a later revision, edits applied with the other anchors carried
 * along, and marks (highlight, underline, strike, replace, insert, note,
 * box) laid out and painted over the pages. Nothing about people, states
 * or decisions: the host maps its own records onto ranges and marks.
 */
export { textAnchor, resolveAnchor, DEFAULT_ANCHOR_CONTEXT } from './anchors.js';
export type { AnchorRange, TextAnchor, TextAnchorOptions, AnchorResolution, ResolveAnchorOptions } from './anchors.js';
export { applyEdits, mapOffset } from './edits.js';
export type { TextEdit, OffsetMap, OffsetBias, CarriedAnchor, EditResult } from './edits.js';
export { layoutAnnotations, ANNOTATION_KINDS, DEFAULT_ANNOTATION_COLORS } from './marks.js';
export type { Annotation, AnnotationKind, AnnotationShape, AnnotationLayoutOptions, MarkPrimitive } from './marks.js';
export { paintAnnotations, annotationsSvg, annotationAt } from './paint.js';
export type { MarkCanvas, PaintAnnotationsOptions, AnnotationsSvgOptions } from './paint.js';
