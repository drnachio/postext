// `--report-format` (#1963): a run's warnings in the forms CI systems read, so a
// pull request shows `postext check` findings on the Markdown lines that
// cause them without a wrapper of its own.
//
//   json     the `--json` report
//   github   GitHub Actions workflow commands (::error file=…,line=…::…)
//   sarif    SARIF 2.1.0, for GitHub code scanning and other viewers
//   gitlab   a GitLab Code Quality report
//   junit    JUnit XML, one test case per finding, for test reporters
//
// A folder's files are named by the path it was given (`book/02.md`);
// `--path-prefix` puts a folder in front of each file, for a bundle's
// `chapters/02.md` or a run outside the repository root.

import { createHash } from 'node:crypto';
import type { Warning } from '../log';

export const REPORT_FORMATS = ['json', 'github', 'sarif', 'gitlab', 'junit'] as const;
export type ReportFormat = (typeof REPORT_FORMATS)[number];

/** Where a warning points: file and line, when `at` names them. */
export interface Location {
  file: string;
  line?: number;
}

/** `chapters/02.md:14` → its file and line, the prefix in front of the file. */
export function locationOf(at: string | undefined, prefix = ''): Location | undefined {
  if (!at) return undefined;
  const m = /^(.*?):(\d+)$/.exec(at);
  const file = m ? m[1]! : at;
  if (!file) return undefined;
  const joined = prefix ? `${prefix.replace(/\/+$/, '')}/${file.replace(/^\.?\/+/, '')}` : file;
  return { file: joined, ...(m ? { line: Number(m[2]) } : {}) };
}

/** The message with the page it was found on, when it has one. */
const withPage = (w: Warning) => (w.page && !w.message.includes(`page ${w.page}`) ? `${w.message} (page ${w.page})` : w.message);

// ── GitHub workflow commands ────────────────────────────────────────────
const ghData = (s: string) => s.replace(/%/g, '%25').replace(/\r/g, '%0D').replace(/\n/g, '%0A');
const ghProp = (s: string) => ghData(s).replace(/:/g, '%3A').replace(/,/g, '%2C');

export function githubAnnotations(warnings: readonly Warning[], prefix?: string): string {
  return warnings.map((w) => {
    const level = w.severity === 'error' ? 'error' : w.severity === 'warning' ? 'warning' : 'notice';
    const loc = locationOf(w.at, prefix);
    const props = [
      ...(loc ? [`file=${ghProp(loc.file)}`, ...(loc.line ? [`line=${loc.line}`] : [])] : []),
      `title=${ghProp(`postext ${w.kind}`)}`,
    ];
    return `::${level} ${props.join(',')}::${ghData(withPage(w))}`;
  }).join('\n') + (warnings.length ? '\n' : '');
}

// ── SARIF 2.1.0 ─────────────────────────────────────────────────────────
export function sarifReport(warnings: readonly Warning[], version: string, prefix?: string): object {
  const kinds = [...new Set(warnings.map((w) => w.kind))].sort();
  return {
    $schema: 'https://json.schemastore.org/sarif-2.1.0.json',
    version: '2.1.0',
    runs: [{
      tool: {
        driver: {
          name: 'postext',
          version,
          informationUri: 'https://postext.dev/en/docs/command-line',
          rules: kinds.map((id) => ({ id, name: id, shortDescription: { text: `postext ${id}` } })),
        },
      },
      results: warnings.map((w) => {
        const loc = locationOf(w.at, prefix);
        return {
          ruleId: w.kind,
          ruleIndex: kinds.indexOf(w.kind),
          level: w.severity === 'error' ? 'error' : w.severity === 'warning' ? 'warning' : 'note',
          message: { text: withPage(w) },
          ...(loc ? {
            locations: [{
              physicalLocation: {
                artifactLocation: { uri: loc.file },
                ...(loc.line ? { region: { startLine: loc.line } } : {}),
              },
            }],
          } : {}),
          partialFingerprints: { postextFinding: fingerprint(w) },
        };
      }),
    }],
  };
}

