// Run each revision in a new process to expose warm fallback or measurement state.
import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';
import {p,missing} from './faces.mjs';
import {project} from './projection.mjs';

const {row,changed,expected}=JSON.parse(readFileSync(0,'utf8'));
const {key,config,resources,markdown,inspectMixed:{insert,start},at}=row;
assert.equal(Buffer.byteLength(markdown.slice(0,at)),start,key);
const text=changed?markdown.slice(0,at)+insert+markdown.slice(at):markdown;
missing.clear();
const doc=p.buildDocument({markdown:text,resources},config);
const observation=JSON.parse(JSON.stringify(project(doc)));
process.stdout.write(JSON.stringify({
  key,changed,missing:[...missing].sort(),converged:!!doc.converged
})+'\n');
assert.deepEqual(observation,expected,key);
