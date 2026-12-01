import { describe, expect, it } from 'vitest';
import { createServerClient, normalizeServerUrl, revisionOfEtag, ServerError, type FetchLike } from './client.js';

// The shared-projects server's client, against a fetch that answers as the
// server's contract says.

interface Call {
  url: string;
  method: string;
  headers: Headers;
  body: unknown;
}

function fakeFetch(answer: (call: Call) => Response): { fetch: FetchLike; calls: Call[] } {
  const calls: Call[] = [];
  const fetch: FetchLike = async (url, init = {}) => {
    const call = { url, method: init.method ?? 'GET', headers: new Headers(init.headers), body: init.body };
    calls.push(call);
    return answer(call);
  };
  return { fetch, calls };
}

const json = (status: number, body: unknown, headers: Record<string, string> = {}) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json', ...headers } });

describe('server addresses', () => {
  it('takes an http(s) address without its last slash, and nothing else', () => {
    expect(normalizeServerUrl(' https://postext.casa.es/ ')).toBe('https://postext.casa.es');
    expect(normalizeServerUrl('http://127.0.0.1:8710')).toBe('http://127.0.0.1:8710');
    expect(normalizeServerUrl('https://casa.es/extranet//')).toBe('https://casa.es/extranet');
    expect(normalizeServerUrl('ftp://casa.es')).toBeNull();
    expect(normalizeServerUrl('casa')).toBeNull();
    expect(normalizeServerUrl('')).toBeNull();
  });

  it('reads the revision of an ETag', () => {
    expect(revisionOfEtag('"12"')).toBe(12);
    expect(revisionOfEtag('W/"3"')).toBe(3);
    expect(revisionOfEtag(null)).toBeNull();
    expect(revisionOfEtag('"abc"')).toBeNull();
  });
});

