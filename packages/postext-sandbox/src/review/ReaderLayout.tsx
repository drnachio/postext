'use client';

// The proofreader's screen (and the reader's): the page of the revision
// opened, and as little else as can be. No editor, no activity bar, no
// other views, no Content / Design switch: a narrow column of chapters and
// suggestions (ReaderColumn), and above the page a band to suggest a
// change on the text selected there (SuggestBox). The page is the
// Canvas, one chapter at a time; its own tools (zoom, fit, page) stay.
// When the server has a newer revision, a band under the heading says so
// and opens it (NewVersionBanner); with no session with the server, a band
// says so and offers to sign in (SignInNotice).
// The editor in charge reviews in the Sandbox as it is (readerView).

import { useEffect, type ReactNode } from 'react';
import { useSandboxDispatch, useSandboxLabels, useSandboxSelector } from '../context/SandboxContext.js';
import { canSuggest, type ServerLink } from '../server/connection.js';
import { NewVersionBanner } from '../server/RevisionNotices.js';
import { SignInNotice } from '../server/SignInNotice.js';
import { CanvasViewport } from '../viewport/canvas/CanvasViewport.js';
import { ChapterPaginator } from '../viewport/ChapterPaginator.js';
import { usePageSelectionWithoutEditor } from './readerSelection.js';
import { ReaderColumn } from './ReaderColumn.js';
import { SuggestBox } from './SuggestBox.js';
import { useReviewSession } from './useReviewSession.js';

/** The page on screen is the Canvas, a chapter at a time. */
function useReaderViewport(): void {
  const dispatch = useSandboxDispatch();
  const viewport = useSandboxSelector((s) => s.activeViewport);
  const scope = useSandboxSelector((s) => s.canvasScope);
  useEffect(() => {
    if (viewport !== 'canvas') dispatch({ type: 'SET_VIEWPORT', payload: 'canvas' });
  }, [viewport, dispatch]);
  useEffect(() => {
    if (scope !== 'chapter') dispatch({ type: 'SET_CANVAS_SCOPE', payload: 'chapter' });
  }, [scope, dispatch]);
}

export function ReaderLayout({ link, heading, cover, chrome }: {
  link: ServerLink;
  /** The page's level-1 heading. */
  heading: ReactNode;
  /** What covers the page while another book is on its way. */
  cover: ReactNode;
  /** The announcer, the portal host and the dialogs of the Sandbox. */
  chrome: ReactNode;
}) {
  const labels = useSandboxLabels();
  const session = useReviewSession(link);
  usePageSelectionWithoutEditor();
  useReaderViewport();
  const suggests = canSuggest(link);
  return (
    <div
      data-testid="review-reader"
      className="flex h-full w-full overflow-hidden max-[640px]:flex-col-reverse"
      style={{ backgroundColor: 'var(--background)', fontFamily: 'var(--font-sans, ui-sans-serif, system-ui, sans-serif)', overscrollBehavior: 'none' }}
    >
      <aside
        aria-label={labels.reviewSuggestions}
        className="flex w-[260px] shrink-0 flex-col border-e max-[640px]:max-h-[45%] max-[640px]:w-full max-[640px]:border-e-0 max-[640px]:border-t"
        style={{ borderColor: 'var(--rule)' }}
      >
        <ReaderColumn link={link} session={session} />
      </aside>
      <main id="main-content" tabIndex={-1} className="flex min-h-0 min-w-0 flex-1 flex-col outline-none">
        {heading}
        <SignInNotice banner link={link} />
        <NewVersionBanner link={link} client={session.client} />
        <ChapterPaginator />
        {suggests && session.client && (
          <section
            aria-label={labels.reviewReaderBand}
            className="shrink-0 border-b px-3 py-2 text-xs"
            style={{ borderColor: 'var(--rule)', backgroundColor: 'var(--surface)' }}
          >
            <SuggestBox banner link={link} client={session.client} book={session.book} onSent={session.reload} />
          </section>
        )}
        <div className="relative min-h-0 flex-1 overflow-hidden">
          <CanvasViewport />
          {cover}
        </div>
        {chrome}
      </main>
    </div>
  );
}
