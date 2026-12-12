// `--validate` (#1962): the written PDF checked by veraPDF, one run per
// PDF/A or PDF/UA target, its failed rules reported as warnings. Without a
// `verapdf` on the PATH it says so and goes on.

import { spawnSync } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { settledConformance, type PdfGenerationConfig, type PdfXStandard } from 'postext';
import type { Reporter } from '../log';

/** The veraPDF flavours of a render's targets (`2u`, `ua1`). */
export function verapdfFlavours(gen: PdfGenerationConfig | undefined, pdfx: PdfXStandard | undefined): string[] {
  const t = settledConformance(gen, pdfx);
  const out: string[] = [];
  if (t.pdfa) out.push(`${t.pdfa.part}${t.pdfa.level}`);
  if (t.pdfua) out.push(t.pdfua2 ? 'ua2' : 'ua1');
  return out;
}

/** The failed rules of a veraPDF XML report: clause and description. */
export function failedRules(xml: string): { clause: string; description: string; checks: number }[] {
  const out: { clause: string; description: string; checks: number }[] = [];
  const re = /<rule\b([^>]*)>\s*<description>([^<]*)<\/description>/g;
  for (let m = re.exec(xml); m; m = re.exec(xml)) {
    const attrs = m[1]!;
    if (!/status="failed"/.test(attrs)) continue;
    const spec = /specification="([^"]*)"/.exec(attrs)?.[1] ?? '';
    const clause = /clause="([^"]*)"/.exec(attrs)?.[1] ?? '';
    const checks = Number(/failedChecks="(\d+)"/.exec(attrs)?.[1] ?? 1);
    out.push({ clause: `${spec} ${clause}`.trim(), description: m[2]!.replace(/&quot;/g, '"').replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&amp;/g, '&'), checks });
  }
  return out;
}

/** Run veraPDF on `bytes` for each flavour; warnings `verapdf.<flavour>`. */
export function validatePdf(bytes: Uint8Array, flavours: readonly string[], reporter: Reporter): void {
  if (flavours.length === 0) {
    reporter.warn({ kind: 'verapdf.noTarget', severity: 'info', message: '--validate: the PDF declares no PDF/A or PDF/UA target (pdfGeneration.conformance, --pdfa, --pdfua)' });
    return;
  }
  if (spawnSync('verapdf', ['--version'], { encoding: 'utf8' }).status !== 0) {
    reporter.warn({ kind: 'verapdf.unavailable', severity: 'info', message: '--validate: veraPDF is not installed (https://verapdf.org), so the PDF was not validated' });
    return;
  }
  const dir = mkdtempSync(join(tmpdir(), 'postext-verapdf-'));
  try {
    const file = join(dir, 'book.pdf');
    writeFileSync(file, bytes);
    for (const flavour of flavours) {
      const run = spawnSync('verapdf', ['--flavour', flavour, '--format', 'xml', file], { encoding: 'utf8', maxBuffer: 256 * 1024 * 1024 });
      const failed = failedRules(run.stdout ?? '');
      if (failed.length === 0 && /isCompliant="true"/.test(run.stdout ?? '')) {
        reporter.detail(`  veraPDF ${flavour}: passed`);
        continue;
      }
      if (failed.length === 0) {
        reporter.warn({ kind: `verapdf.${flavour}`, severity: 'error', message: `veraPDF ${flavour}: no verdict (${(run.stderr ?? '').trim().split('\n').pop() ?? 'no output'})` });
        continue;
      }
      for (const f of failed) {
        reporter.warn({ kind: `verapdf.${flavour}`, severity: 'error', message: `veraPDF ${flavour}: ${f.clause}: ${f.description} (${f.checks} check${f.checks === 1 ? '' : 's'})` });
      }
    }
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}
