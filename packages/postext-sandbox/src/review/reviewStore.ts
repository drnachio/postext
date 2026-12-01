// Review mode: a book opened from a shared-projects server, read by its
// proofreader (or by the editor in charge, who decides) on the composed
// pages. While it is on, the text cannot be edited, the design panels are
// out of the way, and the Manuscript panel lists the book's suggestions
// under its editor. This module holds what the review shows across
// components: whether it is on, the suggestions as last fetched, the one
// selected, and the marks the pages draw for them.

import { useSyncExternalStore } from 'react';
import { useSandboxSelector } from '../context/SandboxContext.js';
import { serverStore, useServerLink, type ServerLink } from '../server/connection.js';
import type { Suggestion, SuggestionKind } from '../server/client.js';
import type { PanelId } from '../types/index.js';

const listeners = new Set<() => void>();
let version = 0;
const emit = () => {
  version++;
  for (const l of [...listeners]) l();
};
const subscribe = (l: () => void) => {
  listeners.add(l);
  return () => listeners.delete(l);
};
const useVersion = () => useSyncExternalStore(subscribe, () => version, () => 0);

/** The panels of the design, out of the way in review mode. */
export const REVIEW_HIDDEN_PANELS: ReadonlySet<PanelId> = new Set<PanelId>(['resources', 'fonts', 'config', 'cover']);

/** Books (local ids) the editor in charge turned review mode on for. */
const turnedOn = new Set<string>();

/** Whether review mode is on for a linked book: always for a proofreader
 *  and a reader, on request for the editor in charge, never for a
 *  designer or an earlier revision opened to look at. */
export function reviewModeOf(localId: string | null, link: ServerLink | null): boolean {
  if (!localId || !link || link.readOnly) return false;
  if (link.role === 'correccion' || link.role === 'lectura') return true;
  return link.role === 'jefe' && turnedOn.has(localId);
}

/** Whether review mode can be turned on and off (the editor in charge). */
export const reviewToggleable = (link: ServerLink | null): boolean => !!link && !link.readOnly && link.role === 'jefe';

export function setReviewMode(localId: string, on: boolean): void {
  if (on === turnedOn.has(localId)) return;
  if (on) turnedOn.add(localId);
  else turnedOn.delete(localId);
  emit();
}

/** Whether the screen is the proofreader's (or the reader's) own: the
 *  page on screen, a column of chapters and suggestions, and a band above
 *  the page to suggest a change; no editor, no panels, no other views.
 *  The editor in charge reviews in the Sandbox as it is, and a designer
 *  or a book with no link never sees this. */
export function readerView(on: boolean, link: ServerLink | null): boolean {
  return on && !!link && !link.readOnly && (link.role === 'correccion' || link.role === 'lectura');
}

/** Review mode for the book on screen, and its link. */
export function useReviewMode(): { on: boolean; link: ServerLink | null; localId: string | null; reader: boolean } {
  useVersion();
  const localId = useSandboxSelector((s) => s.activeProjectId);
  const link = useServerLink(localId);
  const on = reviewModeOf(localId, link);
  return { on, link, localId, reader: readerView(on, link) };
}

// The author a book's suggestions are shown filtered by when a work-table
// link asks to review one person's (`revisar`), until the list takes it.
let authorRequest: { localId: string; author: string } | null = null;

/** Show the suggestions of `author` (an account id) in book `localId`. */
export function requestReviewAuthor(localId: string, author: string): void {
  authorRequest = { localId, author };
  emit();
}

/** The author asked for book `localId`, until it is taken. */
export function useReviewAuthorRequest(localId: string | null): string | null {
  useVersion();
  return localId && authorRequest?.localId === localId ? authorRequest.author : null;
}

/** The list took the author asked for. */
export function takeReviewAuthor(localId: string): void {
  if (authorRequest?.localId !== localId) return;
  authorRequest = null;
  emit();
}

/** Review mode for the book on screen, read outside React. */
export function reviewModeNow(localId: string | null): boolean {
  return reviewModeOf(localId, serverStore().link(localId));
}

// ---------------------------------------------------------------------------
// The suggestions of the book on screen.

export interface ReviewSuggestions {
  /** `url|project`: whose they are. */
  key: string;
  list: Suggestion[];
  loading: boolean;
  error: string | null;
}

let suggestions: ReviewSuggestions | null = null;

export const reviewKey = (link: Pick<ServerLink, 'url' | 'projectId'>): string => `${link.url}|${link.projectId}`;

export function setReviewSuggestions(next: ReviewSuggestions | null): void {
  suggestions = next;
  emit();
}

export function reviewSuggestionsNow(): ReviewSuggestions | null {
  return suggestions;
}

export function useReviewSuggestions(link: ServerLink | null): ReviewSuggestions | null {
  useVersion();
  return link && suggestions?.key === reviewKey(link) ? suggestions : null;
}

let selected: string | null = null;

export function selectSuggestion(id: string | null): void {
  if (selected === id) return;
  selected = id;
  emit();
}

export function useSelectedSuggestion(): string | null {
  useVersion();
  return selected;
}

// ---------------------------------------------------------------------------
// Marks on the pages.

/** A suggestion's place in a chapter, for the pages to mark: what kind
 *  of change it is and the text it brings in. */
export interface ReviewMark {
  chapterId: string;
  from: number;
  to: number;
  selected: boolean;
  kind: SuggestionKind;
  text: string;
}

let marks: readonly ReviewMark[] = [];
const markListeners = new Set<() => void>();

const sameMarks = (a: readonly ReviewMark[], b: readonly ReviewMark[]) =>
  a.length === b.length && a.every((m, i) => m.chapterId === b[i]!.chapterId && m.from === b[i]!.from && m.to === b[i]!.to && m.selected === b[i]!.selected && m.kind === b[i]!.kind && m.text === b[i]!.text);

export function setReviewMarks(next: readonly ReviewMark[]): void {
  if (sameMarks(marks, next)) return;
  marks = next;
  for (const l of [...markListeners]) l();
}

export function reviewMarksNow(): readonly ReviewMark[] {
  return marks;
}

export function onReviewMarksChange(listener: () => void): () => void {
  markListeners.add(listener);
  return () => markListeners.delete(listener);
}
