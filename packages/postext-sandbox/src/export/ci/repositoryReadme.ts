// The README.md of a repository starter (#1963): what the folders hold,
// the commands that build the book on one's own machine, and where each of
// its typefaces comes from. Pure.

import { CI_TOKEN_VARIABLE, ciBuildArgs, ciBuildOutputs, ciWorkflow, type CiSystem, type CiWorkflowOptions } from './ciWorkflow.js';

/** Where a family the book uses comes from when postext builds it. */
export type StarterFontSource = 'bundled' | 'google' | 'system';

export interface StarterFont {
  family: string;
  source: StarterFontSource;
}

export interface RepositoryReadmeOptions extends CiWorkflowOptions {
  /** The book's title. */
  name: string;
  fonts: readonly StarterFont[];
}

const FONT_SOURCE_TEXT: Record<StarterFontSource, string> = {
  bundled: 'In the book (`book/fonts/`)',
  google: 'Google Fonts, downloaded at build time and cached',
  system: 'A system font: install it, or postext sets the nearest open family in its place',
};

const CI_NAMES: Record<CiSystem, string> = {
  github: 'GitHub Actions',
  gitlab: 'GitLab CI',
  bitbucket: 'Bitbucket Pipelines',
  azure: 'Azure Pipelines',
};

/** Where the token that lets the workflow comment goes (#2000). */
const TOKEN_TEXT: Record<CiSystem, string | undefined> = {
  github: undefined,
  gitlab: 'a project access token (role Reporter, scope `api`) in a masked CI/CD variable `POSTEXT_GITLAB_TOKEN` (Settings › CI/CD › Variables); `CI_JOB_TOKEN` cannot write merge request notes',
  bitbucket: 'a repository access token with the Pull requests: Write scope in a secured repository variable `POSTEXT_BITBUCKET_TOKEN`, or an API token with `POSTEXT_BITBUCKET_USER` set to its account e-mail',
  azure: 'the build\'s own token (`System.AccessToken`): give the project\'s build service "Contribute to pull requests" on the repository, and in Azure Repos add a Build validation branch policy so pull requests run the pipeline',
};

/** A Markdown table cell: pipes and line breaks escaped. */
const cell = (text: string): string => text.replace(/[\\|]/g, '\\$&').replace(/[\r\n]+/g, ' ');

export function repositoryReadme(o: RepositoryReadmeOptions): string {
  const book = o.book ?? 'book/';
  const workflow = ciWorkflow(o);
  const outputs = ciBuildOutputs(o);
  const locale = o.locales.length > 1 ? o.locales[0] : undefined;
  const localeArg = locale ? ` --locale ${locale}` : o.locales.length === 1 ? ` --locale ${o.locales[0]}` : '';
  const tag = locale ? `-${locale}` : '';
  const buildArgs = outputs.length > 0 ? ciBuildArgs(outputs, tag) : '--pdf out/book.pdf';
  const check = `check ${book}${o.strict ? ' --strict' : ''}${localeArg}`;
  const build = `build ${book}${localeArg} ${buildArgs}`;
  const npx = `npx postext-cli@${o.version}`;
  const docker = `docker run --rm -v "$PWD:/work" ghcr.io/drnachio/postext:${o.version}`;
  const ci = CI_NAMES[o.system];
  const token = o.previews && CI_TOKEN_VARIABLE[o.system] ? TOKEN_TEXT[o.system] : undefined;

  const lines = [
    `# ${o.name.trim() || 'Book'}`,
    '',
    `The sources of this book, laid out with [Postext](https://postext.dev) ${o.version}.`,
    '',
    '## What is here',
    '',
    `- \`${book}\`: the book as \`postext unpack\` writes it out: \`preset.json\` (the design and the list of chapters), the chapters in Markdown, the pictures and the fonts it carries`,
    `- \`${workflow.path}\`: the ${ci} workflow that checks the book on every push${outputs.length > 0 ? ' and builds it' : ''}`,
    '',
    ...(token ? [`The comment with the pages a ${o.system === 'gitlab' ? 'merge' : 'pull'} request changes needs ${token}.`, ''] : []),
    'To open the book in the Sandbox again, pack the folder (`postext pack book/ -o book.postext`) and import the file.',
    '',
    '## Build it on your machine',
    '',
    'With Node.js:',
    '',
    '```sh',
    `${npx} ${check}`,
    `${npx} ${build}`,
    '```',
    '',
    'With Docker:',
    '',
    '```sh',
    `${docker} ${check}`,
    `${docker} ${build}`,
    '```',
    '',
  ];
  if (o.locales.length > 1) {
    lines.push(
      `The book has ${o.locales.length} editions (${o.locales.map((l) => `\`${l}\``).join(', ')}): \`--locale\` picks the one to build.`,
      '',
    );
  }
  lines.push('## Fonts', '');
  if (o.fonts.length === 0) {
    lines.push('The book names no typeface of its own: postext sets it in its default families.', '');
  } else {
    lines.push('| Family | Where it comes from |', '| --- | --- |');
    for (const f of o.fonts) lines.push(`| ${cell(f.family)} | ${FONT_SOURCE_TEXT[f.source]} |`);
    lines.push('');
    if (o.fonts.some((f) => f.source === 'google')) {
      lines.push(
        `To build without a network, fetch the families once (\`${npx} fonts ${book}\`) and add \`--offline\` to the commands. The \`${o.version}-fonts\` image already carries many open families.`,
        '',
      );
    }
  }
  return `${lines.join('\n')}`;
}
