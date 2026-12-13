// Merge-request notes and several reports a run (#2000): `postext diff
// --comment` against mocked GitLab, Bitbucket and Azure DevOps APIs, and
// `--report-format a,b --report-file x,y`.
import { describe, expect, it } from 'bun:test';
import { NOTE_MARKERS, noteBody, postReviewNote } from '../ci/reviewNote';
import { reportTargets } from '../ci/reportFormats';

interface Call { url: string; method: string; headers: Record<string, string>; body?: unknown }

/** A fetch that answers from `routes` (method + URL without the host's
 *  query, or a function) and records every call. */
function mockApi(routes: (call: Call) => { status?: number; json?: unknown; headers?: Record<string, string> }) {
  const calls: Call[] = [];
  const fetcher = async (url: string, init: { method: string; headers: Record<string, string>; body?: string }) => {
    const call: Call = { url, method: init.method, headers: init.headers, ...(init.body ? { body: JSON.parse(init.body) } : {}) };
    calls.push(call);
    const r = routes(call);
    const status = r.status ?? 200;
    return {
      ok: status < 300,
      status,
      headers: { get: (name: string) => r.headers?.[name.toLowerCase()] ?? null },
      json: async () => r.json,
      text: async () => JSON.stringify(r.json ?? ''),
    };
  };
  return { calls, fetcher };
}

const GITLAB = {
  CI_API_V4_URL: 'https://gitlab.example/api/v4',
  CI_PROJECT_ID: '42',
  CI_MERGE_REQUEST_IID: '7',
  POSTEXT_GITLAB_TOKEN: 'glpat-test',
};
const NOTES = 'https://gitlab.example/api/v4/projects/42/merge_requests/7/notes';

describe('postext diff --comment gitlab', () => {
  it('posts a new note when none carries the marker', async () => {
    const { calls, fetcher } = mockApi((c) => (c.method === 'GET' ? { json: [{ id: 1, body: 'Looks good' }] } : { status: 201, json: {} }));
    const r = await postReviewNote('gitlab', '### Page changes\n\n2 changed\n', { env: GITLAB, fetch: fetcher, artifactsUrl: 'https://gitlab.example/-/jobs/9/artifacts/browse/postext-diff/pages' });
    expect(r.action).toBe('posted');
    expect(calls.map((c) => `${c.method} ${c.url}`)).toEqual([`GET ${NOTES}?per_page=100&sort=asc&page=1`, `POST ${NOTES}`]);
    expect(calls[0]!.headers['PRIVATE-TOKEN']).toBe('glpat-test');
    const body = (calls[1]!.body as { body: string }).body;
    expect(body.startsWith(`${NOTE_MARKERS.gitlab}\n### Page changes`)).toBe(true);
    expect(body).toContain('[browse](https://gitlab.example/-/jobs/9/artifacts/browse/postext-diff/pages)');
  });

  it('edits the last marked note, reading every page of notes', async () => {
    const { calls, fetcher } = mockApi((c) => {
      if (c.method === 'PUT') return { json: {} };
      if (c.url.endsWith('page=1')) return { json: [{ id: 3, body: `${NOTE_MARKERS.gitlab}\nold` }], headers: { 'x-next-page': '2' } };
      return { json: [{ id: 5, body: `${NOTE_MARKERS.gitlab}\nolder run` }, { id: 6, body: 'a reply' }], headers: { 'x-next-page': '' } };
    });
    const r = await postReviewNote('gitlab', 'new\n', { env: GITLAB, fetch: fetcher });
    expect(r.action).toBe('updated');
    expect(calls.filter((c) => c.method === 'GET')).toHaveLength(2);
    const put = calls.find((c) => c.method === 'PUT')!;
    expect(put.url).toBe(`${NOTES}/5`);
    expect(put.body).toEqual({ body: `${NOTE_MARKERS.gitlab}\nnew\n` });
  });

  it('sends nothing when the note already says it, or when no page changed and there is no note', async () => {
    const same = mockApi(() => ({ json: [{ id: 3, body: noteBody('gitlab', 'same\n') }] }));
    expect((await postReviewNote('gitlab', 'same\n', { env: GITLAB, fetch: same.fetcher })).action).toBe('skipped');
    expect(same.calls).toHaveLength(1);
    const none = mockApi(() => ({ json: [] }));
    const r = await postReviewNote('gitlab', 'No page changed\n', { env: GITLAB, fetch: none.fetcher, changed: false });
    expect(r).toEqual({ action: 'skipped', reason: 'no page changed' });
    expect(none.calls.map((c) => c.method)).toEqual(['GET']);
  });

  it('still edits an earlier note when no page changed any more', async () => {
    const { calls, fetcher } = mockApi((c) => (c.method === 'GET' ? { json: [{ id: 3, body: `${NOTE_MARKERS.gitlab}\n2 changed` }] } : { json: {} }));
    expect((await postReviewNote('gitlab', 'No page changed\n', { env: GITLAB, fetch: fetcher, changed: false })).action).toBe('updated');
    expect(calls.at(-1)!.method).toBe('PUT');
  });

  it('skips outside a merge request pipeline and without a token, calling nothing', async () => {
    const { calls, fetcher } = mockApi(() => ({ json: [] }));
    const { CI_MERGE_REQUEST_IID: _, ...branch } = GITLAB;
    expect((await postReviewNote('gitlab', 'x', { env: branch, fetch: fetcher })).reason).toContain('not a merge request pipeline');
    const { POSTEXT_GITLAB_TOKEN: __, ...noToken } = GITLAB;
    expect((await postReviewNote('gitlab', 'x', { env: { ...noToken, CI_JOB_TOKEN: 'job' }, fetch: fetcher })).reason).toContain('CI_JOB_TOKEN cannot write notes');
    expect(calls).toHaveLength(0);
  });

  it('fails with the HTTP status the API answered', async () => {
    const { fetcher } = mockApi(() => ({ status: 403, json: { message: '403 Forbidden' } }));
    await expect(postReviewNote('gitlab', 'x', { env: GITLAB, fetch: fetcher })).rejects.toThrow('HTTP 403');
  });
});

