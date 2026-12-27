import { describe, expect, it } from 'vitest';
import { headingFields, safeHeadingEdits, type HeadingField } from './headingField.js';
import type { MapFragment } from '../../anchors/types.js';

const target = { kind: 'markdown', chapter: 0 } as const;

describe('Word projection of fields in a heading line', () => {
  const base = "😀 other\n# 山{#p lead＝「Blue Moon」 first='Blue Moon' field=unquoted draft}";
  const fieldOf = headingFields();
  const field = (needle: string): HeadingField => {
    const start = base.indexOf(needle);
    const f: MapFragment = { id: 'a', part: 0, block: 'a', text: base[start]!, range: [start, start + 1], map: [start], role: 'opener', target };
    return fieldOf(f, base)!;
  };

  it('distinguishes identical values by their original UTF-16 position', () => {
    expect(field('山').title).toBe(true);
    expect(field('Blue')).toBe(field('Moon'));
    expect(field('Blue')).not.toBe(field("Blue Moon'"));
    expect(field('Blue').delimiter).toBe('「');
    expect(field("Blue Moon'").delimiter).toBe("'");
    expect(field('draft').protected).toBe(true);
    expect(field('p lead').protected).toBe(true);
  });

  it('keeps new text within the delimiters of the exported value', () => {
    const accepts = (needle: string, text: string) => {
      const f = field(needle);
      return safeHeadingEdits(f, [{ target, start: f.start, end: f.end, text, kind: 'text' }]);
    };
    expect(accepts('unquoted', '')).toBe(false);
    expect(accepts('unquoted', 'a b')).toBe(false);
    expect(accepts('Blue', 'before」after')).toBe(false);
    expect(accepts('Blue', 'a b')).toBe(true);
    expect(accepts("Blue Moon'", '')).toBe(true);
  });
});
