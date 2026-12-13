// The player's words in the Indic languages of #2014 (Hindi, Bengali,
// Punjabi, Gujarati, Tamil, Telugu, Kannada, Malayalam), keyed by the
// primary language subtag.
import type { ScormWords } from './types.js';

/** Previous, next, contents, position, content. */
const ROWS: Readonly<Record<string, [string, string, string, string, string]>> = {
  hi: ['पिछला', 'अगला', 'विषय-सूची', '{total} में से {n}', 'सामग्री'],
  bn: ['আগের', 'পরের', 'সূচিপত্র', '{total}-এর মধ্যে {n}', 'বিষয়বস্তু'],
  pa: ['ਪਿਛਲਾ', 'ਅਗਲਾ', 'ਤਤਕਰਾ', '{total} ਵਿੱਚੋਂ {n}', 'ਸਮੱਗਰੀ'],
  gu: ['પાછળ', 'આગળ', 'અનુક્રમ', '{total}માંથી {n}', 'વિષયવસ્તુ'],
  ta: ['முந்தையது', 'அடுத்தது', 'பொருளடக்கம்', '{total}-இல் {n}', 'உள்ளடக்கம்'],
  te: ['మునుపటి', 'తదుపరి', 'విషయసూచిక', '{total}లో {n}', 'విషయం'],
  kn: ['ಹಿಂದಿನ', 'ಮುಂದಿನ', 'ಪರಿವಿಡಿ', '{total}ರಲ್ಲಿ {n}', 'ವಿಷಯ'],
  ml: ['മുമ്പത്തേത്', 'അടുത്തത്', 'ഉള്ളടക്കം', '{total}-ൽ {n}', 'ഉള്ളടക്കം'],
};

export const INDIC_SCORM_WORDS: Readonly<Record<string, ScormWords>> = Object.fromEntries(Object.entries(ROWS).map(([k, [previous, next, contents, position, content]]) => [k, { previous, next, contents, position, content }]));
