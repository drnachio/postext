'use client';

// The Books panel's Shared projects group: connect to the team's server
// (its address, an email and a password, exchanged for a session token
// kept in this browser), the projects it shares with you and your role in
// each, and opening one's book. Folded and empty until used: a Sandbox
// that never connects shows one closed row here and nothing else changes.

import { useCallback, useEffect, useId, useState } from 'react';
import { ChevronRight, LogOut, RefreshCw } from 'lucide-react';
import { useSandboxLabels } from '../context/SandboxContext.js';
import { Button, Collapsible, IconButton } from '../ui/index.js';
import { createServerClient, normalizeServerUrl, type ServerProject } from './client.js';
import { serverStore, useServerConnection } from './connection.js';
import { ServerLinkBox } from './ServerLinkBox.js';
import { ServerProjectRow } from './ServerProjectRow.js';
import { SignInNotice } from './SignInNotice.js';
import { serverErrorText, useServerClient } from './useServer.js';
import { accountText, sharedLinkStep } from './sharedLink.js';
import { useSignInRequest } from './signIn.js';
import { usePendingSharedLink } from './useSharedLink.js';

const FIELD = 'min-w-0 w-full rounded border border-(--pt-control-border) bg-transparent px-1.5 py-1 text-xs';

export function ServerSection() {
  const labels = useSandboxLabels();
  const conn = useServerConnection();
  const pending = usePendingSharedLink();
  const signIn = useSignInRequest();
  const [open, setOpen] = useState(conn !== null || pending !== null || signIn !== null);
  // A link waiting for a connection, or Sign in on a linked book, unfolds
  // the group.
  useEffect(() => {
    if (pending || signIn) setOpen(true);
  }, [pending, signIn]);
  return (
    <section className="mt-4" aria-label={labels.serverGroup}>
      <ServerLinkBox />
      {pending?.reopen && <div className="mb-2"><SignInNotice link={pending} /></div>}
      <Collapsible.Root open={open} onOpenChange={setOpen}>
        <Collapsible.Trigger className="flex w-full cursor-pointer items-center gap-1 rounded border-0 bg-transparent px-0 py-1 text-start text-[13px] font-semibold pt-caps tracking-wide text-(--slate) hover:text-(--foreground) focus-visible:outline-2 focus-visible:outline-offset-1 outline-(--brand-hover)">
          <ChevronRight size={12} aria-hidden="true" className="rtl:-scale-x-100" style={{ transform: open ? 'rotate(90deg)' : undefined, transition: 'transform 200ms ease' }} />
          {labels.serverGroup}
        </Collapsible.Trigger>
        <Collapsible.Panel data-postext-collapsible="">
          <div className="flex flex-col gap-2 pt-1 pb-2">
            <p className="m-0 text-[11px] text-(--slate)">{labels.serverIntro}</p>
            {conn ? <ServerProjects /> : <ConnectForm />}
          </div>
        </Collapsible.Panel>
      </Collapsible.Root>
    </section>
  );
}

