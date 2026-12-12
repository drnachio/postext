// CI reports (#1963): --report-format, per-page digests and `postext diff`'s
// page matching, and SOURCE_DATE_EPOCH.
import { describe, expect, it } from 'bun:test';
import type { PageDigest } from '../layoutDigest';
import type { Warning } from '../log';
import { diffMarkdown, diffPages } from '../ci/pageDiff';
import { fingerprint, githubAnnotations, gitlabReport, junitReport, locationOf, sarifReport } from '../ci/reportFormats';
import { sourceDate } from '../ci/sourceDate';

const warnings: Warning[] = [
  { kind: 'unknownResourceId', severity: 'warning', message: 'Unknown resource id "nope", 50%: a\nb', at: 'book/01.md:42', page: '5' },
  { kind: 'missingFont', severity: 'error', message: 'No face for Foo' },
  { kind: 'conditionNeverMet', severity: 'info', message: 'never drawn', at: 'chapters/02.md' },
];

describe('--report-format', () => {
  it('reads file and line from at, with a prefix', () => {
    expect(locationOf('book/01.md:42')).toEqual({ file: 'book/01.md', line: 42 });
    expect(locationOf('chapters/02.md:3', 'book/')).toEqual({ file: 'book/chapters/02.md', line: 3 });
    expect(locationOf('chapters/02.md')).toEqual({ file: 'chapters/02.md' });
    expect(locationOf(undefined)).toBeUndefined();
  });

  it('writes GitHub workflow commands, escaped', () => {
    const out = githubAnnotations(warnings).split('\n');
    expect(out[0]).toBe('::warning file=book/01.md,line=42,title=postext unknownResourceId::Unknown resource id "nope", 50%25: a%0Ab (page 5)');
    expect(out[1]).toBe('::error title=postext missingFont::No face for Foo');
    expect(out[2]).toBe('::notice file=chapters/02.md,title=postext conditionNeverMet::never drawn');
  });

  it('writes SARIF 2.1.0 with one rule per kind', () => {
    const sarif = sarifReport(warnings, '1.0.0') as { version: string; runs: { tool: { driver: { rules: { id: string }[] } }; results: { ruleId: string; level: string; locations?: unknown[] }[] }[] };
    expect(sarif.version).toBe('2.1.0');
    expect(sarif.runs[0]!.tool.driver.rules.map((r) => r.id)).toEqual(['conditionNeverMet', 'missingFont', 'unknownResourceId']);
    expect(sarif.runs[0]!.results.map((r) => r.level)).toEqual(['warning', 'error', 'note']);
    expect(sarif.runs[0]!.results[1]!.locations).toBeUndefined();
  });

  it('writes a GitLab Code Quality report', () => {
    const r = gitlabReport(warnings) as { severity: string; location: { path: string; lines: { begin: number } }; fingerprint: string }[];
    expect(r.map((x) => x.severity)).toEqual(['minor', 'major', 'info']);
    expect(r[0]!.location).toEqual({ path: 'book/01.md', lines: { begin: 42 } });
    expect(r[0]!.fingerprint).toBe(fingerprint(warnings[0]!));
  });

  it('writes JUnit XML with a failure per warning or error', () => {
    const xml = junitReport(warnings, 'check');
    expect(xml).toContain('tests="3" failures="2"');
    expect(xml).toContain('<failure type="missingFont"');
    expect(junitReport([], 'check')).toContain('<testcase classname="postext" name="check"/>');
  });
});

const page = (position: number, text: string, places = text, chapter = 1): PageDigest => ({ position, label: String(position), chapter, text, places });

describe('diffPages', () => {
  it('finds nothing between equal builds', () => {
    const pages = [page(1, 'a'), page(2, 'b')];
    expect(diffPages(pages, pages).changes).toEqual([]);
  });

  it('tells changed, moved, added and removed pages apart', () => {
    const before = [page(1, 'a'), page(2, 'b'), page(3, 'c'), page(4, 'd')];
    const after = [page(1, 'a'), page(2, 'B'), page(3, 'c', 'c2'), page(4, 'd'), page(5, 'e')];
    const d = diffPages(before, after);
    expect(d.changes.map((c) => c.kind)).toEqual(['changed', 'moved', 'added']);
    expect(d.unchanged).toBe(2);
    const removed = diffPages(after, before);
    expect(removed.changes.map((c) => c.kind)).toEqual(['changed', 'moved', 'removed']);
  });

  it('matches pages that a page added before them pushed on', () => {
    const before = [page(1, 'a'), page(2, 'b'), page(3, 'c')];
    const after = [page(1, 'a'), page(2, 'x'), page(3, 'b'), page(4, 'c')];
    const d = diffPages(before, after);
    expect(d.changes.map((c) => c.kind)).toEqual(['added']);
    expect(d.chapters).toEqual([{ chapter: 1, before: 3, after: 4, changed: 1 }]);
  });

  it('summarises in Markdown', () => {
    const md = diffMarkdown(diffPages([page(1, 'a')], [page(1, 'b')]), { images: () => '![changed](x.png)' });
    expect(md).toContain('1 → 1 pages: 1 changed');
    expect(md).toContain('| 1 | changed | ![changed](x.png) |');
  });
});

describe('SOURCE_DATE_EPOCH', () => {
  it('names the date of a reproducible build', () => {
    expect(sourceDate({ SOURCE_DATE_EPOCH: '1700000000' })?.toISOString()).toBe('2023-11-14T22:13:20.000Z');
    expect(sourceDate({ SOURCE_DATE_EPOCH: 'yesterday' })).toBeUndefined();
    expect(sourceDate({})).toBeUndefined();
  });
});
