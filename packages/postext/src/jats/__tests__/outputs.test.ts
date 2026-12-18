// What goes with the JATS file (#1964): the checks read from any JATS
// XML, the packages (zip, PMC, MECA) and the Crossref deposit.

import { describe, expect, it } from 'vitest';
import { strFromU8, unzipSync } from '../../util/compress.js';
import { crossrefDeposit, jatsChecks, jatsPackage } from '../index.js';
import { parseXml, all, text } from '../checks/dom.js';
import { writeArticle } from './write.js';

const ARTICLE = (front: string, body = '', back = '') =>
  `<?xml version="1.0"?><article article-type="research-article" xmlns:mml="http://www.w3.org/1998/Math/MathML" xmlns:xlink="http://www.w3.org/1999/xlink"><front>${front}</front><body>${body}</body><back>${back}</back></article>`;

describe('jatsChecks', () => {
  it('finds missing alt text, references without structure and TeX-only formulas', () => {
    const xml = ARTICLE('<article-meta/>', '<fig id="f1"><graphic xlink:href="a.png"/></fig><p><inline-formula><tex-math>x</tex-math></inline-formula></p>', '<ref-list><ref id="r1"><mixed-citation>A. 2020.</mixed-citation></ref></ref-list>');
    expect(jatsChecks(xml).map((w) => w.code)).toEqual(['missingAltText', 'mathTexOnly', 'referenceUnstructured']);
  });

  it('finds ids twice and cross-references to nothing', () => {
    const xml = ARTICLE('<article-meta/>', '<p id="a">x <xref ref-type="fig" rid="nowhere">1</xref></p><p id="a">y</p>');
    expect(jatsChecks(xml).map((w) => w.message)).toEqual(['The id "a" is given twice', 'A cross-reference points to "nowhere", which no element bears']);
  });

  it('reads PMC\'s rules', () => {
    const xml = ARTICLE('<journal-meta/><article-meta><contrib-group><contrib><name><surname>Ruiz</surname></name></contrib><aff id="a1">Granada</aff></contrib-group></article-meta>', '<fig><graphic xlink:href="a.svg"><alt-text>x</alt-text></graphic></fig>');
    const messages = jatsChecks(xml, 'pmc').filter((w) => w.code === 'pmcRule').map((w) => w.message);
    expect(messages).toEqual([
      'article-meta needs at least one pub-date',
      'article-meta/permissions needs a license',
      'The article has no DOI (article-id pub-id-type="doi")',
      'The graphic "a.svg" is not a TIFF, JPEG, PNG or EPS file',
      'The affiliation "a1" has no country',
      'A contributor needs a surname and given names, or a collab',
      'journal-meta needs an issn',
    ]);
  });

  it('reads SciELO\'s rules', () => {
    const xml = ARTICLE('<article-meta><aff id="a1"><institution>Lab</institution><country>Spain</country></aff></article-meta>', '', '<ref-list><ref id="r1"><element-citation><source>S</source></element-citation></ref></ref-list>');
    expect(jatsChecks(xml, 'scielo').filter((w) => w.code === 'scieloRule')).toHaveLength(4);
  });

  it('says when the XML is not well formed', () => {
    expect(jatsChecks('<article><front></article>').map((w) => w.code)).toEqual(['xmlInvalid']);
  });

  it('passes the fixture article written for PMC with PNG figures', async () => {
    // A 2 × 1 raster stands for the host's drawing of the SVG.
    const rasterize = async () => ({ width: 2, height: 1, rgba: new Uint8Array([255, 0, 0, 255, 0, 0, 255, 128]) });
    const r = await writeArticle({ profile: 'pmc', figureFormat: 'png' }, undefined, { rasterize });
    expect(r.warnings).toEqual([]);
    expect(r.assets[0]!.path).toBe('fig-sensors.png');
    expect([...r.assets[0]!.bytes.slice(0, 8)]).toEqual([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
    const tiff = await writeArticle({ figureFormat: 'tiff' }, undefined, { rasterize });
    expect(tiff.assets[0]!.path).toBe('fig-sensors.tif');
    expect(tiff.xml).toContain('mime-subtype="tiff"');
  });
});

describe('jatsPackage', () => {
  const PDF = new TextEncoder().encode('%PDF-1.7 test');

  it('packs the XML and its figures in a zip', async () => {
    const r = await writeArticle({ assetDir: 'figures' });
    const files = unzipSync(jatsPackage(r, { kind: 'zip', name: 'article' }));
    expect(Object.keys(files).sort()).toEqual(['article.xml', 'figures/fig-sensors.svg']);
  });

  it('writes PMC\'s flat package, the figures named beside the XML', async () => {
    const r = await writeArticle({ assetDir: 'figures' });
    const files = unzipSync(jatsPackage(r, { kind: 'pmc', name: 'jmfe-12-181', pdf: PDF }));
    expect(Object.keys(files).sort()).toEqual(['fig-sensors.svg', 'jmfe-12-181.pdf', 'jmfe-12-181.xml']);
    expect(strFromU8(files['jmfe-12-181.xml']!)).toContain('xlink:href="fig-sensors.svg"');
  });

  it('writes a MECA package with its manifest', async () => {
    const r = await writeArticle();
    const files = unzipSync(jatsPackage(r, { kind: 'meca', name: 'article', pdf: PDF }));
    expect(Object.keys(files).sort()).toEqual(['content/article.pdf', 'content/article.xml', 'content/fig-sensors.svg', 'manifest.xml']);
    const manifest = parseXml(strFromU8(files['manifest.xml']!));
    expect(manifest.attrs.xmlns).toBe('https://manuscriptexchange.org/schema/manifest');
    expect(all(manifest, 'item').map((i) => i.attrs['item-type'])).toEqual(['article-metadata', 'manuscript', 'figure']);
    expect(all(manifest, 'instance').map((i) => i.attrs['xlink:href'])).toEqual(['content/article.xml', 'content/article.pdf', 'content/fig-sensors.svg']);
  });

  it('gives the same bytes for the same article', async () => {
    const r = await writeArticle();
    expect(jatsPackage(r, { kind: 'meca', name: 'a' })).toEqual(jatsPackage(r, { kind: 'meca', name: 'a' }));
  });
});

describe('crossrefDeposit', () => {
  const deposit = async () => {
    const r = await writeArticle();
    return parseXml(crossrefDeposit(r.article, {
      depositor: { name: 'Field Press', email: 'doi@example.org' }, registrant: 'Field Press',
      timestamp: Date.UTC(2026, 3, 8), resourceUrl: 'https://example.org/jmfe/181', references: r.references, abstract: r.abstract,
    }));
  };

  it('writes the journal, the issue and the article (schema 5.3.1)', async () => {
    const root = await deposit();
    expect(root.attrs.version).toBe('5.3.1');
    expect(text(all(root, 'timestamp')[0]!)).toBe('20260408000000');
    expect(all(root, 'issn').map((i) => i.attrs.media_type)).toEqual(['print', 'electronic']);
    expect(text(all(root, 'doi_data')[0]!)).toBe('10.5555/jmfe.2026.0181https://example.org/jmfe/181');
    expect(all(root, 'ORCID').map(text)).toEqual(['https://orcid.org/0000-0002-1825-0097', 'https://orcid.org/0000-0001-5109-3700', 'https://orcid.org/0000-0002-1694-233X']);
    expect(all(root, 'institution_id').map(text)).toContain('https://ror.org/05xmpl123');
  });

  it('writes the abstract, the funding, the licence and the references', async () => {
    const root = await deposit();
    expect(all(root, 'jats:p')).toHaveLength(1);
    expect(all(root, 'fr:assertion').filter((a) => a.attrs.name === 'award_number').map(text)).toEqual(['PID2023-0001']);
    expect(text(all(root, 'ai:license_ref')[0]!)).toBe('https://creativecommons.org/licenses/by/4.0/');
    expect(all(root, 'citation').map((c) => c.attrs.key)).toEqual(['ref1', 'ref2']);
    expect(text(all(root, 'doi')[1]!)).toBe('10.1111/j.1365-3059.2008.01834.x');
  });

  it('needs a DOI', async () => {
    const r = await writeArticle({}, '# A note\n\nOne paragraph.\n');
    expect(() => crossrefDeposit(r.article, { depositor: { name: 'a', email: 'b' }, registrant: 'c', resourceUrl: 'https://example.org' })).toThrow(/DOI/);
  });
});
