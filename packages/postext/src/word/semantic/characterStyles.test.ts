// Character styles (`:span[…]{style="id"}`) in the semantic .docx: a Word
// character style of their look under a name every language reads back,
// and a correction inside one comes back inside its directive.

import { describe, expect, it } from 'vitest';
import type { PostextConfig } from '../../types.js';
import { applyDocxEdits } from '../roundtrip/index.js';
import { editDocx } from '../roundtrip/fixture.test-helper.js';
import { nativeWord, exportDocx, exportProblems } from './fixtures/harness.js';

const config = {
  markStyles: [
    { id: 'mark' },
    { id: 'pen', background: { hex: '#ffe14d', model: 'hex' }, opacity: 50 },
    { id: 'wave', backgroundEnabled: false, line: { style: 'wavy' } },
  ],
  characterStyles: [
    { id: 'term', name: 'Key term', fontWeight: 700, mark: 'pen' },
    { id: 'sub', name: 'Corrección', mark: 'wave', color: { hex: '#aa0000', model: 'hex' } },
  ],
} as unknown as PostextConfig;

const MD = 'Un :span[texto **marcado**]{style="term"} y :span[otro]{style="sub"} aquí, y :span[suelto]{style="nadie"}.\n';

describe('character styles in the semantic .docx', () => {
  it('writes each style the text uses as a Word character style of its look', async () => {
    const e = await exportDocx(MD, { config });
    expect(exportProblems(e, [MD])).toEqual([]);
    const styles = e.part('word/styles.xml');
    // The band of the highlight style it names: its yellow at half
    // strength over white.
    if (nativeWord(e)) {
      // Word retains the named character styles, with the background
      // and the underline applied to each actual run in the document.
      expect(styles).toMatch(/w:styleId="PostextCharStyleterm"><w:name w:val="Postext Style: Key term"\/>.*?<w:b\/>/);
      expect(styles).toMatch(/w:styleId="PostextCharStylesub"><w:name w:val="Postext Style: Corrección"\/>.*?<w:color w:val="AA0000"\/>/);
      const marked = (e.doc.match(/<w:r>.*?<\/w:r>/g) ?? []).filter((run) => run.includes('w:val="PostextCharStyleterm"'));
      expect(marked).toHaveLength(2);
      for (const run of marked) expect(run).toContain('<w:shd w:val="clear" w:color="auto" w:fill="FFF0A6"/>');
      expect(e.doc).toMatch(/<w:rStyle w:val="PostextCharStylesub"\/><w:u w:val="wave"\/><\/w:rPr><w:t[^>]*>otro</);
    } else {
      expect(styles).toMatch(/<w:name w:val="Postext Style: Key term"\/>.*?<w:shd w:val="clear" w:color="auto" w:fill="FFF0A6"\/>/);
      expect(styles).toMatch(/<w:name w:val="Postext Style: Corrección"\/>.*?<w:u w:val="wave"\/>/);
    }
    expect(e.doc).toContain('<w:rStyle w:val="PostextCharStyleterm"/>');
    // A style the book does not have sets as plain text.
    expect(styles).not.toContain('nadie');
  });

  it('brings a correction inside a styled run back inside its directive', async () => {
    const e = await exportDocx(MD, { config });
    const edited = editDocx(e.bytes, (xml) => xml.replace('>otro<', '>otra cosa<'));
    const r = applyDocxEdits(edited, { chapters: [{ id: 'ch1', markdown: MD }] });
    expect(r.chapters[0]!.markdown).toBe(MD.replace(':span[otro]', ':span[otra cosa]'));
  });
});
