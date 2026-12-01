'use client';

// A linked book with no session with its server (signIn.ts): over the
// proofreader's page, or at the top of the linked book's box, a warning
// that nothing of the server's is heard, and Sign in, which opens Books ›
// Shared projects with the address written. Signing in brings the
// server's back (suggestions, notices, the revision): everything that
// talks to it follows the session.

import { CloudOff, LogIn } from 'lucide-react';
import { useSandboxDispatch, useSandboxLabels } from '../context/SandboxContext.js';
import { Button } from '../ui/index.js';
import { useServerConnection } from './connection.js';
import { needsSignIn, requestSignIn } from './signIn.js';

export function SignInNotice({ link, banner = false }: { link: { url: string } | null; banner?: boolean }) {
  const labels = useSandboxLabels();
  const dispatch = useSandboxDispatch();
  const conn = useServerConnection();
  if (!link || !needsSignIn(link, conn)) return null;
  const signIn = () => {
    requestSignIn(link.url);
    dispatch({ type: 'SET_PANEL', payload: 'projects' });
  };
  return (
    <section
      role="alert"
      data-testid="server-sign-in-notice"
      className={banner ? 'flex shrink-0 flex-wrap items-center gap-2 border-b px-3 py-1.5 text-xs' : 'flex flex-wrap items-center gap-2 rounded px-2 py-1.5 text-[11px]'}
      style={{ borderColor: 'var(--rule)', backgroundColor: 'color-mix(in srgb, var(--pt-warning, #d97706) 14%, var(--surface))' }}
    >
      <CloudOff size={13} aria-hidden="true" className="shrink-0" style={{ color: 'var(--pt-warning, #d97706)' }} />
      <span className="min-w-0 flex-1 font-medium" style={{ overflowWrap: 'anywhere' }}>{labels.serverSessionLost}</span>
      <Button size="xs" variant="primary" icon={<LogIn size={12} aria-hidden="true" />} onClick={signIn}>
        {labels.serverSignIn}
      </Button>
    </section>
  );
}
