// The published JavaScript of postext, for the checks of the session.
// POSTEXT_LETTER_DIST names another build of packages/postext than its dist.
import {createRequire} from 'node:module';
import {join,resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {readFileSync} from 'node:fs';

const own=process.env.POSTEXT_LETTER_DIST;
const require=createRequire(new URL('../../packages/postext-cli/package.json',import.meta.url));
const file=(name,path)=>pathToFileURL(own?join(own,path):require.resolve(name));
export const entry=file('postext/session','session/index.js');
export const {SessionLibrary,SessionError}=await import(entry);
/** The whole package, with the PVDT codec and the renderers of 1.x. */
export const postext=()=>import(file('postext','index.js'));
/** The measures of the renderers, from the bytes of fonts. */
export const shaping=()=>import(file('postext/shaping','shaping/index.js'));
/** The exports of a session module, or of an add-on. */
export async function exportsOf(path) {
  if(path.endsWith('.node'))return require(resolve(path));
  return (await WebAssembly.instantiate(readFileSync(path))).instance.exports;
}
