// The Speech Rule Engine for a web worker, where there is no DOM to parse
// MathML with (#1979). The order of the imports is the point: the globals
// the engine asks for are lent first (./speechWorkerEnv.ts lends `global`,
// ./speechWorkerRequire.ts `require` and `process`), the engine is
// evaluated, and the body takes them back, all in one synchronous run.
import { returnGlobals } from './speechWorkerEnv.js';
import './speechWorkerRequire.js';
import * as engine from 'speech-rule-engine/mjs/common/system.js';

returnGlobals();

export { engine };
