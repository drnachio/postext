// A book's continuous integration, written for the repository it is kept
// in (#1963): the GitHub Actions workflow that runs the postext action
// (`drnachio/postext`) or the GitLab CI file that runs the postext image.
// Pure: the Books panel's "Export CI workflow…" dialog downloads the text.

/** Where the workflow runs. */
export type CiSystem = 'github' | 'gitlab';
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
  /** GitHub: paint the pages a pull request changes, before and after,
   *  and comment on it. */
  previews: boolean;
  publish: CiPublish;
  /** `postext check --strict`: warnings fail the check too. */
  strict: boolean;
  /** The book's folder in the repository. Default `book/`. */
  book?: string;
  /** The branch pushes to which build and publish. Default `main`. */
  branch?: string;
  /** GitHub: `@v1.139.0` or `@v1`. Default `pinned`. */
  actionRef?: CiActionRef;
}

export interface CiFile {
  /** Where the file goes in the repository. */
  path: string;
  text: string;
}

/** The workflow file for `options.system`. */
export function ciWorkflow(options: CiWorkflowOptions): CiFile {
  return options.system === 'gitlab'
    ? { path: '.gitlab-ci.yml', text: gitlabCi(options) }
    : { path: '.github/workflows/postext.yml', text: githubWorkflow(options) };
}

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

// --- YAML ------------------------------------------------------------------

const YAML_SPECIAL = /^(?:true|false|yes|no|on|off|y|n|null|~|[-+]?(?:\.?\d[\w.+-]*|\.inf|\.nan))$/i;

/** A scalar as YAML reads it back unchanged: plain when it is safe, single
 *  quoted otherwise. `flow`: inside `[ … ]`, where `,[]{}` end it. */
