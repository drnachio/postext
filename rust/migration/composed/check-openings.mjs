// Check an older or current session module against immutable opening probes.
import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {replay} from '../session-cases.mjs';
import {compareOpenings} from './session-openings.mjs';

const require=createRequire(new URL('../../../packages/postext-cli/package.json',import.meta.url));
const {SessionLibrary}=await import(pathToFileURL(require.resolve('postext/session')));
const [wasm,addon]=process.argv.slice(2);
if(!addon)throw Error('check-openings.mjs module.wasm addon.node');
const fixture=path=>readFileSync(path);
const reference=compareOpenings(await SessionLibrary.fromWasm(await WebAssembly.compile(fixture(wasm))),fixture,replay);
const native=compareOpenings(new SessionLibrary(require(resolve(addon))),fixture,replay);
assert.deepEqual(native,reference);
const {total,errors}=native;
console.log(total-errors.length,'of',total,'pass on both hosts');
for(const error of errors)console.error(error);
if(errors.length)process.exitCode=1;
