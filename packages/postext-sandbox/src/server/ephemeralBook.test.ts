import { describe, expect, it } from 'vitest';
import { carriedOver, copiesToForget, leftoverToReopen, linkedBookAmong, opensEphemeral, sessionEnded, sessionKey } from './ephemeralBook.js';
import { createServerStore, type KeyValueStorage, type ServerLink } from './connection.js';

// Whoever reads or proofreads a server's book opens it without keeping a
// copy; whoever saves it keeps theirs.

const link = (over: Partial<ServerLink> = {}): ServerLink => ({
  url: 'http://srv', projectId: 'p_1', projectName: 'Neuro', revision: 3, role: 'correccion', locale: 'es', files: {}, ...over,
});

function memoryStorage(): KeyValueStorage & { data: Map<string, string> } {
  const data = new Map<string, string>();
  return { data, getItem: (k) => data.get(k) ?? null, setItem: (k, v) => void data.set(k, v), removeItem: (k) => void data.delete(k) };
}

describe('which book a role opens', () => {
  it('is ephemeral for a proofreader or a reader, a kept copy for whoever saves', () => {
    expect(opensEphemeral('correccion')).toBe(true);
    expect(opensEphemeral('lectura')).toBe(true);
    expect(opensEphemeral('jefe')).toBe(false);
    expect(opensEphemeral('diseno')).toBe(false);
  });

  it('opens again the book of its kind linked at that revision', () => {
    const links: Record<string, ServerLink> = {
      'kept-1': link(),
      'ephemeral-a': link(),
      'ephemeral-old': link({ revision: 2 }),
      'ephemeral-ro': link({ readOnly: true }),
      'kept-jefe': link({ role: 'jefe' }),
    };
    const of = (id: string) => links[id] ?? null;
    const ids = Object.keys(links);
    expect(linkedBookAmong(ids, of, 'http://srv', 'p_1', 3, 'correccion')).toBe('ephemeral-a');
    expect(linkedBookAmong(ids, of, 'http://srv', 'p_1', 2, 'lectura')).toBe('ephemeral-old');
    expect(linkedBookAmong(ids, of, 'http://srv', 'p_1', 3, 'jefe')).toBe('kept-1');
    expect(linkedBookAmong(ids, of, 'http://other', 'p_1', 3, 'correccion')).toBeNull();
  });
});

describe('the copies kept before books were ephemeral', () => {
  it('are the stored books of that project linked to read or proofread, never another', () => {
    const links: Record<string, ServerLink> = {
      'kept-proof': link(),
      'kept-read': link({ role: 'lectura', revision: 1, readOnly: true }),
      'kept-jefe': link({ role: 'jefe' }),
      'kept-design': link({ role: 'diseno' }),
      'kept-other': link({ projectId: 'p_2' }),
      'kept-other-server': link({ url: 'http://elsewhere' }),
      'ephemeral-now': link(),
    };
    const ids = [...Object.keys(links), 'not-linked'];
    expect(copiesToForget(ids, (id) => links[id] ?? null, 'http://srv', 'p_1')).toEqual(['kept-proof', 'kept-read']);
  });
});

describe('a reload', () => {
  it('opens again the last ephemeral book, keeping what its link gathered at that revision', () => {
    const before = { 'ephemeral-a': link({ revision: 2 }), 'ephemeral-b': link({ moved: { s_1: { text: 'x' } as never }, applied: ['s_2'] }) };
    expect(leftoverToReopen(before)?.revision).toBe(3);
    expect(leftoverToReopen({})).toBeNull();
    expect(carriedOver(link(), before)).toMatchObject({ moved: { s_1: { text: 'x' } }, applied: ['s_2'] });
    expect(carriedOver(link({ revision: 4 }), before).moved).toBeUndefined();
  });

  it('finds the links of ephemeral books in the session storage, not the browser\'s', () => {
    const local = memoryStorage();
    const session = memoryStorage();
    const store = createServerStore(local, session);
    store.setLink('ephemeral-a', link());
    store.setLink('kept-1', link({ role: 'jefe' }));
    expect(JSON.parse(local.data.get('postext-sandbox-server-links')!)).toHaveProperty('kept-1');
    expect(local.data.get('postext-sandbox-server-links')).not.toContain('ephemeral-a');
    const reloaded = createServerStore(local, session);
    expect(reloaded.link('ephemeral-a')).toBeNull();
    expect(Object.keys(reloaded.leftovers())).toEqual(['ephemeral-a']);
    reloaded.setLink('ephemeral-b', link());
    expect(reloaded.leftovers()).toEqual({});
    expect(Object.keys(JSON.parse(session.data.get('postext-sandbox-server-ephemeral-links')!))).toEqual(['ephemeral-b']);
    reloaded.clearEphemeral();
    expect(session.data.size).toBe(0);
    expect(reloaded.link('ephemeral-b')).toBeNull();
    expect(reloaded.link('kept-1')?.role).toBe('jefe');
  });
});

describe('the end of a session', () => {
  it('is disconnecting, a session gone, or another account or server; not the first one heard', () => {
    const ana = sessionKey({ url: 'http://srv', account: { id: 'c_a' } });
    const bea = sessionKey({ url: 'http://srv', account: { id: 'c_b' } });
    expect(sessionEnded(null, ana)).toBe(false);
    expect(sessionEnded('', ana)).toBe(false);
    expect(sessionEnded(ana, ana)).toBe(false);
    expect(sessionEnded(ana, '')).toBe(true);
    expect(sessionEnded(ana, bea)).toBe(true);
    expect(sessionEnded(ana, sessionKey({ url: 'http://other', account: { id: 'c_a' } }))).toBe(true);
  });
});
