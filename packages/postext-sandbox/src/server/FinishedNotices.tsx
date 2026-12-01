'use client';

// The finished-review notices of the revision open, for the editor in
// charge, in the linked book's box: a line for each person who said they
// finished it (their last word), with the date, the suggestions they left
// open and their note. With none (or no answer) nothing shows.

import { useEffect, useState } from 'react';
import { CheckCircle2 } from 'lucide-react';
import { useSandboxLabels, useSandboxSelector } from '../context/SandboxContext.js';
import { lastNoticeByPerson, openCountText } from '../review/finishedReviews.js';
import type { FinishedReview, ServerClient } from './client.js';
import type { ServerLink } from './connection.js';
import { serverErrorText, serverShortDate } from './useServer.js';

const WARN = { color: 'var(--pt-warning, #d97706)' };

export function FinishedNotices({ link, client }: { link: ServerLink; client: ServerClient }) {
  const labels = useSandboxLabels();
  const locale = useSandboxSelector((s) => s.locale);
  const [list, setList] = useState<FinishedReview[]>([]);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let live = true;
    client.finishedReviews(link.projectId).then(
      (all) => { if (live) { setList(lastNoticeByPerson(all, link.revision)); setError(null); } },
      (err: unknown) => { if (live) setError(serverErrorText(labels, err, link.url)); },
    );
    return () => { live = false; };
  }, [client, link.projectId, link.revision, link.url, labels]);

  if (list.length === 0 && !error) return null;
  return (
    <section aria-label={labels.reviewFinishedNotices} className="flex flex-col gap-1" data-testid="finished-notices">
      <ul className="m-0 flex list-none flex-col gap-1 p-0">
        {list.map((n) => (
          <li key={n.id} className="flex flex-col text-[11px]" data-notice={n.id}>
            <span className="flex items-baseline gap-1.5" style={{ overflowWrap: 'anywhere' }}>
              <CheckCircle2 size={12} aria-hidden="true" className="shrink-0 self-center text-(--brand)" />
              {labels.reviewFinishedBy
                .replace('__name__', () => n.por.nombre)
                .replace('__n__', String(n.revision))
                .replace('__date__', () => serverShortDate(n.fecha, locale))
                .replace('__open__', () => openCountText(labels.reviewOpenCountOne, labels.reviewOpenCount, n.sugerencias.abiertas))}
            </span>
            {n.nota && <span className="ps-[18px] italic text-(--slate)" style={{ overflowWrap: 'anywhere' }}>{n.nota}</span>}
          </li>
        ))}
      </ul>
      {error && <p role="alert" className="m-0 text-[11px]" style={WARN}>{error}</p>}
    </section>
  );
}
