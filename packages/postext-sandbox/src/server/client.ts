// The client of a shared-projects server (the server a team keeps a
// book on: accounts, a role per project, every revision of the book and
// the proofreaders' suggestions). The contract is the server's own (its
// API.md); this module only speaks it. No React, no storage: `fetch` is
// handed in, so tests answer it themselves.

/** A person's role on a project: designer, editor in charge, proofreader,
 *  reader. */
export type ServerRole = 'diseno' | 'jefe' | 'correccion' | 'lectura';

export interface ServerPerson {
  id: string;
  nombre: string;
}

export interface ServerAccount extends ServerPerson {
  correo?: string;
}

export interface ServerProject {
  id: string;
  nombre: string;
  papel: ServerRole;
  /** The current revision of the book; 0 before the first upload. */
  revision: number;
  actualizado?: string | null;
  por?: ServerPerson | null;
}

export interface ServerRevision {
  revision: number;
  fecha: string;
  por: ServerPerson | null;
  nota: string;
  bytes: number;
}

export type SuggestionKind = 'sustitucion' | 'insercion' | 'supresion' | 'comentario';
export type SuggestionState = 'abierta' | 'aceptada' | 'rechazada' | 'retirada';

/** Where a suggestion points in its chapter's Markdown: UTF-16 offsets of
 *  the revision it was made on, the text there and up to 32 characters
 *  on each side. */
export interface SuggestionAnchor {
  inicio: number;
  fin: number;
  antes: string;
  texto: string;
  despues: string;
}

export interface Suggestion {
  id: string;
  /** The chapter's `file` in the bundle of that revision. */
  capitulo: string;
  tituloCapitulo?: string | null;
  revision: number;
  ancla: SuggestionAnchor;
  tipo: SuggestionKind;
  nuevo: string;
  comentario: string;
  estado: SuggestionState;
  autor: ServerPerson;
  creada: string;
  decision: { por: ServerPerson; fecha: string; nota: string } | null;
  /** With `?revision=`: where its text is in that revision, or null. */
  anclaEnRevision?: { revision: number; inicio: number; fin: number } | null;
  desanclada?: boolean;
  /** Not the server's: the anchor carried past suggestions accepted here
   *  before the book was saved (see review/anchors `shiftRange`). */
  ajustada?: SuggestionAnchor | null;
}

/** What the author of an open suggestion may change: its new text, its
 *  comment, or withdraw it. */
export interface SuggestionPatch {
  nuevo?: string;
  comentario?: string;
  estado?: 'retirada';
}

export interface NewSuggestion {
  capitulo: string;
  revision: number;
  ancla: SuggestionAnchor;
  tipo: SuggestionKind;
  nuevo: string;
  comentario: string;
}

export type DeliveryState = 'pendiente' | 'aplicada' | 'descartada';

/** A delivery: a `.postext` with only some chapters (and their origin
 *  stamp), sent by whoever prepares the text, waiting in the project's
 *  inbox until someone applies it here. It never touches the book. */
export interface ServerDelivery {
  id: string;
  fecha: string;
  por: ServerPerson | null;
  nota: string;
  capitulos: { file: string; title: string }[];
  bytes: number;
  estado: DeliveryState;
  /** Who applied or discarded it, and the revision of the book that has
   *  it once saved. */
  decision?: { por: ServerPerson; fecha: string; revision: number | null; nota: string } | null;
}

/** A proofreader's word that they finished reviewing the book: the
 *  revision it was then and their own suggestions (open, and in all but
 *  the withdrawn). It closes nothing: suggesting goes on, and a newer one
 *  is that person's last word. */
export interface FinishedReview {
  id: string;
  fecha: string;
  por: ServerPerson;
  papel: ServerRole;
  revision: number;
  sugerencias: { abiertas: number; total: number };
  nota: string;
}

/** An answer of the server that is not a success: its status, its error
 *  key (`credenciales`, `conflicto`, `sin_permiso`…; `red` when the
 *  server could not be reached) and its message. A 409 on saving the book
 *  carries the server's current revision. */
export class ServerError extends Error {
  readonly status: number;
  readonly key: string;
  readonly revision?: number;
  constructor(status: number, key: string, message: string, revision?: number) {
    super(message);
    this.name = 'ServerError';
    this.status = status;
    this.key = key;
    if (revision !== undefined) this.revision = revision;
  }
}

