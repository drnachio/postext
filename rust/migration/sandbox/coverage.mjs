// The recorder may serve several modes with one build. Keep their keys intact
// and count every selected build once, including refusals and failures.
import {matchesGlob} from 'node:path';

export function select(editions, patterns) {
  for (const pattern of patterns) {
    if (!editions.some(name => matchesGlob(name, pattern))) throw new Error(`no such edition: ${pattern}`);
  }
  return editions.filter(name => !patterns.length || patterns.some(pattern => matchesGlob(name, pattern)));
}

export function byKey(rows, source) {
  const keys = new Map();
  for (const row of rows) {
    if (!row.key || keys.has(row.key)) throw new Error(`${source}: missing or duplicate key ${row.key}`);
    keys.set(row.key, row);
  }
  return keys;
}

export function coverage(rows, expected, source, subset = false) {
  const have = byKey(rows, 'current report');
  const want = byKey(expected, source);
  for (const key of have.keys()) if (!want.has(key)) throw new Error(`${source} has no build ${key}`);
  if (!subset) {
    for (const key of want.keys()) if (!have.has(key)) throw new Error(`missing build ${key} from ${source}`);
  }
  return want;
}
