// Flow collection parsing (`[…]` sequences and `{…}` mappings) for the YAML
// parser (#2183).

import { parsePlainScalar, YamlSyntaxError } from './scalars.js';

export interface YamlCursor {
  readonly src: string;
  pos: number;
  line: number;
  col: number;
  eof(): boolean;
  peek(offset?: number): string;
  advance(): string;
  skipComment(): void;
  readQuoted(): string;
}

export function isLineBreak(ch: string): boolean {
  return ch === '\n' || ch === '\r';
}

export function isWsOrBreak(ch: string): boolean {
  return ch === '' || ch === ' ' || ch === '\t' || ch === '\n' || ch === '\r';
}

export function isFlowDelim(ch: string): boolean {
  return ch === ',' || ch === '[' || ch === ']' || ch === '{' || ch === '}';
}

export function setKey(obj: Record<string, unknown>, key: string, value: unknown): void {
  if (key !== '__proto__' && key !== 'constructor' && key !== 'prototype') obj[key] = value;
  else Object.defineProperty(obj, key, { value, enumerable: true, writable: true, configurable: true });
}

function skipFlowWs(c: YamlCursor): void {
  while (!c.eof()) {
    const ch = c.peek();
    if (ch === ' ' || ch === '\t' || ch === '\r' || ch === '\n') {
      c.advance();
    } else if (ch === '#') {
      c.skipComment();
    } else {
      break;
    }
  }
}

function parseFlowKey(c: YamlCursor): string {
  const ch = c.peek();
  if (ch === '"' || ch === '\'') return c.readQuoted();
  const start = c.pos;
  while (!c.eof()) {
    const ch2 = c.peek();
    if (isFlowDelim(ch2) || isLineBreak(ch2)) break;
    if (ch2 === ':' && (isWsOrBreak(c.peek(1)) || isFlowDelim(c.peek(1)))) break;
    if (ch2 === '#' && c.pos > start && (c.src[c.pos - 1] === ' ' || c.src[c.pos - 1] === '\t')) break;
    c.advance();
  }
  const text = c.src.slice(start, c.pos).trim();
  if (!text) throw new YamlSyntaxError('expected mapping key in flow mapping', c.line, c.col);
  return text;
}

function parseFlowValue(c: YamlCursor, stopOnColon: boolean): unknown {
  const ch = c.peek();
  if (ch === '[') return parseFlowSequence(c);
  if (ch === '{') return parseFlowMapping(c);
  if (ch === '"' || ch === '\'') return c.readQuoted();
  const start = c.pos;
  while (!c.eof()) {
    const ch2 = c.peek();
    if (isFlowDelim(ch2)) break;
    if (stopOnColon && ch2 === ':' && (isWsOrBreak(c.peek(1)) || isFlowDelim(c.peek(1)))) break;
    if (ch2 === '#' && c.pos > start && (c.src[c.pos - 1] === ' ' || c.src[c.pos - 1] === '\t')) break;
    if (isLineBreak(ch2)) break;
    c.advance();
  }
  return parsePlainScalar(c.src.slice(start, c.pos).trim());
}

/** Parse a YAML flow sequence (`[…]`) starting at the opening `[`. */
export function parseFlowSequence(c: YamlCursor): unknown[] {
  c.advance(); // '['
  const out: unknown[] = [];
  skipFlowWs(c);
  if (c.peek() === ']') { c.advance(); return out; }

  while (!c.eof()) {
    skipFlowWs(c);
    if (c.peek() === ']') { c.advance(); return out; }
    const item = parseFlowValue(c, true);
    skipFlowWs(c);
    if (c.peek() === ':' && (isWsOrBreak(c.peek(1)) || isFlowDelim(c.peek(1)))) {
      c.advance();
      skipFlowWs(c);
      const val = c.peek() === ',' || c.peek() === ']' ? null : parseFlowValue(c, true);
      const pair: Record<string, unknown> = {};
      setKey(pair, String(item ?? ''), val);
      out.push(pair);
      skipFlowWs(c);
    } else {
      out.push(item);
    }
    if (c.peek() === ',') {
      c.advance();
      skipFlowWs(c);
      if (c.peek() === ']') { c.advance(); return out; }
      continue;
    }
    if (c.peek() === ']') { c.advance(); return out; }
    throw new YamlSyntaxError('expected "," or "]" in flow sequence', c.line, c.col);
  }
  throw new YamlSyntaxError('unexpected end of the stream within a flow collection', c.line, c.col);
}

/** Parse a YAML flow mapping (`{…}`) starting at the opening `{`. */
export function parseFlowMapping(c: YamlCursor): Record<string, unknown> {
  c.advance(); // '{'
  const out: Record<string, unknown> = {};
  skipFlowWs(c);
  if (c.peek() === '}') { c.advance(); return out; }

  while (!c.eof()) {
    skipFlowWs(c);
    if (c.peek() === '}') { c.advance(); return out; }
    const rawKey = parseFlowKey(c);
    skipFlowWs(c);
    let val: unknown = null;
    if (c.peek() === ':') {
      c.advance();
      skipFlowWs(c);
      if (c.peek() !== ',' && c.peek() !== '}') {
        val = parseFlowValue(c, false);
      }
    } else if (c.peek() !== ',' && c.peek() !== '}') {
      throw new YamlSyntaxError('expected ":" in flow mapping', c.line, c.col);
    }
    setKey(out, rawKey, val);
    skipFlowWs(c);
    if (c.peek() === ',') {
      c.advance();
      skipFlowWs(c);
      if (c.peek() === '}') { c.advance(); return out; }
      continue;
    }
    if (c.peek() === '}') { c.advance(); return out; }
    throw new YamlSyntaxError('expected "," or "}" in flow mapping', c.line, c.col);
  }
  throw new YamlSyntaxError('unexpected end of the stream within a flow collection', c.line, c.col);
}
