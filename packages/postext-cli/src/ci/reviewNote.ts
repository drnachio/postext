// `postext diff --comment <host>` (#2000): the page-change summary posted on
// the merge request or pull request the CI job runs for, as one note that
// later runs edit in place. The note is found again by a marker at its
// start; the host, the request and the token come from the job's variables.
//
//   gitlab     POST/PUT /projects/:id/merge_requests/:iid/notes, with a
//              project or group access token in POSTEXT_GITLAB_TOKEN
//              (CI_JOB_TOKEN cannot write notes)
//   bitbucket  POST/PUT /2.0/repositories/:ws/:repo/pullrequests/:id/comments,
//              with POSTEXT_BITBUCKET_TOKEN (a repository access token, or
//              an API token / app password with POSTEXT_BITBUCKET_USER)
//   azure      POST threads / PATCH comments of the pull request, with
//              SYSTEM_ACCESSTOKEN (the build service's token)

export type ReviewHost = 'gitlab' | 'bitbucket' | 'azure';
export const REVIEW_HOSTS: readonly ReviewHost[] = ['gitlab', 'bitbucket', 'azure'];

/** GitLab and Azure DevOps hide an HTML comment; Bitbucket would print
 *  one, but drops an empty link reference definition. */
export const NOTE_MARKERS: Record<ReviewHost, string> = {
  gitlab: '<!-- postext-page-changes -->',
  azure: '<!-- postext-page-changes -->',
  bitbucket: '[//]: # (postext-page-changes)',
};

type Env = Readonly<Record<string, string | undefined>>;
type Fetch = (url: string, init: { method: string; headers: Record<string, string>; body?: string }) => Promise<{ ok: boolean; status: number; headers: { get(name: string): string | null }; json(): Promise<unknown>; text(): Promise<string> }>;

export interface NoteResult {
  /** posted: a new note; updated: the earlier one edited; skipped: nothing sent. */
  action: 'posted' | 'updated' | 'skipped';
  /** Why nothing was sent. */
  reason?: string;
  url?: string;
}

/** Where a host's API is and how to reach it, from the job's variables;
 *  a string says what is missing. */
interface Target {
  headers: Record<string, string>;
  /** Every earlier note: its id, its body, and (Azure) its thread. */
  list(): Promise<{ id: string; body: string; thread?: string }[]>;
  create(body: string): Promise<void>;
  update(note: { id: string; thread?: string }, body: string): Promise<void>;
  url: string;
}

class ApiError extends Error {}

async function call(fetcher: Fetch, url: string, method: string, headers: Record<string, string>, body?: unknown) {
  const res = await fetcher(url, { method, headers: body === undefined ? headers : { ...headers, 'Content-Type': 'application/json' }, ...(body === undefined ? {} : { body: JSON.stringify(body) }) });
  if (!res.ok) {
    const text = await res.text().catch(() => '');
    throw new ApiError(`${method} ${url.replace(/\?.*$/, '')}: HTTP ${res.status}${text ? ` ${text.slice(0, 200)}` : ''}`);
  }
  return res;
}

const trimSlash = (s: string) => s.replace(/\/+$/, '');

function gitlab(env: Env, fetcher: Fetch): Target | string {
  const api = env.CI_API_V4_URL;
  const project = env.CI_PROJECT_ID;
  const iid = env.CI_MERGE_REQUEST_IID;
  const token = env.POSTEXT_GITLAB_TOKEN;
  if (!api || !project || !iid) return 'not a merge request pipeline (CI_MERGE_REQUEST_IID is unset)';
  if (!token) return 'POSTEXT_GITLAB_TOKEN is unset (a project or group access token with the api scope; CI_JOB_TOKEN cannot write notes)';
  const headers = { 'PRIVATE-TOKEN': token };
  const notes = `${trimSlash(api)}/projects/${encodeURIComponent(project)}/merge_requests/${encodeURIComponent(iid)}/notes`;
  return {
    headers,
    url: notes,
    async list() {
      const out: { id: string; body: string }[] = [];
      for (let page = '1'; page;) {
        const res = await call(fetcher, `${notes}?per_page=100&sort=asc&page=${page}`, 'GET', headers);
        for (const n of (await res.json()) as { id: number; body: string }[]) out.push({ id: String(n.id), body: n.body ?? '' });
        page = res.headers.get('x-next-page') ?? '';
      }
      return out;
    },
    async create(body) { await call(fetcher, notes, 'POST', headers, { body }); },
    async update(note, body) { await call(fetcher, `${notes}/${note.id}`, 'PUT', headers, { body }); },
  };
}

