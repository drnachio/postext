// Feed the same edited DOCX bytes to all session hosts. Prepare them once
// with the standard library, independently of the Rust reader.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

export function wordCases(cases, data, library, python) {
  const id = 'desk/../one';
  const keep = 'Beta paragraph. 🐚\r\n';
  data.reviewDocxText = keep + '\r\n**Delta bold.**\r\n\r\n*Epsilon italic.*\r\n';
  data.concurrentDocx = data.reviewDocxText.replace('Delta', 'Changed');
  data.otherManuscript = 'Three cheers for the new year.\n';
  data.reviewDocxBook = JSON.stringify({
    version: 2, configVersion: 29, id: 'replay', name: 'Review',
    chapters: [{ file: 'one.md', title: 'One' }],
  });
  const doc = {
    format: 'docx', word: { chapters: [{ id }], createdAt: '2026-03-08T10:12:34.125Z' },
    metadata: { modified: '2026-03-08T10:12:34Z' },
  };
  const open = text => [
    [{ op: 'file', name: 'preset.json' }, 'reviewDocxBook'],
    [{ op: 'file', name: 'one.md' }, text],
    [{ op: 'open', kind: 'project' }],
  ];
  const session = library.session();
  try {
    for (const [{ op, ...fields }, key] of open('reviewDocxText')) {
      session.request(op, fields, key && Buffer.from(data[key]));
    }
    const original = session.request('wordDocument', doc);
    const script = fileURLToPath(new URL('./word-passages.py', import.meta.url));
    const files = spawnSync(python, ['-B', script, '--session'], { input: original });
    if (files.status !== 0) throw Error(files.error?.message ?? files.stderr.toString());
    for (const [name, encoded] of Object.entries(JSON.parse(files.stdout))) {
      const key = name + 'Docx';
      assert.ok(!(key in data));
      data[key] = Buffer.from(encoded, 'base64');
    }
    data.savedDocxReview = JSON.stringify(session.request('wordRebuild', doc, data.lostDocx));
  } finally {
    session.close();
  }
  const status = { op: 'wordReviewStatus' };
  const review = { op: 'wordReview', ids: [id] };
  const restored = { ...review, rebuilt: true };
  const source = [{ op: 'source', chapter: 0 }];
  const saved = [{ op: 'file', name: 'review/rebuilt.json' }, 'savedDocxReview'];
  cases.wordReturned = [
    [status, 'returnedDocx'], [status, 'swappedDocx'], [status, 'lostDocx'], ...open('reviewDocxText'),
    [{ op: 'wordDocument', ...doc }], [review, 'returnedDocx'], [review, 'swappedDocx'], [review, 'lostDocx'],
    [{ op: 'wordRebuild', ...doc }, 'returnedDocx'], [{ op: 'wordRebuild', ...doc }, 'lostDocx'], source,
  ];
  cases.wordUnmarked = [
    [status, 'unmarkedDocx'], ...open('otherManuscript'), [{ op: 'wordRebuild', ...doc }, 'unmarkedDocx'], source,
  ];
  cases.wordUnmarkedOriginal = [
    ...open('reviewDocxText'), [{ op: 'wordRebuild', ...doc }, 'unmarkedDocx'], source,
  ];
  cases.wordRecovered = [
    saved, ...open('reviewDocxText'), [restored, 'swappedDocx'], [restored, 'lostDocx'], [restored, 'returnedDocx'], source,
  ];
  cases.wordConcurrent = [
    saved, ...open('concurrentDocx'), [review, 'returnedDocx'], [restored, 'lostDocx'], source,
  ];
  return results => {
    const { wordReturned: direct, wordRecovered: recovered, wordConcurrent: concurrentDocx } = results;
    const { wordUnmarked: unmarked, wordUnmarkedOriginal: original } = results;
    for (const replies of [unmarked, original]) {
      assert.ok(replies.every(answer => !answer?.failure));
    }
    assert.equal(unmarked[0], 'lost');
    assert.equal(unmarked[4], null);
    assert.equal(Buffer.from(unmarked[5].base64, 'base64').toString(), data.otherManuscript);
    assert.equal(original[3].map.exportId, direct[7].exportId);
    assert.equal(Buffer.from(original[4].base64, 'base64').toString(), data.reviewDocxText);
    assert.deepEqual(direct.slice(0, 3), ['embedded', 'lost', 'lost']);
    for (const answer of [direct[8], direct[9], recovered[4]]) assert.equal(answer.failure, 'archive');
    assert.equal(direct[10], null);
    assert.deepEqual(direct[11], JSON.parse(data.savedDocxReview));
    assert.equal(direct[11].map.exportId, direct[7].exportId);
    assert.equal(recovered[5].rebuilt, true);
    assert.deepEqual(recovered[6], direct[7]);
    for (const change of [direct[7], recovered[5]]) {
      assert.equal(change.changed, true);
      assert.deepEqual(change.updates, [{ kind: 'markdown', chapter: 0, text: keep }]);
      const [edit] = change.edits;
      assert.equal(change.edits.length, 1);
      assert.equal(edit.chapter, id);
      assert.equal(edit.status, 'applied');
      assert.equal(data.reviewDocxText.slice(edit.start, edit.end), edit.before);
      assert.equal(data.reviewDocxText.slice(0, edit.start) + edit.after + data.reviewDocxText.slice(edit.end), keep);
    }
    for (const change of concurrentDocx.slice(4, 6)) {
      assert.equal(change.changed, false);
      assert.deepEqual(change.updates, []);
      assert.deepEqual(change.edits.map(e => e.reason), ['changed-since-export']);
    }
    for (const replies of [direct, recovered, concurrentDocx]) {
      const expected = replies === concurrentDocx ? data.concurrentDocx : data.reviewDocxText;
      assert.equal(Buffer.from(replies.at(-1).base64, 'base64').toString(), expected);
    }
  };
}
