// The Japanese defaults review lives in postext/review (#1757); the Sandbox
// keeps what its review list remembers between mounts.

import { createDefaultsMemory } from './defaultsMemory.js';

export { japaneseDefaults, undoJapaneseDefaults, JAPANESE_RULE_FIELDS, type JapaneseDefaultId, type JapaneseBook, type JapaneseRuleField, type JapaneseDefaultValue, type JapaneseDefaultChange, type JapaneseDefaultsOptions, type JapaneseDefaultsResult } from 'postext/review';

const memory = createDefaultsMemory();
export const rememberJapaneseDefaults = memory.remember;
export const forgetJapaneseDefaults = memory.forget;
export const recallJapaneseDefaults = memory.recall;
export const takeJapaneseDefaultsFocus = memory.takeFocus;
export const keepJapaneseDefaultsFocus = memory.keepFocus;
