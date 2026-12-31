import {test} from 'node:test';
import {deepEqual, rejects, throws} from 'node:assert/strict';
import {mkdtempSync, mkdirSync, rmSync, writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {gzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import {recordedFace, verifyRecording} from './replay.mjs';

const digest = (data, n) => createHash('sha256').update(data).digest('hex').slice(0, n);
const scratch = t => {
  const work = mkdtempSync(join(tmpdir(), 'postext-recording-'));
  t.after(() => rmSync(work, {recursive: true, force: true}));
  return work;
};

test('a frozen replay reads every input and the complete uncompressed reference of a single run', async t => {
  const work = scratch(t);
  const add = (edition, stamp) => {
    const dir = join(work, 'cases', edition);
    mkdirSync(dir, {recursive: true});
    const cases = gzipSync('{}');
    const pages = '{"chapter":0}\n{"chapter":1}\n';
    const info = {edition, stamp, inputs: digest(cases, 24), sha: digest(pages, 16)};
    writeFileSync(join(dir, 'info.json'), JSON.stringify(info));
    writeFileSync(join(dir, 'cases.json.gz'), cases);
    writeFileSync(join(dir, 'ref.jsonl.gz'), gzipSync(pages));
    return dir;
  };
  const en = add('guide.en', 'first');
  add('guide.es', 'first');
  add('guide.fr', 'second');
  await verifyRecording(work, ['guide.en', 'guide.es']);
  await rejects(verifyRecording(work, ['guide.en', 'guide.fr']), /different source revisions/);
  await rejects(verifyRecording(work, ['missing']), /ENOENT/);
  writeFileSync(join(en, 'ref.jsonl.gz'), gzipSync('{"chapter":0}\n'));
  await rejects(verifyRecording(work, ['guide.en']), /changed 1.x reference/);
  writeFileSync(join(en, 'cases.json.gz'), gzipSync('[]'));
  await rejects(verifyRecording(work, ['guide.en']), /changed recorded inputs/);
});

test('a worker gets precisely the bytes of a recorded font', t => {
  const work = scratch(t);
  const dir = join(work, 'cases', 'fonts');
  mkdirSync(dir, {recursive: true});
  const data = new Uint8Array([9, 3, 5]);
  const name = digest(data, 24);
  writeFileSync(join(dir, name), data);
  deepEqual(new Uint8Array(recordedFace(work, name)), data);
  writeFileSync(join(dir, name), data.subarray(0, 2));
  throws(() => recordedFace(work, name), /changed recorded font/);
  throws(() => recordedFace(work, '../font'), /invalid recorded font name/);
});
