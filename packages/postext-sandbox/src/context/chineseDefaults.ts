// The Chinese defaults review lives in postext/review (#1757); the Sandbox
// keeps what its review list remembers between mounts.

import { createDefaultsMemory, type DefaultsFocus, type DefaultsMemory, type DefaultsStatus } from './defaultsMemory.js';

export { chineseFontsFor, chineseDefaults, undoChineseDefaults, type ChineseDefaultId, type ChineseDefaultValue, type ChineseDefaultChange, type ChineseDefaultsOptions, type ChineseDefaultsResult, type ChineseDefaultsUndo } from 'postext/review';

const memory = createDefaultsMemory();
export const rememberChineseDefaults = memory.remember;
export const forgetChineseDefaults = memory.forget;
export const recallChineseDefaults = memory.recall;
export const takeChineseDefaultsFocus = memory.takeFocus;
export const keepChineseDefaultsFocus = memory.keepFocus;
export type ChineseDefaultsStatus = DefaultsStatus;
export type ChineseDefaultsMemory = DefaultsMemory;
export type ChineseDefaultsFocus = DefaultsFocus;
