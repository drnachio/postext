import { describe, expect, it } from 'vitest';
import { zipBundle } from 'postext/bundle';
import { chapterFilesOf, chapterFilesOfBundle, chapterForSuggestion } from './chapterFiles.js';
import { canDecide, canSave, canSuggest, createServerStore, textLocked, type KeyValueStorage, type ServerLink } from './connection.js';

// What the Sandbox remembers of a shared-projects server, and which
// chapter of the book on screen each file of the server's bundle is.

function memoryStorage(): KeyValueStorage & { data: Map<string, string> } {
  const data = new Map<string, string>();
  return { data, getItem: (k) => data.get(k) ?? null, setItem: (k, v) => void data.set(k, v), removeItem: (k) => void data.delete(k) };
}

const link = (over: Partial<ServerLink> = {}): ServerLink => ({
  url: 'http://srv', projectId: 'p_1', projectName: 'Neuro', revision: 3, role: 'jefe', locale: 'es', files: { c1: 'chapters/01.md' }, ...over,
});

describe('the connection store', () => {
  it('keeps the address and the token, never a password, and forgets the token on disconnecting', () => {
    const storage = memoryStorage();
    const store = createServerStore(storage);
    store.setConnection({ url: 'http://srv', token: 'tok', account: { id: 'c1', nombre: 'Ana' } });
    expect(JSON.parse(storage.data.get('postext-sandbox-server')!)).toEqual({ url: 'http://srv', token: 'tok', account: { id: 'c1', nombre: 'Ana' } });
    expect(createServerStore(storage).connection()?.token).toBe('tok');
    store.setConnection(null);
    expect(storage.data.has('postext-sandbox-server')).toBe(false);
    expect(createServerStore(storage).lastUrl()).toBe('http://srv');
  });

  it('links local books, updates and drops links, and tells listeners', () => {
    const storage = memoryStorage();
    const store = createServerStore(storage);
    let heard = 0;
    store.subscribe(() => heard++);
    store.setLink('local-1', link());
    store.updateLink('local-1', { revision: 4, applied: ['s_1'] });
    expect(createServerStore(storage).link('local-1')).toMatchObject({ revision: 4, applied: ['s_1'] });
    expect(store.link('other')).toBeNull();
    store.setLink('local-1', null);
    expect(storage.data.has('postext-sandbox-server-links')).toBe(false);
    expect(heard).toBe(3);
  });

  it('works without storage', () => {
    const store = createServerStore(null);
    store.setLink('a', link());
    expect(store.link('a')?.projectId).toBe('p_1');
  });

  it('gives each role what it may do', () => {
    expect([canSave(link()), canSuggest(link()), canDecide(link()), textLocked(link())]).toEqual([true, true, true, false]);
    const proof = link({ role: 'correccion' });
    expect([canSave(proof), canSuggest(proof), canDecide(proof), textLocked(proof)]).toEqual([false, true, false, true]);
    const design = link({ role: 'diseno' });
    expect([canSave(design), canSuggest(design), canDecide(design), textLocked(design)]).toEqual([true, false, false, false]);
    const old = link({ readOnly: true });
    expect([canSave(old), canSuggest(old), canDecide(old), textLocked(old)]).toEqual([false, false, false, true]);
    expect(textLocked(null)).toBe(false);
  });
});

describe('chapters and bundle files', () => {
  const manifest = {
    version: 2, id: 'prueba', name: 'Prueba', locale: 'es',
    chapters: [{ title: 'Portadilla', file: 'chapters/es/00-portadilla.md' }, { title: 'Capítulo 1', file: 'chapters/es/01-capitulo-1.md' }],
  };

  it('pairs the book\'s chapters with the bundle\'s files in order', () => {
    expect(chapterFilesOf(manifest, 'es', ['a', 'b'])).toEqual({ a: 'chapters/es/00-portadilla.md', b: 'chapters/es/01-capitulo-1.md' });
    expect(chapterFilesOf(manifest, 'es', ['a'])).toBeNull();
    expect(chapterFilesOf({ nope: true }, 'es', ['a'])).toBeNull();
  });

  it('reads them from a bundle\'s bytes', () => {
    const enc = (s: string) => new TextEncoder().encode(s);
    const zip = zipBundle({ 'preset.json': enc(JSON.stringify(manifest)), 'chapters/es/00-portadilla.md': enc('x'), 'chapters/es/01-capitulo-1.md': enc('y') });
    expect(chapterFilesOfBundle(zip, 'es', ['a', 'b'])).toEqual({ a: 'chapters/es/00-portadilla.md', b: 'chapters/es/01-capitulo-1.md' });
    expect(chapterFilesOfBundle(new Uint8Array([1, 2]), 'es', ['a'])).toBeNull();
  });

  it('finds a suggestion\'s chapter by its file, else by its one title', () => {
    const files = { a: 'chapters/es/00-portadilla.md', b: 'chapters/es/01-capitulo-1.md' };
    const chapters = [{ id: 'a', title: 'Portadilla' }, { id: 'b', title: 'Capítulo 1' }];
    expect(chapterForSuggestion(files, chapters, { capitulo: 'chapters/es/01-capitulo-1.md' })).toBe('b');
    expect(chapterForSuggestion(files, chapters, { capitulo: 'chapters/es/01-old.md', tituloCapitulo: 'Capítulo 1' })).toBe('b');
    expect(chapterForSuggestion(files, chapters, { capitulo: 'chapters/es/09.md', tituloCapitulo: 'Otro' })).toBeNull();
  });
});
