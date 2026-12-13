// A book's continuous integration, written for the repository it is kept
// in (#1963, #2000): the GitHub Actions workflow that runs the postext
// action (`drnachio/postext`), the GitLab CI file that runs the postext
// image, or the Bitbucket and Azure pipelines that install the executable.
// Pure: the Books panel's "Export CI workflow…" dialog downloads the text.

import { azurePipelines } from './azureCi.js';
import { bitbucketPipelines } from './bitbucketCi.js';
import { flowList, listText, mapping, outputName, shellSafe, yamlScalar } from './ciShared.js';
import { gitlabCi } from './gitlabCi.js';

export { yamlScalar } from './ciShared.js';

/** Where the workflow runs. */
export type CiSystem = 'github' | 'gitlab' | 'bitbucket' | 'azure';
/** The systems in the order the dialog lists them. */
export const CI_SYSTEMS: readonly CiSystem[] = ['github', 'gitlab', 'bitbucket', 'azure'];
/** The systems with a Pages host and releases the workflow can publish to. */
export const CI_PUBLISHING: readonly CiSystem[] = ['github', 'gitlab'];
/** What the build writes. */
export type CiOutput = 'pdf' | 'epub' | 'html' | 'images';
/** Where the build goes once it passes: nowhere, the HTML edition to the
 *  host's Pages, or the PDF and EPUB attached to a release on `v*` tags. */
export type CiPublish = 'none' | 'pages' | 'release';
/** GitHub: how the workflow names the action, which runs the executable
 *  of the release it is named by. `pinned` (the default): `@v<version>`,
 *  raised by Dependabot; `major`: the moving `@v<major>` tag the release
 *  job keeps on the newest release (#1999). */
export type CiActionRef = 'pinned' | 'major';

/** The outputs in the order the build names them. */
export const CI_OUTPUTS: readonly CiOutput[] = ['pdf', 'epub', 'html', 'images'];

export interface CiWorkflowOptions {
  system: CiSystem;
  /** The postext version the workflow pins (the Sandbox's own). */
  version: string;
  outputs: readonly CiOutput[];
  /** The editions built, one job each when there are several. Empty: the
   *  language the book is written in. */
  locales: readonly string[];
  /** Paint the pages a pull or merge request changes, before and after,
   *  and comment on it (GitLab, Bitbucket and Azure with a token, #2000). */
  previews: boolean;
  /** GitHub and GitLab; Bitbucket and Azure publish nothing. */
  publish: CiPublish;
  /** `postext check --strict`: warnings fail the check too. */
  strict: boolean;
  /** The book's folder in the repository. Default `book/`. */
  book?: string;
  /** The branch pushes to which build and publish. Default `main`. */
  branch?: string;
  /** GitHub: `@v1.133.0` or `@v1`. Default `pinned`. */
  actionRef?: CiActionRef;
}

export interface CiFile {
  /** Where the file goes in the repository. */
  path: string;
  text: string;
}

/** The workflow file for `options.system`. */
export function ciWorkflow(options: CiWorkflowOptions): CiFile {
  const o = CI_PUBLISHING.includes(options.system) ? options : { ...options, publish: 'none' as const };
  switch (o.system) {
    case 'gitlab': return { path: '.gitlab-ci.yml', text: gitlabCi(o) };
    case 'bitbucket': return { path: 'bitbucket-pipelines.yml', text: bitbucketPipelines(o) };
    case 'azure': return { path: 'azure-pipelines.yml', text: azurePipelines(o) };
    default: return { path: '.github/workflows/postext.yml', text: githubWorkflow(o) };
  }
}

/** The variable the host's comment token goes in, for the README and the
 *  dialog; GitHub's own token needs none. */
export const CI_TOKEN_VARIABLE: Record<CiSystem, string | undefined> = {
  github: undefined,
  gitlab: 'POSTEXT_GITLAB_TOKEN',
  bitbucket: 'POSTEXT_BITBUCKET_TOKEN',
  azure: 'System.AccessToken',
};