describe('postext diff --comment bitbucket', () => {
  const env = { BITBUCKET_WORKSPACE: 'ws', BITBUCKET_REPO_SLUG: 'book', BITBUCKET_PR_ID: '12', POSTEXT_BITBUCKET_TOKEN: 'tok' };
  const COMMENTS = 'https://api.bitbucket.org/2.0/repositories/ws/book/pullrequests/12/comments';

  it('follows next pages, ignores deleted comments and edits the marked one', async () => {
    const { calls, fetcher } = mockApi((c) => {
      if (c.method === 'PUT') return { json: {} };
      if (c.url.endsWith('pagelen=100')) return { json: { values: [{ id: 1, deleted: true, content: { raw: `${NOTE_MARKERS.bitbucket}\nx` } }], next: `${COMMENTS}?page=2` } };
      return { json: { values: [{ id: 2, content: { raw: `${NOTE_MARKERS.bitbucket}\nold` } }] } };
    });
    expect((await postReviewNote('bitbucket', 'new', { env, fetch: fetcher })).action).toBe('updated');
    expect(calls[0]!.headers.Authorization).toBe('Bearer tok');
    const put = calls.at(-1)!;
    expect(put.url).toBe(`${COMMENTS}/2`);
    expect(put.body).toEqual({ content: { raw: `${NOTE_MARKERS.bitbucket}\nnew\n` } });
  });

  it('posts with basic authentication when a user is given', async () => {
    const { calls, fetcher } = mockApi((c) => (c.method === 'GET' ? { json: { values: [] } } : { status: 201, json: {} }));
    expect((await postReviewNote('bitbucket', 'new', { env: { ...env, POSTEXT_BITBUCKET_USER: 'me@example.com' }, fetch: fetcher })).action).toBe('posted');
    expect(calls[1]!.headers.Authorization).toBe(`Basic ${btoa('me@example.com:tok')}`);
    expect(calls[1]!.body).toEqual({ content: { raw: `${NOTE_MARKERS.bitbucket}\nnew\n` } });
  });
});

describe('postext diff --comment azure', () => {
  const env = {
    SYSTEM_COLLECTIONURI: 'https://dev.azure.com/org/',
    SYSTEM_TEAMPROJECT: 'Books',
    BUILD_REPOSITORY_ID: 'repo-id',
    SYSTEM_PULLREQUEST_PULLREQUESTID: '31',
    SYSTEM_ACCESSTOKEN: 'sat',
  };
  const THREADS = 'https://dev.azure.com/org/Books/_apis/git/repositories/repo-id/pullRequests/31/threads';

  it('opens a thread with the summary', async () => {
    const { calls, fetcher } = mockApi((c) => (c.method === 'GET' ? { json: { value: [{ id: 8, comments: [{ id: 1, content: 'review' }] }] } } : { json: {} }));
    expect((await postReviewNote('azure', 'new', { env, fetch: fetcher })).action).toBe('posted');
    expect(calls[0]!.url).toBe(`${THREADS}?api-version=7.1`);
    expect(calls[1]!.headers.Authorization).toBe('Bearer sat');
    expect(calls[1]!.body).toEqual({ comments: [{ parentCommentId: 0, content: `${NOTE_MARKERS.azure}\nnew\n`, commentType: 1 }], status: 1 });
  });

  it('edits the first comment of the marked thread', async () => {
    const { calls, fetcher } = mockApi((c) => (c.method === 'GET' ? { json: { value: [{ id: 8, comments: [{ id: 1, content: `${NOTE_MARKERS.azure}\nold` }, { id: 2, content: 'thanks' }] }] } } : { json: {} }));
    expect((await postReviewNote('azure', 'new', { env, fetch: fetcher })).action).toBe('updated');
    expect(calls[1]!.method).toBe('PATCH');
    expect(calls[1]!.url).toBe(`${THREADS}/8/comments/1?api-version=7.1`);
  });

  it('says how to map the token when it is missing', async () => {
    const { SYSTEM_ACCESSTOKEN: _, ...rest } = env;
    expect((await postReviewNote('azure', 'x', { env: rest })).reason).toContain('$(System.AccessToken)');
  });
});

describe('--report-format with several formats', () => {
  it('pairs formats and files in order', () => {
    expect(reportTargets('gitlab,junit', 'gl.json,junit.xml')).toEqual([{ format: 'gitlab', file: 'gl.json' }, { format: 'junit', file: 'junit.xml' }]);
    expect(reportTargets('github', undefined)).toEqual([{ format: 'github' }]);
    expect(reportTargets(undefined, undefined)).toEqual([]);
  });
  it('says what is wrong', () => {
    expect(reportTargets('gitlab,junit', 'gl.json')).toContain('as many files');
    expect(reportTargets('gitlab,nope', 'a,b')).toContain('"nope"');
    expect(reportTargets('junit,junit', 'a,b')).toContain('twice');
  });
});
