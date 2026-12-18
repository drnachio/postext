// When a build fails its run (#2426): `--strict` on any warning, `--fail-on`
// on the problems it names, for the commands that write outputs as for
// `postext check`. A CI job gets exit code 3 instead of a sealed PDF with an
// empty box where a diagram should be; the outputs are still written.

import type { DiagramProblem } from 'postext';
import { UsageError, type Options, type OptionSpec } from './args';
import { style, type Reporter, type Warning } from './log';

export const DIAGRAM_PROBLEMS: readonly DiagramProblem[] = ['syntaxError', 'typeUnsupported', 'styleIgnored', 'unknownClass', 'unknownTheme', 'chartDataMissing', 'scaled', 'hairline', 'textTooSmall', 'staleHint'];

/** `--strict` and `--fail-on` of the commands that write outputs. */
export const FAIL_OPTIONS: OptionSpec[] = [
  { name: 'strict', kind: 'boolean', help: 'Exit code 3 on any warning (the outputs are still written)' },
  { name: 'fail-on', kind: 'string', arg: 'LIST', help: `Exit code 3 on these problems only, comma separated: a diagram problem (${DIAGRAM_PROBLEMS.join(', ')}) or any warning kind (unknownResourceId, missingFont, contrast.lowContrast…)` },
];

/** The commands whose run the policy decides after they finish. */
export const FAIL_POLICY_COMMANDS = new Set(['pdf', 'html', 'epub', 'build']);

/** --fail-on: what fails the run, a diagram problem or a warning kind. */
export function failOnOf(opts: Options): Set<string> | undefined {
  const raw = opts.string('fail-on');
  if (raw === undefined) return undefined;
  const out = new Set<string>();
  for (const p of raw.split(',').map((s) => s.trim()).filter(Boolean)) {
    if (!/^[A-Za-z][\w.-]*$/.test(p)) throw new UsageError(`--fail-on: "${p}" is no problem name (a diagram problem such as ${DIAGRAM_PROBLEMS.slice(0, 3).join(', ')}, or a warning kind)`);
    out.add(p);
  }
  if (out.size === 0) throw new UsageError('--fail-on: name at least one problem');
  return out;
}

/** Whether a warning is one --fail-on names: by its kind, or by its
 *  diagram problem (`syntaxError`, `diagram.syntaxError`). */
export function failOnMatches(w: Warning, failOn: ReadonlySet<string>): boolean {
  if (failOn.has(w.kind)) return true;
  const problem = w.kind === 'diagram' ? w.data?.problem : undefined;
  return typeof problem === 'string' && (failOn.has(problem) || failOn.has(`diagram.${problem}`));
}

/** The warnings that fail the run under the options, or none. */
export function failingWarnings(warnings: readonly Warning[], opts: Options): Warning[] {
  const failOn = failOnOf(opts);
  const strict = opts.flag('strict') === true;
  if (!failOn && !strict) return [];
  return warnings.filter((w) => w.severity !== 'info' && (strict || (failOn !== undefined && failOnMatches(w, failOn))));
}

/** Set exit code 3 when the run's warnings fail it, and say why. */
export function applyFailPolicy(opts: Options, reporter: Reporter): void {
  const failing = failingWarnings(reporter.warnings, opts);
  reporter.data.failPolicy = { strict: opts.flag('strict') === true, ...(opts.string('fail-on') ? { failOn: [...failOnOf(opts)!] } : {}), failing: failing.length, passed: failing.length === 0 };
  if (failing.length === 0) return;
  reporter.exitCode = 3;
  const kinds = [...new Set(failing.map((w) => (w.kind === 'diagram' && typeof w.data?.problem === 'string' ? `diagram.${w.data.problem}` : w.kind)))];
  reporter.info(style.red(`failed: ${failing.length} problem${failing.length === 1 ? '' : 's'} ${opts.flag('strict') === true ? 'under --strict' : 'named by --fail-on'} (${kinds.join(', ')})`));
}