// ── GitLab Code Quality ─────────────────────────────────────────────────
export function gitlabReport(warnings: readonly Warning[], prefix?: string): object[] {
  return warnings.map((w) => {
    const loc = locationOf(w.at, prefix);
    return {
      description: withPage(w),
      check_name: w.kind,
      fingerprint: fingerprint(w),
      severity: w.severity === 'error' ? 'major' : w.severity === 'warning' ? 'minor' : 'info',
      location: { path: loc?.file ?? 'postext', lines: { begin: loc?.line ?? 1 } },
    };
  });
}

// ── JUnit XML ───────────────────────────────────────────────────────────
const xml = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

export function junitReport(warnings: readonly Warning[], command: string, prefix?: string): string {
  const failures = warnings.filter((w) => w.severity !== 'info');
  const cases = warnings.map((w) => {
    const loc = locationOf(w.at, prefix);
    const name = `${w.kind}${loc ? ` ${loc.file}${loc.line ? `:${loc.line}` : ''}` : ''}`;
    const body = w.severity === 'info'
      ? `<system-out>${xml(withPage(w))}</system-out>`
      : `<failure type="${xml(w.kind)}" message="${xml(withPage(w))}">${xml(`${w.severity}: ${withPage(w)}`)}</failure>`;
    return `    <testcase classname="postext.${xml(w.kind)}" name="${xml(name)}"${loc ? ` file="${xml(loc.file)}"` : ''}>${body}</testcase>`;
  });
  // A clean run still reports one passing case, so the suite is not empty.
  if (cases.length === 0) cases.push(`    <testcase classname="postext" name="${xml(command)}"/>`);
  return [
    '<?xml version="1.0" encoding="UTF-8"?>',
    `<testsuites name="postext ${xml(command)}" tests="${cases.length}" failures="${failures.length}">`,
    `  <testsuite name="postext ${xml(command)}" tests="${cases.length}" failures="${failures.length}">`,
    ...cases,
    '  </testsuite>',
    '</testsuites>',
    '',
  ].join('\n');
}

/** A finding's stable id across runs: its kind, place and message. */
export function fingerprint(w: Warning): string {
  return createHash('sha256').update(`${w.kind}\n${w.at ?? ''}\n${w.message}`).digest('hex').slice(0, 32);
}

/** The report of a run in `format` (not `json`, which main.ts writes). */
export function formatReport(format: Exclude<ReportFormat, 'json'>, warnings: readonly Warning[], meta: { command: string; version: string; prefix?: string }): string {
  switch (format) {
    case 'github': return githubAnnotations(warnings, meta.prefix);
    case 'sarif': return `${JSON.stringify(sarifReport(warnings, meta.version, meta.prefix), null, 2)}\n`;
    case 'gitlab': return `${JSON.stringify(gitlabReport(warnings, meta.prefix), null, 2)}\n`;
    case 'junit': return junitReport(warnings, meta.command, meta.prefix);
  }
}

/** `--report-format gitlab,junit --report-file a.json,b.xml` (#2000): one
 *  run, several reports, the files paired with the formats in order. A
 *  string says what is wrong with the options. */
export function reportTargets(format: string | undefined, file: string | undefined): { format: ReportFormat; file?: string }[] | string {
  if (format === undefined) return [];
  const formats = format.split(',').map((f) => f.trim());
  const bad = formats.find((f) => !(REPORT_FORMATS as readonly string[]).includes(f));
  if (bad !== undefined) return `--report-format must be ${REPORT_FORMATS.join(', ')}, or several comma separated (got "${bad}")`;
  if (new Set(formats).size !== formats.length) return '--report-format names a format twice';
  const files = file === undefined ? [] : file.split(',').map((f) => f.trim());
  if (formats.length > 1 && files.length !== formats.length) return `--report-format names ${formats.length} formats: give --report-file as many files, comma separated`;
  return formats.map((f, k) => ({ format: f as ReportFormat, ...(files[k] ? { file: files[k] } : {}) }));
}