describe('the client', () => {
  it('signs in with the email and password and sends the token after', async () => {
    const { fetch, calls } = fakeFetch((c) => (c.url.endsWith('/api/sesion')
      ? json(200, { token: 'tok', caduca: '2026-11-26T00:00:00Z', cuenta: { id: 'c1', nombre: 'Ana' } })
      : json(200, [])));
    const anon = createServerClient({ url: 'http://srv/', fetch });
    const session = await anon.login('ana@casa.es', 'secreta-larga');
    expect(session.token).toBe('tok');
    expect(calls[0]).toMatchObject({ url: 'http://srv/api/sesion', method: 'POST' });
    expect(JSON.parse(calls[0]!.body as string)).toEqual({ correo: 'ana@casa.es', contrasena: 'secreta-larga' });
    expect(calls[0]!.headers.get('Authorization')).toBeNull();
    const client = createServerClient({ url: 'http://srv', token: 'tok', fetch });
    await client.projects();
    expect(calls[1]).toMatchObject({ url: 'http://srv/api/proyectos', method: 'GET' });
    expect(calls[1]!.headers.get('Authorization')).toBe('Bearer tok');
    await client.logout();
    expect(calls[2]).toMatchObject({ url: 'http://srv/api/sesion', method: 'DELETE' });
  });

  it('turns an error answer into a ServerError with its key and message', async () => {
    const { fetch } = fakeFetch(() => json(401, { error: 'credenciales', mensaje: 'Correo o contraseña incorrectos.' }));
    const err = await createServerClient({ url: 'http://srv', fetch }).login('a', 'b').catch((e: unknown) => e);
    expect(err).toBeInstanceOf(ServerError);
    expect(err).toMatchObject({ status: 401, key: 'credenciales', message: 'Correo o contraseña incorrectos.' });
  });

  it('tells when a call with the session is refused (the session ended), and not otherwise', async () => {
    let ended = 0;
    const onSessionEnd = () => void ended++;
    const refused = fakeFetch(() => json(401, { error: 'sin_sesion', mensaje: 'Sesión caducada.' }));
    await expect(createServerClient({ url: 'http://srv', token: 't', fetch: refused.fetch, onSessionEnd }).suggestions('p_1')).rejects.toMatchObject({ status: 401 });
    expect(ended).toBe(1);
    // A wrong password at signing in is not a session ending.
    await createServerClient({ url: 'http://srv', fetch: refused.fetch, onSessionEnd }).login('a', 'b').catch(() => undefined);
    const forbidden = fakeFetch(() => json(403, { error: 'sin_permiso', mensaje: 'No.' }));
    await createServerClient({ url: 'http://srv', token: 't', fetch: forbidden.fetch, onSessionEnd }).projects().catch(() => undefined);
    expect(ended).toBe(1);
  });

  it('says when the server cannot be reached', async () => {
    const fetch: FetchLike = async () => {
      throw new TypeError('Failed to fetch');
    };
    await expect(createServerClient({ url: 'http://srv', fetch }).projects()).rejects.toMatchObject({ status: 0, key: 'red' });
  });

  it('downloads the book with its revision', async () => {
    const { fetch, calls } = fakeFetch(() => new Response(new Uint8Array([0x50, 0x4b, 1]), { status: 200, headers: { ETag: '"7"' } }));
    const client = createServerClient({ url: 'http://srv', token: 't', fetch });
    const book = await client.book('p_0123456789abcdef');
    expect(book.revision).toBe(7);
    expect([...book.bytes]).toEqual([0x50, 0x4b, 1]);
    await client.book('p_0123456789abcdef', 3);
    expect(calls[1]!.url).toBe('http://srv/api/proyectos/p_0123456789abcdef/libro?revision=3');
  });

  it('saves the book over the revision it started from, with its note', async () => {
    const { fetch, calls } = fakeFetch(() => json(201, { revision: 8, fecha: 'x', por: { id: 'c1', nombre: 'Ana' }, nota: 'Aplicadas: s_1', bytes: 3 }));
    const client = createServerClient({ url: 'http://srv', token: 't', fetch });
    const entry = await client.saveBook('p_1', new Uint8Array([1, 2, 3]), 7, ' Aplicadas: s_1 ');
    expect(entry.revision).toBe(8);
    expect(calls[0]!.method).toBe('PUT');
    expect(calls[0]!.headers.get('If-Match')).toBe('"7"');
    expect(decodeURIComponent(calls[0]!.headers.get('X-Nota')!)).toBe('Aplicadas: s_1');
    expect(calls[0]!.headers.get('Content-Type')).toBe('application/zip');
  });

  it('carries the current revision of a conflict', async () => {
    const { fetch } = fakeFetch(() => json(409, { error: 'conflicto', mensaje: 'El libro ha cambiado.', revision: 9 }));
    const err = await createServerClient({ url: 'http://srv', token: 't', fetch }).saveBook('p_1', new Uint8Array([1]), 7).catch((e: unknown) => e);
    expect(err).toMatchObject({ status: 409, key: 'conflicto', revision: 9 });
  });

  it('lists, creates and decides suggestions', async () => {
    const { fetch, calls } = fakeFetch((c) => json(c.method === 'GET' ? 200 : 201, c.method === 'GET' ? [] : { id: 's_1' }));
    const client = createServerClient({ url: 'http://srv', token: 't', fetch });
    await client.suggestions('p_1', { estado: 'abierta', revision: 4 });
    expect(calls[0]!.url).toBe('http://srv/api/proyectos/p_1/sugerencias?estado=abierta&revision=4');
    const ancla = { inicio: 1, fin: 3, antes: 'a', texto: 'bc', despues: 'd' };
    await client.createSuggestion('p_1', { capitulo: 'chapters/01.md', revision: 4, ancla, tipo: 'sustitucion', nuevo: 'x', comentario: '' });
    expect(JSON.parse(calls[1]!.body as string)).toMatchObject({ capitulo: 'chapters/01.md', ancla, tipo: 'sustitucion' });
    await client.decide('p_1', 's_1', 'rechazada');
    expect(calls[2]).toMatchObject({ url: 'http://srv/api/proyectos/p_1/sugerencias/s_1/decision', method: 'POST' });
    expect(JSON.parse(calls[2]!.body as string)).toEqual({ decision: 'rechazada' });
  });

  it('changes and withdraws one\'s own suggestion', async () => {
    const { fetch, calls } = fakeFetch(() => json(200, { id: 's_1' }));
    const client = createServerClient({ url: 'http://srv', token: 't', fetch });
    await client.editSuggestion('p_1', 's_1', { nuevo: 'grave', comentario: 'Léxico.' });
    expect(calls[0]).toMatchObject({ url: 'http://srv/api/proyectos/p_1/sugerencias/s_1', method: 'PATCH' });
    expect(JSON.parse(calls[0]!.body as string)).toEqual({ nuevo: 'grave', comentario: 'Léxico.' });
    await client.editSuggestion('p_1', 's_1', { estado: 'retirada' });
    expect(JSON.parse(calls[1]!.body as string)).toEqual({ estado: 'retirada' });
  });

  it('lists the inbox, downloads a delivery and marks it', async () => {
    const { fetch, calls } = fakeFetch((c) => (c.url.endsWith('/entregas/e_1')
      ? new Response(new Uint8Array([0x50, 0x4b, 2]), { status: 200, headers: { 'Content-Type': 'application/zip' } })
      : json(200, c.method === 'GET' ? [{ id: 'e_1', estado: 'pendiente' }] : { id: 'e_1', estado: 'aplicada' })));
    const client = createServerClient({ url: 'http://srv', token: 't', fetch });
    expect(await client.deliveries('p_1', { estado: 'pendiente' })).toEqual([{ id: 'e_1', estado: 'pendiente' }]);
    expect(calls[0]).toMatchObject({ url: 'http://srv/api/proyectos/p_1/entregas?estado=pendiente', method: 'GET' });
    await client.deliveries('p_1');
    expect(calls[1]!.url).toBe('http://srv/api/proyectos/p_1/entregas');
    expect([...await client.delivery('p_1', 'e_1')]).toEqual([0x50, 0x4b, 2]);
    expect(calls[2]!.headers.get('Authorization')).toBe('Bearer t');
    await client.markDelivery('p_1', 'e_1', { estado: 'aplicada', revision: 9 });
    expect(calls[3]).toMatchObject({ url: 'http://srv/api/proyectos/p_1/entregas/e_1/estado', method: 'POST' });
    expect(JSON.parse(calls[3]!.body as string)).toEqual({ estado: 'aplicada', revision: 9 });
  });

  it('says a review is finished, lists the notices and withdraws one', async () => {
    const notice = { id: 't_1', fecha: '2026-11-26T10:40:00Z', por: { id: 'c2', nombre: 'Correctora' }, papel: 'correccion', revision: 3, sugerencias: { abiertas: 4, total: 6 }, nota: 'Sin dudas.' };
    const { fetch, calls } = fakeFetch((c) => json(c.method === 'POST' ? 201 : 200, c.method === 'GET' ? [notice] : c.method === 'POST' ? notice : { retirada: 't_1' }));
    const client = createServerClient({ url: 'http://srv', token: 't', fetch });
    expect(await client.finishReview('p_1', ' Sin dudas. ')).toEqual(notice);
    expect(calls[0]).toMatchObject({ url: 'http://srv/api/proyectos/p_1/terminadas', method: 'POST' });
    expect(JSON.parse(calls[0]!.body as string)).toEqual({ nota: 'Sin dudas.' });
    await client.finishReview('p_1', '  ');
    expect(JSON.parse(calls[1]!.body as string)).toEqual({});
    expect(await client.finishedReviews('p_1')).toEqual([notice]);
    expect(calls[2]).toMatchObject({ url: 'http://srv/api/proyectos/p_1/terminadas', method: 'GET' });
    await client.finishedReviews('p_1', { desde: '2026-11-26T10:00:00Z' });
    expect(calls[3]!.url).toBe('http://srv/api/proyectos/p_1/terminadas?desde=2026-11-26T10%3A00%3A00Z');
    await client.withdrawFinished('p_1', 't_1');
    expect(calls[4]).toMatchObject({ url: 'http://srv/api/proyectos/p_1/terminadas/t_1', method: 'DELETE' });
    expect(calls[4]!.headers.get('Authorization')).toBe('Bearer t');
  });
});
