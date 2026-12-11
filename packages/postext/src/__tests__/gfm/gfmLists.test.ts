// A list of tables (#1949) lists the captioned pipe tables of GitHub-
// flavoured Markdown (#1950), in the chapter that sets them and in the
// outline a book reads before laying a chapter out.
import { describe, it, expect } from 'vitest';
import { contentOutline } from '../../pipeline/continuation.js';

const MD = 'Table: Prices {#tbl:prices}\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\nText.\n';

describe('lists of tables and GFM tables', () => {
  it('puts a captioned pipe table in the outline', () => {
    const out = contentOutline({ markdown: MD }, {});
    const json = JSON.stringify(out.outline);
    expect(json).toContain('tbl:prices');
  });
});