export type FetchLike = (input: string, init?: RequestInit) => Promise<Response>;

/** A server address as typed, made one to call: trimmed, with no slash at
 *  the end; null when it is not an http(s) URL. */
export function normalizeServerUrl(raw: string): string | null {
  const text = raw.trim();
  if (!text) return null;
  let url: URL;
  try {
    url = new URL(text);
  } catch {
    return null;
  }
  if (url.protocol !== 'http:' && url.protocol !== 'https:') return null;
  return `${url.origin}${url.pathname.replace(/\/+$/, '')}`;
}

/** The revision an `ETag` names (`"12"`, `W/"12"`), or null. */
export function revisionOfEtag(etag: string | null): number | null {
  const m = etag ? /^\s*(?:W\/)?"?(\d+)"?\s*$/.exec(etag) : null;
  return m ? Number(m[1]) : null;
}

export interface ServerClient {
  readonly url: string;
  login(correo: string, contrasena: string): Promise<{ token: string; caduca: string; cuenta: ServerAccount }>;
  logout(): Promise<void>;
  me(): Promise<{ cuenta: ServerAccount; proyectos?: ServerProject[] }>;
  projects(): Promise<ServerProject[]>;
  revisions(projectId: string): Promise<ServerRevision[]>;
  /** The book of the current revision, or of `revision`. */
  book(projectId: string, revision?: number): Promise<{ bytes: Uint8Array; revision: number }>;
  /** Upload the book over revision `base` (0 for the first). Throws a
   *  ServerError 409 carrying the current revision when it moved on. */
  saveBook(projectId: string, bytes: Uint8Array, base: number, note?: string): Promise<ServerRevision>;
  suggestions(projectId: string, opts?: { estado?: SuggestionState; revision?: number }): Promise<Suggestion[]>;
  createSuggestion(projectId: string, suggestion: NewSuggestion): Promise<Suggestion>;
  /** Change or withdraw one's own open suggestion. */
  editSuggestion(projectId: string, suggestionId: string, patch: SuggestionPatch): Promise<Suggestion>;
  decide(projectId: string, suggestionId: string, decision: 'aceptada' | 'rechazada', nota?: string): Promise<Suggestion>;
  /** The project's inbox of deliveries, the newest first. */
  deliveries(projectId: string, opts?: { estado?: DeliveryState }): Promise<ServerDelivery[]>;
  /** A delivery's `.postext`. */
  delivery(projectId: string, deliveryId: string): Promise<Uint8Array>;
  /** Mark a delivery applied (again, with the revision that has it, once
   *  saved) or discarded. */
  markDelivery(projectId: string, deliveryId: string, mark: { estado: 'aplicada' | 'descartada'; revision?: number; nota?: string }): Promise<ServerDelivery>;
  /** Every suggestion with its decision, as the server's CSV. */
  suggestionsCsv(projectId: string): Promise<Uint8Array>;
  /** Say one has finished reviewing the book (its current revision). */
  finishReview(projectId: string, note?: string): Promise<FinishedReview>;
  /** Every finished-review notice, the newest first; with `desde` (ISO),
   *  only the later ones. */
  finishedReviews(projectId: string, opts?: { desde?: string }): Promise<FinishedReview[]>;
  /** Withdraw a notice: its author's, or anyone's to the editor in charge. */
  withdrawFinished(projectId: string, noticeId: string): Promise<void>;
}

/** A client for the server at `url` (normalized), with the session `token`
 *  when there is one. `onSessionEnd` hears a 401 to a call made with the
 *  token: the session is no longer good (it expired, or was closed). */