function ConnectForm() {
  const labels = useSandboxLabels();
  const ids = useId();
  const pending = usePendingSharedLink();
  const signIn = useSignInRequest();
  const [url, setUrl] = useState(() => pending?.url ?? signIn?.url ?? serverStore().lastUrl());
  useEffect(() => {
    if (pending) setUrl(pending.url);
  }, [pending]);
  useEffect(() => {
    if (signIn) setUrl(signIn.url);
  }, [signIn]);
  const [email, setEmail] = useState('');
  const [password, setPassword] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    const normalized = normalizeServerUrl(url);
    if (!normalized) {
      setError(labels.serverUrlInvalid);
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const session = await createServerClient({ url: normalized }).login(email.trim(), password);
      serverStore().setConnection({ url: normalized, token: session.token, account: session.cuenta, expires: session.caduca });
    } catch (err) {
      setError(serverErrorText(labels, err, normalized));
    } finally {
      setPassword('');
      setBusy(false);
    }
  };

  return (
    <form className="flex flex-col gap-1.5" onSubmit={(e) => void submit(e)}>
      {pending && !pending.reopen && <p role="status" className="m-0 text-[11px] font-medium">{labels.serverLinkSignIn}</p>}
      <label htmlFor={`${ids}-url`} className="text-[11px] text-(--slate)">{labels.serverUrl}</label>
      <input id={`${ids}-url`} type="url" inputMode="url" autoComplete="url" placeholder="https://" value={url} onChange={(e) => setUrl(e.target.value)} className={FIELD} dir="ltr" required />
      <label htmlFor={`${ids}-email`} className="text-[11px] text-(--slate)">{labels.serverEmail}</label>
      <input id={`${ids}-email`} type="email" autoComplete="username" value={email} onChange={(e) => setEmail(e.target.value)} className={FIELD} dir="ltr" required />
      <label htmlFor={`${ids}-password`} className="text-[11px] text-(--slate)">{labels.serverPassword}</label>
      <input id={`${ids}-password`} type="password" autoComplete="current-password" value={password} onChange={(e) => setPassword(e.target.value)} className={FIELD} required />
      {error && <p role="alert" className="m-0 text-[11px]" style={{ color: 'var(--pt-warning, #d97706)' }}>{error}</p>}
      <div>
        <Button type="submit" variant="primary" size="xs" disabled={busy}>{busy ? labels.serverConnecting : labels.serverConnect}</Button>
      </div>
    </form>
  );
}

function ServerProjects() {
  const labels = useSandboxLabels();
  const conn = useServerConnection();
  const client = useServerClient();
  const pending = usePendingSharedLink();
  const [projects, setProjects] = useState<ServerProject[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);

  const load = useCallback(async () => {
    if (!client) return;
    setLoading(true);
    setError(null);
    try {
      setProjects(await client.projects());
    } catch (err) {
      setError(serverErrorText(labels, err, client.url));
    } finally {
      setLoading(false);
    }
  }, [client, labels]);

  useEffect(() => {
    void load();
  }, [load]);

  const disconnect = async () => {
    const c = client;
    serverStore().setConnection(null);
    // The token goes from this browser even when the server cannot be told.
    await c?.logout().catch(() => undefined);
  };

  if (!conn || !client) return null;
  return (
    <div className="flex flex-col gap-1.5">
      <div className="flex items-center gap-1">
        <p className="m-0 min-w-0 flex-1 text-[11px]" style={{ overflowWrap: 'anywhere' }}>
          {labels.serverSignedIn.replace('__name__', () => conn.account.nombre).replace('__server__', () => conn.url)}
        </p>
        <IconButton label={labels.serverRefresh} icon={<RefreshCw size={13} />} onClick={() => void load()} disabled={loading} />
        <IconButton label={labels.serverDisconnect} icon={<LogOut size={13} />} onClick={() => void disconnect()} />
      </div>
      {pending && pending.url !== conn.url && (
        <p role="status" className="m-0 text-[11px] font-medium" style={{ overflowWrap: 'anywhere' }}>{labels.serverLinkOtherServer.replace('__server__', () => pending.url)}</p>
      )}
      {pending && sharedLinkStep(pending, conn) === 'otherAccount' && (
        <div role="status" className="flex flex-col items-start gap-1">
          <p className="m-0 text-[11px] font-medium" style={{ overflowWrap: 'anywhere' }}>{labels.serverLinkOtherAccount.replace('__account__', () => accountText(conn.account))}</p>
          <Button variant="primary" size="xs" onClick={() => void disconnect()}>{labels.serverLinkChangeAccount}</Button>
        </div>
      )}
      {error && <p role="alert" className="m-0 text-[11px]" style={{ color: 'var(--pt-warning, #d97706)' }}>{error}</p>}
      {projects && projects.length === 0 && <p className="m-0 text-[11px] text-(--slate)">{labels.serverProjectsEmpty}</p>}
      {projects && projects.length > 0 && (
        <ul className="m-0 flex list-none flex-col p-0" aria-label={labels.serverGroup}>
          {projects.map((p) => <ServerProjectRow key={p.id} project={p} client={client} />)}
        </ul>
      )}
    </div>
  );
}