/** The outputs the build writes: what was asked, and a PDF for a release
 *  that would attach nothing. */
export function ciBuildOutputs(options: Pick<CiWorkflowOptions, 'outputs' | 'publish'>): CiOutput[] {
  const asked = CI_OUTPUTS.filter((o) => options.outputs.includes(o));
  if (options.publish === 'release' && !asked.includes('pdf') && !asked.includes('epub')) return ['pdf', ...asked];
  return asked;
}

/** The build's file options, each name marked with the edition (`tag`,
 *  appended to the base name: `-${{ matrix.locale }}`, `-$LOCALE`). */
export function ciBuildArgs(outputs: readonly CiOutput[], tag = '', quote = false): string {
  const path = (p: string) => (quote ? `"${p}"` : p);
  const args: Record<CiOutput, string> = {
    pdf: `--pdf ${path(`out/book${tag}.pdf`)}`,
    epub: `--epub ${path(`out/book${tag}.epub`)}`,
    html: `--html ${path(`out/html${tag}/`)}`,
    images: `--images ${path(`out/pages${tag}/`)}`,
  };
  return CI_OUTPUTS.filter((o) => outputs.includes(o)).map((o) => args[o]).join(' ');
}

// --- GitHub Actions --------------------------------------------------------

const MATRIX_TAG = '-${{ matrix.locale }}';

