// Shared compact JSON Schema building blocks for WebMCP v2 tools.
// Runtime invoke() validates full nested shapes with actionable ToolErrors.

import type { JsonSchema } from '../modelContext.js';

export const CHAPTER_PARAM: JsonSchema = {
  type: ['integer', 'string'],
  description: '1-based|id|title.',
};

export const WAIT_PARAM: JsonSchema = {
  type: 'boolean',
};

export const SCOPE_LAYERS_PARAM: JsonSchema = {
  type: 'string',
  enum: ['all', 'edition'],
  description: 'Multilingual only; omit on single-language books.',
};

export const FILE_SCHEMA: JsonSchema = {
  type: 'object',
  description: '{url|base64,fileName?,mimeType?}',
};

export function fileParam(description = '{url|base64,fileName?,mimeType?}'): JsonSchema {
  return { type: 'object', description };
}

export const RECT_SCHEMA: JsonSchema = {
  type: 'object',
  description: '{x,y,width,height} (0–1)',
};

export const POINT_SCHEMA: JsonSchema = {
  type: 'object',
  description: '{x,y}',
};
