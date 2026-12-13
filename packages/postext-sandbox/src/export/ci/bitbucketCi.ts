// The Bitbucket Pipelines file of a book (#2000): each push checks the
// book (findings in the Tests tab, from the JUnit report in test-results/)
// and builds it, one step per edition; pull requests add a step that
// compares the pages with the destination branch and posts the summary as
// a comment, with the images in the step's artifacts. Pure.

import { ciBuildArgs, ciBuildOutputs, type CiWorkflowOptions } from './ciWorkflow.js';
import { installLines, listText, outputName, pageChangeLines, shellSafe, yamlScalar } from './ciShared.js';

export function bitbucketPipelines(o: CiWorkflowOptions): string {
  const book = o.book ?? 'book/';
  const outputs = ciBuildOutputs(o);
  const names = listText(outputs.map(outputName));
  const item = (indent: string, command: string) => `${indent}- ${yamlScalar(command)}`;
  const install = (indent: string): string[] => [
    item(indent, 'export POSTEXT_CACHE_DIR="$BITBUCKET_CLONE_DIR/.postext-cache"'),
    item(indent, 'BIN="$POSTEXT_CACHE_DIR/bin"'),
    `${indent}- |`,
    ...installLines(o.version).map((l) => `${indent}  ${l}`),
    item(indent, 'export PATH="$BIN:$PATH"'),
  ];
  const editions = o.locales.length > 0 ? o.locales : [undefined];
  const multi = editions.length > 1;

  const bookStep = (indent: string, locale: string | undefined): string[] => {
    const l = locale ? shellSafe(locale) : undefined;
    const arg = l ? ` --locale ${l}` : '';
    const tag = multi && l ? `-${l}` : '';
    const s = `${indent}    `;
    return [
      `${indent}- step:`,
      `${indent}    name: ${yamlScalar(l && multi ? `Book (${l})` : 'Book')}`,
      `${indent}    caches:`,
      `${indent}      - postext`,
      `${indent}    script:`,
      ...install(`${s}  `),
      item(`${s}  `, 'mkdir -p test-results'),
      item(`${s}  `, `postext check ${book}${o.strict ? ' --strict' : ''}${arg} --report-format junit --report-file test-results/postext${tag}.xml`),
      ...(outputs.length > 0 ? [item(`${s}  `, `postext build ${book}${arg} ${ciBuildArgs(outputs, tag)}`)] : []),
      ...(outputs.length > 0 ? [`${s}artifacts:`, `${s}  - ${yamlScalar('out/**')}`] : []),
    ];
  };
  const steps = (indent: string): string[] => (multi
    ? [`${indent}- parallel:`, `${indent}    steps:`, ...editions.flatMap((l) => bookStep(`${indent}      `, l))]
    : bookStep(indent, editions[0]));

  const lines: string[] = [
    `# The book's checks and builds, written by the Postext Sandbox ${o.version}.`,
    `# It goes at the root of the repository as bitbucket-pipelines.yml. Each push checks the Markdown`,
    `# in ${book} (findings in the Tests tab)${outputs.length > 0 ? ` and builds ${names}` : ''}.`,
    ...(o.previews
      ? [
        '# Pull requests get a comment with the pages they change: it needs a repository access token',
        '# (Pull requests: write) in a secured repository variable POSTEXT_BITBUCKET_TOKEN, or an API token',
        '# with POSTEXT_BITBUCKET_USER set to its account e-mail. The images are in the step\'s artifacts.',
      ]
      : []),
    `# Each step downloads postext ${o.version} and checks it against the release's SHA256SUMS.`,
    '# Documented at https://postext.dev/en/docs/integration-ci',
    'image: atlassian/default-image:4',
    '',
    'definitions:',
    '  caches:',
    '    postext: .postext-cache',
    '',
    'pipelines:',
    '  default:',
    ...steps('    '),
  ];

  if (o.previews) {
    lines.push(
      '  pull-requests:',
      `    ${yamlScalar('**')}:`,
      '      - step:',
      '          name: Page changes',
      '          caches:',
      '            - postext',
      '          script:',
      ...install('            '),
      // A pull request's pipeline builds the merge with the destination:
      // its tip is the base.
      ...pageChangeLines({
        book,
        locale: o.locales[0],
        fetch: '"$BITBUCKET_PR_DESTINATION_BRANCH"',
        host: 'bitbucket',
        artifactsUrl: 'https://bitbucket.org/$BITBUCKET_WORKSPACE/$BITBUCKET_REPO_SLUG/pipelines/results/$BITBUCKET_BUILD_NUMBER',
      }).map((c) => item('            ', c)),
      '          artifacts:',
      `            - ${yamlScalar('postext-diff/**')}`,
    );
  }
  return `${lines.join('\n')}\n`;
}