function githubWorkflow(o: CiWorkflowOptions): string {
  const book = o.book ?? 'book/';
  const branch = o.branch ?? 'main';
  const outputs = ciBuildOutputs(o);
  const multi = o.locales.length > 1;
  const major = o.actionRef === 'major';
  const majorTag = `v${o.version.split('.')[0]}`;
  const action = `drnachio/postext@${major ? majorTag : `v${o.version}`}`;
  const names = listText(outputs.map(outputName));
  const lines: string[] = [
    `# The book's checks and builds, written by the Postext Sandbox ${o.version}.`,
    '# It goes in .github/workflows/postext.yml. Each push and pull request checks',
    `# the Markdown in ${book}${o.strict ? ' (warnings fail it too)' : ''}${outputs.length > 0 ? ` and builds ${names}` : ''}.`,
    ...(o.previews ? ['# Pull requests get a comment with the pages they change, before and after.'] : []),
    ...(o.publish === 'pages' ? [`# Pushes to ${branch} publish the HTML edition on GitHub Pages (Settings › Pages › Source: GitHub Actions).`] : []),
    ...(o.publish === 'release' ? ['# A v* tag attaches the files to the GitHub release of that tag.'] : []),
    ...(major
      ? [`# @${majorTag} runs the newest ${majorTag}.x release; pin @v${o.version} to repeat a build exactly.`]
      : [`# Pinned to postext ${o.version} (Dependabot's github-actions updates raise it); @${majorTag} follows each ${majorTag}.x release instead.`]),
    '# The action: https://github.com/drnachio/postext',
    'name: Book',
    '',
    'on:',
    '  push:',
    `    branches: ${flowList([branch])}`,
    ...(o.publish === 'release' ? [`    tags: ${flowList(['v*'])}`] : []),
    '  pull_request:',
    '',
    'permissions:',
    '  contents: read',
    ...(o.previews ? ['  pull-requests: write'] : []),
    '',
    'jobs:',
  ];

  // The steps' shared inputs.
  const step = (name: string, inputs: readonly (readonly [string, string | undefined])[]): string[] => [
    `      - name: ${yamlScalar(name)}`,
    `        uses: ${action}`,
    '        with:',
    ...mapping('          ', [['book', book], ...inputs]),
  ];
  const checkStep = step('Check', [
    ['command', 'check'],
    ['args', o.strict ? '--strict' : undefined],
    ['locales', o.locales.length > 0 ? o.locales.join(',') : undefined],
    ['previews', o.previews ? 'changed' : 'none'],
    ['artifact-name', 'check'],
  ]);
  const buildStep = (locale: string | undefined, tag: string) => step(tag ? `Build (\${{ matrix.locale }})` : 'Build', [
    ['command', 'build'],
    ['args', ciBuildArgs(outputs, tag)],
    ['locales', locale],
    ['previews', 'none'],
    ['comment', 'false'],
    ['artifact-name', `outputs${tag}`],
  ]);
  const checkout = '      - uses: actions/checkout@v4';

  let buildJob: string;
  if (!multi) {
    buildJob = 'book';
    lines.push(
      '  book:',
      '    runs-on: ubuntu-latest',
      '    steps:',
      checkout,
      ...checkStep,
      ...(outputs.length > 0 ? buildStep(o.locales[0], '') : []),
    );
  } else {
    lines.push('  check:', '    runs-on: ubuntu-latest', '    steps:', checkout, ...checkStep);
    buildJob = 'check';
    if (outputs.length > 0) {
      buildJob = 'build';
      lines.push(
        '',
        '  build:',
        '    needs: check',
        '    runs-on: ubuntu-latest',
        '    strategy:',
        '      fail-fast: false',
        '      matrix:',
        `        locale: ${flowList(o.locales)}`,
        '    steps:',
        checkout,
        ...buildStep('${{ matrix.locale }}', MATRIX_TAG),
      );
    }
  }

  if (o.publish === 'pages') {
    lines.push(
      '',
      '  pages:',
      `    needs: ${buildJob}`,
      `    if: github.event_name == 'push' && github.ref == 'refs/heads/${branch}'`,
      '    runs-on: ubuntu-latest',
      '    permissions:',
      '      contents: read',
      '      pages: write',
      '      id-token: write',
      '    environment:',
      '      name: github-pages',
      '      url: ${{ steps.deploy.outputs.page_url }}',
      '    steps:',
      checkout,
    );
    const html = (locale: string | undefined, dir: string) => step(locale && multi ? `HTML edition (${locale})` : 'HTML edition', [
      ['command', 'html'],
      ['args', `-o ${dir}`],
      ['locales', locale],
      ['previews', 'none'],
      ['comment', 'false'],
      ['upload', 'false'],
    ]);
    if (multi) {
      for (const l of o.locales) lines.push(...html(l, `site/${shellSafe(l)}/`));
      lines.push(
        '      - name: Language index',
        '        run: |',
        `          printf '%s\\n' '<!doctype html><meta charset="utf-8"><meta http-equiv="refresh" content="0; url=${shellSafe(o.locales[0]!)}/">' > site/index.html`,
      );
    } else {
      lines.push(...html(o.locales[0], 'site/'));
    }
    lines.push(
      '      - uses: actions/upload-pages-artifact@v3',
      '        with:',
      '          path: site/',
      '      - id: deploy',
      '        uses: actions/deploy-pages@v4',
    );
  }

  if (o.publish === 'release') {
    const globs = outputs.filter((x) => x === 'pdf' || x === 'epub').map((x) => `dist/*.${x}`).join(' ');
    lines.push(
      '',
      '  release:',
      `    needs: ${buildJob}`,
      "    if: startsWith(github.ref, 'refs/tags/v')",
      '    runs-on: ubuntu-latest',
      '    permissions:',
      '      contents: write',
      '    steps:',
      '      - uses: actions/download-artifact@v4',
      '        with:',
      `          pattern: ${yamlScalar('outputs*')}`,
      '          path: dist/',
      '          merge-multiple: true',
      '      - name: Attach to the release',
      '        env:',
      '          GH_TOKEN: ${{ github.token }}',
      '        run: |',
      '          gh release view "$GITHUB_REF_NAME" --repo "$GITHUB_REPOSITORY" > /dev/null 2>&1 \\',
      '            || gh release create "$GITHUB_REF_NAME" --repo "$GITHUB_REPOSITORY" --title "$GITHUB_REF_NAME" --generate-notes',
      `          gh release upload "$GITHUB_REF_NAME" ${globs} --repo "$GITHUB_REPOSITORY" --clobber`,
    );
  }
  return `${lines.join('\n')}\n`;
}

