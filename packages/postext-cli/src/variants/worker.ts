// A thread that builds one variant of a book (#1984, `--all-variants
// --jobs N`): the command run with the variant's options, its report sent
// back to the thread that runs them all.

import '../env';
import { Options, type OptionValue } from '../args';
import { findCommand } from '../commands';
import { Reporter, type OutputRecord, type Warning } from '../log';

declare const self: Worker;

export interface VariantJob {
  command: string;
  inputs: string[];
  options: Record<string, OptionValue>;
}

export interface VariantDone {
  outputs: OutputRecord[];
  warnings: Warning[];
  pages?: number;
  exitCode: number;
  error?: string;
}

self.addEventListener('message', (event: MessageEvent<VariantJob>) => {
  void (async () => {
    const job = event.data;
    const opts = new Options(job.options);
    const reporter = new Reporter(opts.flag('verbose') ? 'verbose' : 'normal', true, true);
    let error: string | undefined;
    try {
      const spec = findCommand(job.command);
      if (!spec) throw new Error(`Unknown command "${job.command}"`);
      const mod = await spec.run();
      await mod.default({ command: job.command, inputs: job.inputs, opts, reporter });
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
    self.postMessage({
      outputs: reporter.outputs,
      warnings: reporter.warnings,
      ...(typeof reporter.data.pages === 'number' ? { pages: reporter.data.pages } : {}),
      exitCode: reporter.exitCode,
      ...(error !== undefined ? { error } : {}),
    } satisfies VariantDone);
  })();
});
