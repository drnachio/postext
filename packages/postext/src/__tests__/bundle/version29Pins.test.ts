import { describe, it, expect } from 'vitest';
import { CONFIG_VERSION, migrateConfig, migrateBundleConfig, pinLegacySpaceBreaks, pinLegacyCodeInk } from '../../bundle/configVersion.js';
import { DEFAULT_CODE_STYLE } from '../../defaults/text/codeStyle.js';
import { contrastRatio } from '../../checks/contrast/colours.js';
import type { PostextConfig } from '../../types.js';

const BROKEN = 'Jane Doe  \nExample Lab\n';
const FENCED = '```js\nlet a = 1;\n```\n';
const GREY = { hex: '#8a8a8a', model: 'hex' as const };
const EMPTY: PostextConfig = {};

describe('configVersion 29 (#2431, #2432)', () => {
  it('is the current version', () => {
    expect(CONFIG_VERSION).toBe(29);
  });

  it('keeps a book stored before 29 joining a line that ends in two spaces', () => {
    expect(pinLegacySpaceBreaks({})).toEqual({ markdown: { trailingSpaceBreaks: false } });
    const none = { markdown: { compat: 'none' as const } };
    expect(pinLegacySpaceBreaks(none)).toBe(none);
    const own = { markdown: { trailingSpaceBreaks: true } };
    expect(pinLegacySpaceBreaks(own)).toBe(own);
    expect(migrateConfig(EMPTY, 28, { content: BROKEN }).markdown).toEqual({ trailingSpaceBreaks: false });
    // A line at a block's end, or one with a single space, breaks nothing.
    expect(migrateConfig(EMPTY, 28, { content: 'end  \n\nnext\none \ntwo' }).markdown).toBeUndefined();
    expect(migrateConfig(EMPTY, 29, { content: BROKEN }).markdown).toBeUndefined();
    expect(migrateBundleConfig({}, [{}], 28, { content: [BROKEN] }).markdown).toEqual({ trailingSpaceBreaks: false });
  });

  it('keeps the grey of the code line numbers of a book stored before 29', () => {
    expect(pinLegacyCodeInk({})).toEqual({ codeStyle: { lineNumberColor: GREY } });
    const text = { codeStyle: { blocks: false } } as PostextConfig;
    expect(pinLegacyCodeInk(text)).toBe(text);
    expect(migrateConfig(EMPTY, 28, { content: FENCED }).codeStyle).toEqual({ lineNumberColor: GREY });
    expect(migrateConfig(EMPTY, 28, { content: 'No code.' }).codeStyle).toBeUndefined();
    expect(migrateConfig(EMPTY, 29, { content: FENCED }).codeStyle).toBeUndefined();
  });

  it('inks the code marks readable at WCAG AA on white and on the code background', () => {
    const ink = DEFAULT_CODE_STYLE.lineNumberColor.hex;
    expect(contrastRatio(ink, '#ffffff')).toBeGreaterThanOrEqual(4.5);
    expect(contrastRatio(ink, DEFAULT_CODE_STYLE.background.hex)).toBeGreaterThanOrEqual(4.5);
    expect(contrastRatio(GREY.hex, DEFAULT_CODE_STYLE.background.hex)).toBeLessThan(4.5);
  });
});
