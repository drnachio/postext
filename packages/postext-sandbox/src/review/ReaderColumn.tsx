'use client';

// The proofreader's column, beside the page: the book's chapters, numbered,
// the one on screen marked (a click goes to another); the suggestions under
// them; to a proofreader, Finish the review over the foot (FinishReview);
// and a small foot with the project, the revision and Disconnect. The
// foot's Books button opens the Books panel in the column (to connect
// again, or open another book) until Back is pressed.

import { useEffect, useRef, useState } from 'react';
import { ArrowLeft, Library, LogOut } from 'lucide-react';
import { useSandboxDispatch, useSandboxLabels, useSandboxSelector } from '../context/SandboxContext.js';
import { serverStore, useServerConnection, type ServerLink } from '../server/connection.js';
import { needsSignIn, useSignInRequest } from '../server/signIn.js';
import { useServerClient } from '../server/useServer.js';
import { ProjectsPanel } from '../sidebar/ProjectsPanel.js';
import { Button, IconButton, cn } from '../ui/index.js';
import { FinishReview } from './FinishReview.js';
import { SuggestionList } from './SuggestionList.js';
import type { ReviewSession } from './useReviewSession.js';

export function ReaderColumn({ link, session }: { link: ServerLink; session: ReviewSession }) {
  const labels = useSandboxLabels();
  const [books, setBooks] = useState(false);
  useSignInBooks(link, setBooks);
  if (books) {
    return (
      <div className="flex min-h-0 flex-1 flex-col">
        <div className="flex shrink-0 items-center border-b px-2 py-1" style={{ borderColor: 'var(--rule)' }}>
          <Button size="xs" variant="ghost" icon={<ArrowLeft size={12} aria-hidden="true" className="rtl:-scale-x-100" />} onClick={() => setBooks(false)}>
            {labels.reviewReaderBack}
          </Button>
        </div>
        <div className="flex min-h-0 flex-1 flex-col">
          <ProjectsPanel />
        </div>
      </div>
    );
  }
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <ChapterNav />
      <div className="min-h-0 flex-1 overflow-y-auto border-t px-3 py-2 text-xs" style={{ borderColor: 'var(--rule)' }}>
        <SuggestionList simple link={link} client={session.client} book={session.book} data={session.data} onChanged={session.reload} />
      </div>
      {session.client && link.role === 'correccion' && !link.readOnly && (
        <FinishReview key={`${link.projectId}:${link.revision}`} link={link} client={session.client} data={session.data} onChanged={session.reload} />
      )}
      <ReaderFoot link={link} onBooks={() => setBooks(true)} />
    </div>
  );
}

/** Sign in (SignInNotice) opens the Books panel in the column; once
 *  signed in to the book's server, the column goes back to the book. */
function useSignInBooks(link: ServerLink, setBooks: (open: boolean) => void): void {
  const request = useSignInRequest();
  const conn = useServerConnection();
  const asked = useRef<number | null>(request?.n ?? null);
  const signingIn = useRef(false);
  useEffect(() => {
    if (!request || request.n === asked.current) return;
    asked.current = request.n;
    signingIn.current = true;
    setBooks(true);
  }, [request, setBooks]);
  const lost = needsSignIn(link, conn);
  useEffect(() => {
    if (lost || !signingIn.current) return;
    signingIn.current = false;
    setBooks(false);
  }, [lost, setBooks]);
}

function ChapterNav() {
  const labels = useSandboxLabels();
  const dispatch = useSandboxDispatch();
  const chapters = useSandboxSelector((s) => s.chapters);
  const activeChapterId = useSandboxSelector((s) => s.activeChapterId);
  return (
    <nav aria-label={labels.navChapters} className="max-h-[40%] shrink-0 overflow-y-auto py-1.5">
      <h2 className="m-0 px-3 pb-1 text-[11px] font-semibold pt-caps tracking-wide text-(--slate)">{labels.navChapters}</h2>
      <ol className="m-0 list-none p-0">
        {chapters.map((c, i) => {
          const active = c.id === activeChapterId;
          return (
            <li key={c.id}>
              <button
                type="button"
                aria-current={active ? 'page' : undefined}
                onClick={() => { if (!active) dispatch({ type: 'SET_ACTIVE_CHAPTER', payload: c.id }); }}
                className={cn(
                  'flex w-full cursor-pointer items-baseline gap-2 border-0 border-s-2 bg-transparent px-3 py-1 text-start text-xs',
                  'focus-visible:outline-2 focus-visible:-outline-offset-2 outline-(--brand)',
                  active ? 'border-(--brand) font-semibold text-(--foreground)' : 'border-transparent text-(--slate) hover:text-(--foreground)',
                )}
                style={active ? { backgroundColor: 'var(--surface)' } : undefined}
              >
                <span className="w-5 shrink-0 text-end tabular-nums">{i + 1}.</span>
                <span className="min-w-0 flex-1 truncate">{c.title}</span>
              </button>
            </li>
          );
        })}
      </ol>
    </nav>
  );
}

function ReaderFoot({ link, onBooks }: { link: ServerLink; onBooks: () => void }) {
  const labels = useSandboxLabels();
  const client = useServerClient();
  const disconnect = async () => {
    serverStore().setConnection(null);
    // The token goes from this browser even when the server cannot be told.
    await client?.logout().catch(() => undefined);
  };
  return (
    <div className="flex shrink-0 items-center gap-1 border-t px-3 py-1.5 text-[11px] text-(--slate)" style={{ borderColor: 'var(--rule)' }}>
      <span className="min-w-0 flex-1 truncate" title={link.projectName}>
        {labels.reviewReaderStatus.replace('__project__', () => link.projectName).replace('__n__', String(link.revision))}
      </span>
      <IconButton label={labels.reviewReaderBooks} icon={<Library size={13} />} onClick={onBooks} />
      {client && (
        <Button size="xs" variant="ghost" icon={<LogOut size={12} aria-hidden="true" />} onClick={() => void disconnect()}>
          {labels.serverDisconnect}
        </Button>
      )}
    </div>
  );
}
