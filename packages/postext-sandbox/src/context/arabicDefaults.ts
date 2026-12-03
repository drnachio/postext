// The Arabic defaults review lives in postext/review (#1757); the Sandbox
// keeps what its review list remembers between mounts.

import { createDefaultsMemory } from './defaultsMemory.js';

export { isArabicScriptLanguage, arabicFontsFor, designTextNeedsArabic, arabicDefaults, undoArabicDefaults, type ArabicDefaultId, type ArabicFaces, type ArabicDefaultValue, type ArabicDefaultChange, type ArabicDefaultsOptions, type ArabicDefaultsResult } from 'postext/review';

const memory = createDefaultsMemory();
export const rememberArabicDefaults = memory.remember;
export const forgetArabicDefaults = memory.forget;
export const recallArabicDefaults = memory.recall;
export const takeArabicDefaultsFocus = memory.takeFocus;
export const keepArabicDefaultsFocus = memory.keepFocus;