export function yamlScalar(value: string, flow = false): string {
  const plain = value !== ''
    && value === value.trim()
    && !YAML_SPECIAL.test(value)
    && !/^[?:,[\]{}#&*!|>'"%@`]/.test(value)
    && !/^- /.test(value) && value !== '-'
    && !/: |:$| #|[\n\t]/.test(value)
    && !(flow && /[,[\]{}]/.test(value));
  return plain ? value : `'${value.replace(/'/g, "''")}'`;
}

const flowList = (values: readonly string[]): string => `[${values.map((v) => yamlScalar(v, true)).join(', ')}]`;

/** `key: value` lines at `indent`, scalars quoted as needed; `undefined`
 *  values are left out. */
function mapping(indent: string, entries: readonly (readonly [string, string | undefined])[]): string[] {
  return entries.filter((e): e is readonly [string, string] => e[1] !== undefined).map(([k, v]) => `${indent}${k}: ${yamlScalar(v)}`);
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

// --- GitLab CI -------------------------------------------------------------

function gitlabCi(o: CiWorkflowOptions): string {
  const book = o.book ?? 'book/';
  const outputs = ciBuildOutputs(o);
  const multi = o.locales.length > 1;
  const single = o.locales.length === 1 ? o.locales[0] : undefined;
  const locale = multi ? ' --locale "$LOCALE"' : single ? ` --locale ${shellSafe(single)}` : '';
  const tag = multi ? '-$LOCALE' : '';
  const matrix = multi ? ['  parallel:', '    matrix:', `      - LOCALE: ${flowList(o.locales)}`] : [];
  const names = listText(outputs.map(outputName));
  const item = (command: string) => `    - ${yamlScalar(command)}`;
  const lines: string[] = [
    `# The book's checks and builds, written by the Postext Sandbox ${o.version}.`,
    `# It goes at the root of the repository as .gitlab-ci.yml. Each push checks the Markdown in ${book}`,
    `# (findings in the merge request's code quality report)${outputs.length > 0 ? ` and builds ${names}` : ''}.`,
    ...(o.publish === 'pages' ? ['# Pushes to the default branch publish the HTML edition on GitLab Pages.'] : []),
    ...(o.publish === 'release' ? ['# A v* tag makes a release that links the files.'] : []),
    '# The image carries postext and open font families: https://github.com/drnachio/postext',
    'image:',
    `  name: ${yamlScalar(`ghcr.io/drnachio/postext:${o.version}-fonts`)}`,
    `  entrypoint: ${flowList([''])}`,
    '',
    `stages: ${flowList(['check', ...(outputs.length > 0 ? ['build'] : []), ...(o.publish !== 'none' ? ['deploy'] : [])])}`,
    '',
    'check:',
    '  stage: check',
    ...matrix,
    '  script:',
    item(`postext check ${book}${o.strict ? ' --strict' : ''}${locale} --report-format gitlab --report-file gl-code-quality-report.json`),
    '  artifacts:',
    '    when: always',
    '    reports:',
    '      codequality: gl-code-quality-report.json',
  ];

  if (outputs.length > 0) {
    lines.push(
      '',
      'build:',
      '  stage: build',
      ...matrix,
      '  script:',
      item(`postext build ${book}${locale} ${ciBuildArgs(outputs, tag, multi)}`),
      '  artifacts:',
      `    name: ${yamlScalar(multi ? 'book-$LOCALE' : 'book')}`,
      '    paths:',
      '      - out/',
    );
  }

  if (o.publish === 'pages') {
    lines.push('', 'pages:', '  stage: deploy', '  script:');
    if (multi) {
      for (const l of o.locales) lines.push(item(`postext html ${book} --locale ${shellSafe(l)} -o public/${shellSafe(l)}/`));
      lines.push(item(`printf '%s\\n' '<!doctype html><meta charset="utf-8"><meta http-equiv="refresh" content="0; url=${shellSafe(o.locales[0]!)}/">' > public/index.html`));
    } else {
      lines.push(item(`postext html ${book}${locale} -o public/`));
    }
    lines.push(
      '  artifacts:',
      '    paths:',
      '      - public',
      '  rules:',
      '    - if: $CI_COMMIT_BRANCH == $CI_DEFAULT_BRANCH',
    );
  }

  if (o.publish === 'release') {
    const files = (o.locales.length > 1 ? o.locales.map((l) => `-${shellSafe(l)}`) : ['']).flatMap((t) =>
      outputs.filter((x) => x === 'pdf' || x === 'epub').map((x) => `book${t}.${x}`));
    lines.push(
      '',
      'release:',
      '  stage: deploy',
      '  image: registry.gitlab.com/gitlab-org/release-cli:latest',
      '  needs:',
      '    - job: build',
      '      artifacts: true',
      '  rules:',
      '    - if: $CI_COMMIT_TAG =~ /^v/',
      '  script:',
      item('echo "Release $CI_COMMIT_TAG"'),
      '  artifacts:',
      '    expire_in: never',
      '    paths:',
      ...files.map((f) => `      - ${yamlScalar(`out/${f}`)}`),
      '  release:',
      '    tag_name: $CI_COMMIT_TAG',
      '    description: Book $CI_COMMIT_TAG',
      '    assets:',
      '      links:',
      ...files.flatMap((f) => [
        `        - name: ${yamlScalar(f)}`,
        `          url: ${yamlScalar(`$CI_PROJECT_URL/-/jobs/$CI_JOB_ID/artifacts/raw/out/${f}`)}`,
      ]),
    );
  }
  return `${lines.join('\n')}\n`;
}

// --- shared ----------------------------------------------------------------

function outputName(o: CiOutput): string {
  return { pdf: 'the PDF', epub: 'the EPUB', html: 'the HTML edition', images: 'page images' }[o];
}

/** `a`, `a and b`, `a, b and c`. */
function listText(items: readonly string[]): string {
  return items.length < 2 ? items.join('') : `${items.slice(0, -1).join(', ')} and ${items[items.length - 1]}`;
}

/** A language tag as a shell word: tags are letters, digits and hyphens;
 *  anything else is dropped. */
function shellSafe(tag: string): string {
  return tag.replace(/[^A-Za-z0-9-]/g, '');
}
