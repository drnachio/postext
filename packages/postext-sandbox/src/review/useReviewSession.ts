'use client';

// The review of the book on screen, kept while review mode is on: the
// server's suggestions, fetched against the revision the book was opened
// at, and their places marked on the pages (the selected one stronger,
// each drawn as the change it proposes). Mounted once, by the review's
// pane under the editor or by the proofreader's screen.

import { useCallback, useEffect, useMemo } from 'react';
import { useSandboxSelector } from '../context/SandboxContext.js';
import type { ServerClient } from '../server/client.js';
import type { ServerLink } from '../server/connection.js';
import { serverErrorText, useLinkClient } from '../server/useServer.js';
import { placeOf, withMoved, type ReviewBook } from './reviewActions.js';
import { reviewKey, setReviewMarks, setReviewSuggestions, reviewSuggestionsNow, useReviewSuggestions, useSelectedSuggestion, type ReviewMark, type ReviewSuggestions } from './reviewStore.js';

export interface ReviewSession {
  client: ServerClient | null;
  data: ReviewSuggestions | null;
  book: ReviewBook;
  reload: () => Promise<void>;
}

export function useReviewSession(link: ServerLink): ReviewSession {
  const labels = useSandboxSelector((s) => s.labels);
  const client = useLinkClient(link);
  const data = useReviewSuggestions(link);
  const selected = useSelectedSuggestion();
  const chapters = useSandboxSelector((s) => s.chapters);
  const activeChapterId = useSandboxSelector((s) => s.activeChapterId);
  const markdown = useSandboxSelector((s) => s.markdown);
  const book = useMemo<ReviewBook>(() => ({ chapters, activeChapterId, markdown }), [chapters, activeChapterId, markdown]);

  const reload = useCallback(async () => {
    if (!client) return;
    const key = reviewKey(link);
    const prev = reviewSuggestionsNow();
    setReviewSuggestions({ key, list: prev?.key === key ? prev.list : [], loading: true, error: null });
    try {
      const list = await client.suggestions(link.projectId, { revision: link.revision });
      setReviewSuggestions({ key, list, loading: false, error: null });
    } catch (err) {
      setReviewSuggestions({ key, list: prev?.key === key ? prev.list : [], loading: false, error: serverErrorText(labels, err, link.url) });
    }
  }, [client, link, labels]);

  useEffect(() => {
    void reload();
    // Fetched again when the book moves to another revision.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [client, link.projectId, link.revision]);

  // The open suggestions marked on the pages, the selected one stronger.
  useEffect(() => {
    const marks: ReviewMark[] = [];
    for (const s of withMoved(data?.list ?? [], link.moved)) {
      if (s.estado !== 'abierta' && s.id !== selected) continue;
      const place = placeOf(book, link.files, s);
      if (!place.chapterId || !place.range) continue;
      marks.push({ chapterId: place.chapterId, from: place.range.start, to: place.range.end, selected: s.id === selected, kind: s.tipo, text: s.tipo === 'comentario' ? s.comentario : s.nuevo });
    }
    setReviewMarks(marks);
  }, [data, book, link.files, link.moved, selected]);
  useEffect(() => () => setReviewMarks([]), []);

  return { client, data, book, reload };
}
