// The Azure Pipelines file of a book (#2000): a job that installs postext,
// checks the book (JUnit through PublishTestResults@2, so findings show in
// the Tests tab) and builds it, one job per edition; on pull requests a
// job that compares the pages with the target branch, posts the summary as
// a pull request thread with the build's own token and publishes the
// images as a pipeline artifact. Pure.

import { ciBuildArgs, ciBuildOutputs, type CiWorkflowOptions } from './ciWorkflow.js';
import { flowList, installLines, listText, outputName, pageChangeLines, shellSafe, yamlScalar } from './ciShared.js';

export function azurePipelines(o: CiWorkflowOptions): string {
  const book = o.book ?? 'book/';
  const branch = o.branch ?? 'main';
  const outputs = ciBuildOutputs(o);
  const names = listText(outputs.map(outputName));
  const multi = o.locales.length > 1;
  const single = o.locales.length === 1 ? shellSafe(o.locales[0]!) : undefined;
  const locale = multi ? ' --locale "$LOCALE"' : single ? ` --locale ${single}` : '';
  const tag = multi ? '-$LOCALE' : '';

  const install = (): string[] => [
    '      - task: Cache@2',
    '        displayName: Cache postext and its fonts',
    '        inputs:',
    `          key: ${yamlScalar(`postext | "${o.version}" | "$(Agent.OS)"`)}`,
    '          path: $(POSTEXT_CACHE_DIR)',
    '      - bash: |',
    '          BIN="$POSTEXT_CACHE_DIR/bin"',
    ...installLines(o.version).map((l) => `          ${l}`),
    '          echo "##vso[task.prependpath]$BIN"',
    `        displayName: ${yamlScalar(`Install postext ${o.version}`)}`,
  ];
  const bash = (name: string, command: string, extra: string[] = []): string[] => [
    `      - bash: ${yamlScalar(command)}`,
    `        displayName: ${yamlScalar(name)}`,
    ...extra,
  ];

  const lines: string[] = [
    `# The book's checks and builds, written by the Postext Sandbox ${o.version}.`,
    `# It goes at the root of the repository as azure-pipelines.yml. Each push to ${branch} and each`,
    `# pull request checks the Markdown in ${book} (findings in the Tests tab)${outputs.length > 0 ? ` and builds ${names}` : ''}.`,
    ...(o.previews
      ? [
        '# Pull requests get a thread with the pages they change; the images are a pipeline artifact.',
        '# The thread is written with the build\'s own token: give the build service "Contribute to',
        '# pull requests" on the repository. In Azure Repos a branch policy (Build validation) runs',
        '# the pipeline on pull requests; the pr: trigger below is for GitHub and Bitbucket repositories.',
      ]
      : []),
    `# Each job downloads postext ${o.version} and checks it against the release's SHA256SUMS.`,
    '# Documented at https://postext.dev/en/docs/integration-ci',
    'trigger:',
    '  branches:',
    `    include: ${flowList([branch])}`,
    'pr:',
    '  branches:',
    `    include: ${flowList(['*'])}`,
    '',
    'pool:',
    '  vmImage: ubuntu-latest',
    '',
    'variables:',
    '  POSTEXT_CACHE_DIR: $(Pipeline.Workspace)/.postext-cache',
    '',
    'jobs:',
    '  - job: book',
    `    displayName: ${multi ? 'Book ($(LOCALE))' : 'Book'}`,
  ];
  if (multi) {
    lines.push('    strategy:', '      matrix:');
    // A matrix entry is named with letters, digits and underscores.
    for (const l of o.locales) lines.push(`        ${yamlScalar(shellSafe(l).replace(/-/g, '_'))}:`, `          LOCALE: ${yamlScalar(shellSafe(l))}`);
  }
  lines.push(
    '    steps:',
    ...install(),
    ...bash('Check', `postext check ${book}${o.strict ? ' --strict' : ''}${locale} --report-format junit --report-file postext-junit.xml`),
    '      - task: PublishTestResults@2',
    '        displayName: Findings',
    '        condition: succeededOrFailed()',
    '        inputs:',
    '          testResultsFormat: JUnit',
    '          testResultsFiles: postext-junit.xml',
    `          testRunTitle: ${yamlScalar(multi ? 'postext check $(LOCALE)' : 'postext check')}`,
  );
  if (outputs.length > 0) {
    lines.push(
      ...bash('Build', `postext build ${book}${locale} ${ciBuildArgs(outputs, tag, multi)}`),
      '      - task: PublishPipelineArtifact@1',
      '        inputs:',
      '          targetPath: out',
      `          artifact: ${yamlScalar(multi ? 'book-$(LOCALE)' : 'book')}`,
    );
  }
  if (o.previews) {
    lines.push(
      '',
      '  - job: page_changes',
      '    displayName: Page changes',
      "    condition: eq(variables['Build.Reason'], 'PullRequest')",
      '    steps:',
      // The base is fetched after the checkout, with its credentials.
      '      - checkout: self',
      '        persistCredentials: true',
      ...install(),
      '      - bash: |',
      // A pull request build checks out the merge with the target branch:
      // the branch's tip is the base.
      ...pageChangeLines({
        book,
        locale: o.locales[0],
        fetch: '"$SYSTEM_PULLREQUEST_TARGETBRANCH"',
        host: 'azure',
        artifactsUrl: '${SYSTEM_COLLECTIONURI}${SYSTEM_TEAMPROJECTID}/_build/results?buildId=${BUILD_BUILDID}&view=artifacts',
      }).map((l) => `          ${l}`),
      '        displayName: Compare the pages',
      '        env:',
      '          SYSTEM_ACCESSTOKEN: $(System.AccessToken)',
      '      - task: PublishPipelineArtifact@1',
      '        condition: succeededOrFailed()',
      '        inputs:',
      '          targetPath: postext-diff',
      '          artifact: page-changes',
    );
  }
  return `${lines.join('\n')}\n`;
}
