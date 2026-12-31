// The same transport is used locally and on the machine with no JS.
import {strict as assert} from 'node:assert';
import {test} from 'node:test';
import {requestsRust, repliesRust} from './session-rust.mjs';

const suite = {cases: {
  start: [[{op: 'register'}, 'face'], [{op: 'view'}]],
  again: [[{op: 'bad'}]],
}};
const payload = Buffer.from([1, 0, 0xff, 2]);
function word(n) {
  const b = Buffer.alloc(4);
  b.writeUInt32LE(n);
  return b;
}

test('replay sends one copy of each resource and resets the host between groups', () => {
  const parts = [word(1), word(payload.length), payload];
  for (const [op, index] of [['register', 1], ['view', 0], ['bad', 0]]) {
    if (op !== 'view') parts.push(word(0), word(0));
    const message = Buffer.from(JSON.stringify({op, version: 1}));
    parts.push(word(message.length), word(index), message);
  }
  assert.deepEqual(requestsRust(suite, {face: payload}), Buffer.concat(parts));
});

test('decode binary results, JSON and errors and reject a partial or surplus reply', () => {
  const values = [Buffer.from('{"id":7}'), payload, Buffer.from('{"code":"bad","message":"!"}')];
  const replies = Buffer.concat(values.flatMap((v, i) => [word(i), word(v.length), v]));
  assert.deepEqual(repliesRust(suite, replies), {
    start: [{id: 7}, {base64: payload.toString('base64')}],
    again: [{failure: 'bad', message: '!'}],
  });
  assert.throws(() => repliesRust(suite, replies.subarray(0, 5)), /missing reply header/);
  assert.throws(() => repliesRust(suite, replies.subarray(0, -1)), /incomplete reply/);
  assert.throws(() => repliesRust(suite, Buffer.concat([replies, word(1)])), /more replies/);
  assert.throws(() => repliesRust(suite, Buffer.concat([word(3), replies.subarray(4)])), /invalid reply status/);
});
