import {test} from 'node:test';
import {deepEqual, throws} from 'node:assert/strict';
import {coverage, select} from './coverage.mjs';

test('a matched glob cannot hide an unknown edition', () => {
  const names = ['guide.en', 'guide.es', 'other.es'];
  deepEqual(select(names, ['guide.*', 'guide.en']), names.slice(0, 2));
  throws(() => select(names, ['guide.*', 'missing.*']), /missing/);
});

test('filtering by mode permits a subset of the baseline but no new or duplicate keys', () => {
  const [a, b] = [{key: 'a'}, {key: 'b'}];
  throws(() => coverage([a], [a, b], 'before'), /missing build b/);
  throws(() => coverage([a, b], [a], 'before', true), /no build b/);
  throws(() => coverage([a, a], [a, b], 'before', true), /duplicate/);
  throws(() => coverage([a, b], [a, a], 'before'), /duplicate/);
  deepEqual(coverage([a], [a, b], 'before', true).get('a'), a);
});
