// Read the Rust listing scanner's flat output from the current host.
// WASM may still be compiling, or Node may have loaded an older addon.
// Keep the public synchronous highlighter available in those cases.
import { readyWasmInstance } from '../knuthPlass/wasm/engine.js';
import type { CodeTokenKind } from '../types.js';
import type { CodeToken } from './highlight.js';

interface CodeExports {
  memory: WebAssembly.Memory;
  prs_stage_utf8(size: number): number;
  prs_code_tokens(nameBytes: number, totalBytes: number): number;
}

// Numeric values of postext_parse::code::Kind.
const kinds: readonly (CodeTokenKind | undefined)[] = [
  undefined, 'keyword', 'string', 'number', 'comment', 'function', 'type',
  'operator', 'punctuation', 'variable', 'meta', 'prompt', 'output',
];
let encoder: TextEncoder | undefined;

export function rustCodeTokens(code: string, language: string): CodeToken[][] | undefined {
  const x = readyWasmInstance()?.exports as unknown as CodeExports | undefined;
  if (!x?.prs_code_tokens || typeof TextEncoder === 'undefined') return undefined;
  // Names have already been resolved to ASCII built-ins.
  const size = language.length + 3 * code.length;
  if (size > 0x7fff_ffff) return undefined;
  const ptr = x.prs_stage_utf8(size) >>> 0;
  if (!ptr) return undefined;
  const bytes = new Uint8Array(x.memory.buffer, ptr, size);
  for (let i = 0; i < language.length; i++) bytes[i] = language.charCodeAt(i);
  encoder ??= new TextEncoder();
  if (!encoder.encodeInto) return undefined;
  const { written } = encoder.encodeInto(code, bytes.subarray(language.length));
  const result = x.prs_code_tokens(language.length, language.length + written) >>> 0;
  if (!result) return undefined;
  // The call can grow linear memory. Only the original JS text is sliced,
  // so even an isolated UTF-16 surrogate keeps its exact source spelling.
  const words = new Uint32Array(x.memory.buffer, result);
  const count = words[0]!;
  if (count > code.length || 2 * count + 1 > words.length) return undefined;
  let row: CodeToken[] = [];
  const rows = [row];
  let at = 0;
  let newline = code.indexOf('\n');
  for (let i = 1; i <= 2 * count; i += 2) {
    const end = words[i]!;
    const kind = words[i + 1]!;
    if (kind >= kinds.length || end <= at || end > code.length) return undefined;
    const token = kinds[kind];
    while (newline >= 0 && newline < end) {
      if (at < newline) {
        const text = code.slice(at, newline);
        row.push(token ? { text, token } : { text });
      }
      at = newline + 1;
      row = [];
      rows.push(row);
      newline = code.indexOf('\n', at);
    }
    if (at < end) {
      const text = code.slice(at, end);
      row.push(token ? { text, token } : { text });
    }
    at = end;
  }
  return at === code.length ? rows : undefined;
}
