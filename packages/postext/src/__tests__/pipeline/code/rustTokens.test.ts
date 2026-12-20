import { describe, expect, it, vi } from 'vitest';
import { builtinCodeLanguage, highlightCode, registerCodeHighlighter } from '../../../code/highlight.js';
import { rustCodeTokens } from '../../../code/rustTokens.js';
import * as host from '../../../knuthPlass/wasm/engine.js';

describe('the shared listing scanner', () => {
  it('uses the flat token ABI with UTF-16 boundaries after memory growth', () => {
    const s = '/* 🦀\n' + 'x'.repeat(140_000) + '\n*/\n\nconst a = 1;';
    expect(rustCodeTokens(s, 'js')).toEqual([
      [{ text: '/* 🦀', token: 'comment' }],
      [{ text: 'x'.repeat(140_000), token: 'comment' }],
      [{ text: '*/', token: 'comment' }],
      [],
      [
        { text: 'const', token: 'keyword' }, { text: ' a ' }, { text: '=', token: 'operator' },
        { text: ' ' }, { text: '1', token: 'number' }, { text: ';', token: 'punctuation' },
      ],
    ]);
    expect(rustCodeTokens('', 'html')).toEqual([[]]);
    expect(rustCodeTokens('<a 👋>', 'html')?.[0]?.[3]).toEqual({ text: '👋', token: 'punctuation' });
    expect(rustCodeTokens('x', 'unknown')).toBeUndefined();
    expect(rustCodeTokens('"\ud800"', 'json')).toEqual([[{ text: '"\ud800"', token: 'string' }]]);
  });

  it('keeps callbacks ahead of built-ins and does not resolve inherited object keys', () => {
    for (const name of ['constructor', '__proto__']) {
      expect(builtinCodeLanguage(name)).toBe(false);
      expect(highlightCode('a', name, true)).toBeUndefined();
    }
    const custom = vi.fn(() => [[{ text: 'let', color: '#000000' }]]);
    registerCodeHighlighter('TSX', custom);
    try {
      expect(highlightCode('let', 'tsx', true)).toEqual([[{ text: 'let', color: '#000000' }]]);
      expect(custom).toHaveBeenCalledOnce();
      expect(highlightCode('const', 'tsx', true)).toEqual([[{ text: 'const', token: 'keyword' }]]);
    } finally {
      registerCodeHighlighter('TSX', null);
    }
  });

  it('preserves the synchronous API when the module is unavailable', () => {
    const cases = [
      ['js', '()=>/* 🦀\na */ \x60b\x60'], ['json', '{"a":1}'], ['python', 'def f():\n  pass'],
      ['bash', 'echo $x'], ['console', '$ cmd\né'], ['css', '.x { color: #fee }'],
      ['html', '<a 👋>'], ['markdown', '* **a**'], ['sql', 'SELECT "e"'],
    ] as const;
    const native = cases.map(([name, text]) => rustCodeTokens(text, name));
    expect(native.every(Boolean)).toBe(true);
    const unavailable = vi.spyOn(host, 'readyWasmInstance').mockReturnValue(null);
    try {
      expect(cases.map(([name, text]) => highlightCode(text, name, true))).toEqual(native);
      expect(unavailable).toHaveBeenCalled();
    } finally {
      unavailable.mockRestore();
    }
  });
});