function bitbucket(env: Env, fetcher: Fetch): Target | string {
  const ws = env.BITBUCKET_WORKSPACE;
  const repo = env.BITBUCKET_REPO_SLUG;
  const pr = env.BITBUCKET_PR_ID;
  const token = env.POSTEXT_BITBUCKET_TOKEN;
  const user = env.POSTEXT_BITBUCKET_USER;
  if (!ws || !repo || !pr) return 'not a pull request pipeline (BITBUCKET_PR_ID is unset)';
  if (!token) return 'POSTEXT_BITBUCKET_TOKEN is unset (a repository access token, or an API token with POSTEXT_BITBUCKET_USER)';
  const headers = { Authorization: user ? `Basic ${btoa(`${user}:${token}`)}` : `Bearer ${token}` };
  const api = trimSlash(env.POSTEXT_BITBUCKET_API ?? 'https://api.bitbucket.org/2.0');
  const comments = `${api}/repositories/${encodeURIComponent(ws)}/${encodeURIComponent(repo)}/pullrequests/${encodeURIComponent(pr)}/comments`;
  return {
    headers,
    url: comments,
    async list() {
      const out: { id: string; body: string }[] = [];
      for (let next: string | undefined = `${comments}?pagelen=100`; next;) {
        const page = (await (await call(fetcher, next, 'GET', headers)).json()) as { values?: { id: number; deleted?: boolean; content?: { raw?: string } }[]; next?: string };
        for (const c of page.values ?? []) if (!c.deleted) out.push({ id: String(c.id), body: c.content?.raw ?? '' });
        next = page.next;
      }
      return out;
    },
    async create(body) { await call(fetcher, comments, 'POST', headers, { content: { raw: body } }); },
    async update(note, body) { await call(fetcher, `${comments}/${note.id}`, 'PUT', headers, { content: { raw: body } }); },
  };
}

function azure(env: Env, fetcher: Fetch): Target | string {
  const org = env.SYSTEM_COLLECTIONURI;
  const project = env.SYSTEM_TEAMPROJECTID ?? env.SYSTEM_TEAMPROJECT;
  const repo = env.BUILD_REPOSITORY_ID;
  const pr = env.SYSTEM_PULLREQUEST_PULLREQUESTID;
  const token = env.SYSTEM_ACCESSTOKEN;
  if (!org || !project || !repo || !pr) return 'not a pull request build (SYSTEM_PULLREQUEST_PULLREQUESTID is unset)';
  if (!token) return 'SYSTEM_ACCESSTOKEN is unset (map it into the step: env: SYSTEM_ACCESSTOKEN: $(System.AccessToken))';
  const headers = { Authorization: `Bearer ${token}` };
  const threads = `${trimSlash(org)}/${encodeURIComponent(project)}/_apis/git/repositories/${encodeURIComponent(repo)}/pullRequests/${encodeURIComponent(pr)}/threads`;
  const v = 'api-version=7.1';
  return {
    headers,
    url: threads,
    async list() {
      const data = (await (await call(fetcher, `${threads}?${v}`, 'GET', headers)).json()) as { value?: { id: number; isDeleted?: boolean; comments?: { id: number; content?: string; isDeleted?: boolean }[] }[] };
      const out: { id: string; body: string; thread: string }[] = [];
      for (const t of data.value ?? []) {
        const first = t.comments?.[0];
        if (!t.isDeleted && first && !first.isDeleted) out.push({ id: String(first.id), body: first.content ?? '', thread: String(t.id) });
      }
      return out;
    },
    // status 1: active; commentType 1: text.
    async create(body) { await call(fetcher, `${threads}?${v}`, 'POST', headers, { comments: [{ parentCommentId: 0, content: body, commentType: 1 }], status: 1 }); },
    async update(note, body) { await call(fetcher, `${threads}/${note.thread}/comments/${note.id}?${v}`, 'PATCH', headers, { content: body }); },
  };
}

const TARGETS: Record<ReviewHost, (env: Env, fetcher: Fetch) => Target | string> = { gitlab, bitbucket, azure };

/** The note's text: the marker, the summary, and a link to the images. */
export function noteBody(host: ReviewHost, summary: string, artifactsUrl?: string): string {
  const link = artifactsUrl ? `\nThe changed pages, before | after | what changed: [${artifactsUrl.includes('/artifacts/browse') ? 'browse' : 'download'}](${artifactsUrl})\n` : '';
  return `${NOTE_MARKERS[host]}\n${summary.replace(/\n*$/, '\n')}${link}`;
}

/** Posts `summary` on the request the job runs for, or edits the note an
 *  earlier run posted. With `changed` false and no earlier note, posts
 *  nothing: a request that changes no page gets no note. */
export async function postReviewNote(host: ReviewHost, summary: string, opts: { env?: Env; fetch?: Fetch; artifactsUrl?: string; changed?: boolean } = {}): Promise<NoteResult> {
  const env = opts.env ?? process.env;
  const fetcher = opts.fetch ?? (fetch as unknown as Fetch);
  const target = TARGETS[host](env, fetcher);
  if (typeof target === 'string') return { action: 'skipped', reason: target };
  const body = noteBody(host, summary, opts.artifactsUrl);
  const marker = NOTE_MARKERS[host];
  const earlier = (await target.list()).filter((n) => n.body.startsWith(marker));
  const last = earlier[earlier.length - 1];
  if (last) {
    if (last.body === body) return { action: 'skipped', reason: 'the note already says this', url: target.url };
    await target.update(last, body);
    return { action: 'updated', url: target.url };
  }
  if (opts.changed === false) return { action: 'skipped', reason: 'no page changed' };
  await target.create(body);
  return { action: 'posted', url: target.url };
}
