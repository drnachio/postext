// Check an older or current session module against immutable opening probes.
import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {replay} from '../session-cases.mjs';
import {readingCases} from './session-readings.mjs';
import {alignedCases} from './session-aligned.mjs';
import {compareOpenings} from './session-openings.mjs';

const require=createRequire(new URL('../../../packages/postext-cli/package.json',import.meta.url));
const {SessionLibrary}=await import(pathToFileURL(require.resolve('postext/session')));
const [wasm,addon,option]=process.argv.slice(2);
const suite=option==='--aligned'?alignedCases:option==='--readings'?readingCases:undefined;
if(option&&!suite)throw Error('unknown option '+option);
if(!addon)throw Error('check-openings.mjs module.wasm addon.node [--aligned|--readings]');
const fixture=path=>readFileSync(path);
const reference=compareOpenings(await SessionLibrary.fromWasm(await WebAssembly.compile(fixture(wasm))),fixture,replay,suite);
const native=compareOpenings(new SessionLibrary(require(resolve(addon))),fixture,replay,suite);
assert.deepEqual(native,reference);
const {total,errors}=native;
console.log(total-errors.length,'of',total,'pass on both hosts');
for(const error of errors)console.error(error);
if(errors.length)process.exitCode=1;
