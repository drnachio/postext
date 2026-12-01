'use client';

// The review, under the Manuscript panel's editor while review mode is on:
// what to suggest for the text selected (on a page, or here), the book's
// suggestions, and for the editor in charge the decisions and the save
// that follows them. The suggestions are fetched from the server against
// the revision the book was opened at, and their places marked on the
// pages.

import { canDecide, canSuggest, type ServerLink } from '../server/connection.js';
import { ServerLinkBox } from '../server/ServerLinkBox.js';
import { SignInNotice } from '../server/SignInNotice.js';
import { SuggestBox } from './SuggestBox.js';
import { SuggestionList } from './SuggestionList.js';
import { useReviewSession } from './useReviewSession.js';

export function ReviewPane({ link }: { link: ServerLink }) {
  const { client, data, book, reload } = useReviewSession(link);

  return (
    <div
      data-testid="review-pane"
      className="flex max-h-[55%] shrink-0 flex-col gap-2 overflow-y-auto border-t px-3 py-2 text-xs"
      style={{ borderColor: 'var(--rule)' }}
    >
      <SignInNotice link={link} />
      {client && canSuggest(link) && <SuggestBox link={link} client={client} book={book} onSent={reload} />}
      {/* The editor in charge saves the suggestions applied from here. */}
      {client && canDecide(link) && <ServerLinkBox compact />}
      <SuggestionList link={link} client={client} book={book} data={data} onChanged={reload} />
    </div>
  );
}
