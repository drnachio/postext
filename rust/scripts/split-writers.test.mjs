import assert from 'node:assert/strict';
import test from 'node:test';
import { writerFunctions } from './split-writers.mjs';

const gate = '_RNvNtCskB91pfPCar5_15postext_session6output6export';
const local = name => `  "${name}" [style="filled", fillcolor="white"];`;
const visible = name => `  "${name}" [style="filled", fillcolor="gray"];`;
const indirect = name => `  "${name}" [style="filled, rounded"];`;
const call = (from, to) => `  "${from}" -> "${to}";`;
const graph = [
  visible('host'), local(gate), local('layout'), local('writer'), local('writerTail'),
  local('shared'), local('table'), local('calledByTable'), local('reexport'), local('calledByExport'),
  call('host', gate), call('host', 'layout'), call('layout', 'shared'),
  call(gate, 'writer'), call('writer', 'writerTail'), call('writerTail', 'writer'), call('writer', 'shared'),
  call('writer', 'table'), call('table', 'calledByTable'), indirect('table'),
  call('writer', 'reexport'), call('reexport', 'calledByExport'), visible('reexport'),
];

test('move only writer code, keeping shared, indirect and exported targets and their callees', () => {
  const expected = [gate, 'writer', 'writerTail'].sort();
  assert.deepEqual(writerFunctions(graph.join('\n')), expected);
  assert.deepEqual(writerFunctions(graph.toReversed().join('\n')), expected);
});

test('reject a missing, ambiguous or externally callable export gateway', () => {
  for (const bad of [[], [local('other' + gate)], [visible(gate)], [indirect(gate)]]) {
    const lines = bad.length ? [...graph, ...bad] : graph.filter(line => !line.includes(gate));
    assert.throws(() => writerFunctions(lines.join('\n')), /one internal entry/);
  }
});

test('stop on an incomplete or unrecognised graph', () => {
  assert.throws(() => writerFunctions([...graph, call('writer', 'lost')].join('\n')), /missing call graph entry/);
  assert.throws(() => writerFunctions([...graph, '  "unknown" [shape="box"];'].join('\n')), /unexpected Binaryen/);
});
