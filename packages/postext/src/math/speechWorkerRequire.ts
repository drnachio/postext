// The XML DOM and the XPath engine the Speech Rule Engine asks `require` for,
// lent to a web worker before the engine is evaluated (#1979,
// ./speechWorkerEnv.ts). wicked-good-xpath needs `global`, lent as
// ./speechWorkerEnv.ts is evaluated, before this module's imports.
import { lendSpeechGlobals } from './speechWorkerEnv.js';
import * as xmldom from '@xmldom/xmldom';
import wgx from 'wicked-good-xpath';

lendSpeechGlobals(xmldom, wgx);