export function createServerClient(opts: { url: string; token?: string | null; fetch?: FetchLike; onSessionEnd?: () => void }): ServerClient {
  const base = opts.url.replace(/\/+$/, '');
  const doFetch: FetchLike = opts.fetch ?? ((input, init) => globalThis.fetch(input, init));
  const token = opts.token ?? null;
  const path = (p: string) => `${base}${p}`;
  const project = (id: string) => `/api/proyectos/${encodeURIComponent(id)}`;

  const call = async (p: string, init: RequestInit = {}): Promise<Response> => {
    const headers = new Headers(init.headers);
    if (token) headers.set('Authorization', `Bearer ${token}`);
    let res: Response;
    try {
      res = await doFetch(path(p), { ...init, headers, cache: 'no-store' });
    } catch (err) {
      throw new ServerError(0, 'red', err instanceof Error ? err.message : String(err));
    }
    if (!res.ok) {
      if (res.status === 401 && token) opts.onSessionEnd?.();
      throw await errorOf(res);
    }
    return res;
  };
  const json = async <T>(p: string, init: RequestInit = {}): Promise<T> => (await call(p, init)).json() as Promise<T>;
  const send = <T>(method: string, p: string, body: unknown): Promise<T> =>
    json<T>(p, { method, headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) });
  const bytesOf = async (res: Response) => new Uint8Array(await res.arrayBuffer());

  return {
    url: base,
    login: (correo, contrasena) => send('POST', '/api/sesion', { correo, contrasena }),
    logout: async () => {
      await call('/api/sesion', { method: 'DELETE' });
    },
    me: () => json('/api/yo'),
    projects: () => json('/api/proyectos'),
    revisions: (id) => json(`${project(id)}/revisiones`),
    book: async (id, revision) => {
      const res = await call(`${project(id)}/libro${revision !== undefined ? `?revision=${revision}` : ''}`);
      const rev = revisionOfEtag(res.headers.get('ETag')) ?? revision;
      if (rev === undefined || rev === null) throw new ServerError(res.status, 'sin_etag', 'The server did not say which revision this is.');
      return { bytes: await bytesOf(res), revision: rev };
    },
    saveBook: (id, bytes, baseRevision, note) => {
      const headers: Record<string, string> = { 'Content-Type': 'application/zip', 'If-Match': `"${baseRevision}"` };
      if (note && note.trim()) headers['X-Nota'] = encodeURIComponent(note.trim());
      return json(`${project(id)}/libro`, { method: 'PUT', headers, body: bytes as BodyInit });
    },
    suggestions: (id, q = {}) => {
      const params = new URLSearchParams();
      if (q.estado) params.set('estado', q.estado);
      if (q.revision !== undefined) params.set('revision', String(q.revision));
      const qs = params.toString();
      return json(`${project(id)}/sugerencias${qs ? `?${qs}` : ''}`);
    },
    createSuggestion: (id, s) => send('POST', `${project(id)}/sugerencias`, s),
    editSuggestion: (id, sid, patch) => send('PATCH', `${project(id)}/sugerencias/${encodeURIComponent(sid)}`, patch),
    decide: (id, sid, decision, nota) =>
      send('POST', `${project(id)}/sugerencias/${encodeURIComponent(sid)}/decision`, { decision, ...(nota ? { nota } : {}) }),
    deliveries: (id, q = {}) => json(`${project(id)}/entregas${q.estado ? `?estado=${encodeURIComponent(q.estado)}` : ''}`),
    delivery: async (id, eid) => bytesOf(await call(`${project(id)}/entregas/${encodeURIComponent(eid)}`)),
    markDelivery: (id, eid, mark) => send('POST', `${project(id)}/entregas/${encodeURIComponent(eid)}/estado`, mark),
    suggestionsCsv: async (id) => bytesOf(await call(`${project(id)}/sugerencias.csv`)),
    finishReview: (id, note) => send('POST', `${project(id)}/terminadas`, note && note.trim() ? { nota: note.trim() } : {}),
    finishedReviews: (id, q = {}) => json(`${project(id)}/terminadas${q.desde ? `?desde=${encodeURIComponent(q.desde)}` : ''}`),
    withdrawFinished: async (id, tid) => {
      await call(`${project(id)}/terminadas/${encodeURIComponent(tid)}`, { method: 'DELETE' });
    },
  };
}

/** The ServerError of a failed answer, read from its JSON body when it has
 *  one. */
async function errorOf(res: Response): Promise<ServerError> {
  let key = `http_${res.status}`;
  let message = res.statusText || `HTTP ${res.status}`;
  let revision: number | undefined;
  try {
    const body = (await res.json()) as { error?: unknown; mensaje?: unknown; revision?: unknown };
    if (typeof body.error === 'string') key = body.error;
    if (typeof body.mensaje === 'string') message = body.mensaje;
    if (typeof body.revision === 'number') revision = body.revision;
  } catch {
    // Not JSON (a proxy's page): the status says enough.
  }
  return new ServerError(res.status, key, message, revision);
}
