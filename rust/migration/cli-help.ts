// Writes the commands and options of the 1.x command as the data that the
// help of the native command reads:
//   bun rust/migration/cli-help.ts packages/postext-rust/src/bin/postext-native/help.json
import { writeFileSync } from 'node:fs';
import { BOOK_COMMANDS, BOOK_OPTIONS, COMMANDS, GLOBAL_OPTIONS } from '../../packages/postext-cli/src/commands';
import type { OptionSpec } from '../../packages/postext-cli/src/args';

// External validators are no part of a program that runs no other one.
const absent = new Set(['validate']);
const options = (list: readonly OptionSpec[]) => list.filter((o) => !absent.has(o.name)).map((o) => ({
  name: o.name,
  ...(o.kind === 'boolean' ? { flag: true } : {}),
  ...(o.short ? { short: o.short } : {}),
  ...(o.arg ? { arg: o.arg } : {}),
  help: o.help,
}));
const data = {
  global: options(GLOBAL_OPTIONS),
  book: options(BOOK_OPTIONS),
  commands: COMMANDS.map((c) => ({
    name: c.name,
    summary: c.summary,
    usage: c.usage,
    ...(c.description ? { description: c.description } : {}),
    ...(BOOK_COMMANDS.has(c.name) ? { book: true } : {}),
    options: options(c.options),
    examples: c.examples.filter((e) => ![...absent].some((name) => e.includes(`--${name}`))),
  })),
};
writeFileSync(process.argv[2]!, `${JSON.stringify(data, null, 1)}\n`);
