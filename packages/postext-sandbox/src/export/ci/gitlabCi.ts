// The GitLab CI file of a book (#1963, #2000): the check with its code
// quality and JUnit reports, the build, Pages or a release, and on merge
// requests the pages changed, posted as a note. Pure.

import { ciBuildArgs, ciBuildOutputs, type CiWorkflowOptions } from './ciWorkflow.js';
import { flowList, installLines, listText, outputName, pageChangeLines, shellSafe, yamlScalar } from './ciShared.js';

export function gitlabCi(o: CiWorkflowOptions): string {
  const book = o.book ?? 'book/';
  const outputs = ciBuildOutputs(o);
  const multi = o.locales.length > 1;
  const single = o.locales.length === 1 ? o.locales[0] : undefined;
  const locale = multi ? ' --locale "$LOCALE"' : single ? ` --locale ${shellSafe(single)}` : '';
  const tag = multi ? '-$LOCALE' : '';
  const matrix = multi ? ['  parallel:', '    matrix:', `      - LOCALE: ${flowList(o.locales)}`] : [];
  const names = listText(outputs.map(outputName));
  const item = (command: string) => `    - ${yamlScalar(command)}`;
  // With previews the merge request pipeline runs the check and the build
  // too (its reports are the ones the merge request shows), and a branch
  // with an open merge request runs no second pipeline.
  const rules = o.previews
    ? [
      '  rules:',
      '    - if: $CI_PIPELINE_SOURCE == "merge_request_event"',
      '    - if: $CI_COMMIT_BRANCH && $CI_OPEN_MERGE_REQUESTS',
      '      when: never',
      '    - if: $CI_COMMIT_BRANCH || $CI_COMMIT_TAG',
    ]
    : [];
  const lines: string[] = [
    `# The book's checks and builds, written by the Postext Sandbox ${o.version}.`,
    `# It goes at the root of the repository as .gitlab-ci.yml. Each push checks the Markdown in ${book}`,
    `# (findings in the merge request's code quality report and the Tests tab)${outputs.length > 0 ? ` and builds ${names}` : ''}.`,
    ...(o.previews
      ? [
        '# Merge requests get a note with the pages they change, before and after: it needs a project',
        '# access token (role Reporter, scope api) in a masked CI/CD variable POSTEXT_GITLAB_TOKEN,',
        '# since CI_JOB_TOKEN cannot write notes. The images stay in the job\'s artifacts.',
      ]
      : []),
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
    ...rules,
    '  script:',
    item(`postext check ${book}${o.strict ? ' --strict' : ''}${locale} --report-format gitlab,junit --report-file gl-code-quality-report.json,postext-junit.xml`),
    '  artifacts:',
    '    when: always',
    '    reports:',
    '      codequality: gl-code-quality-report.json',
    '      junit: postext-junit.xml',
  ];

  if (o.previews) {
    // The postext image has no git: this job installs the same release in
    // an image that has it.
    lines.push(
      '',
      'page-changes:',
      '  stage: check',
      '  image: buildpack-deps:bookworm-scm',
      '  variables:',
      '    POSTEXT_CACHE_DIR: $CI_PROJECT_DIR/.postext-cache',
      '  cache:',
      `    key: ${yamlScalar(`postext-${o.version}`)}`,
      '    paths:',
      '      - .postext-cache/',
      '  rules:',
      '    - if: $CI_PIPELINE_SOURCE == "merge_request_event"',
      '  script:',
      '    - BIN="$CI_PROJECT_DIR/.postext-cache/bin"',
      '    - |',
      ...installLines(o.version).map((l) => `      ${l}`),
      '    - export PATH="$BIN:$PATH"',
      ...pageChangeLines({
        book,
        locale: o.locales[0],
        fetch: '"$CI_MERGE_REQUEST_DIFF_BASE_SHA"',
        host: 'gitlab',
        imageUrl: '$CI_JOB_URL/artifacts/raw/postext-diff/pages',
        artifactsUrl: '$CI_JOB_URL/artifacts/browse/postext-diff/pages',
      }).map(item),
      '  artifacts:',
      '    when: always',
      '    expose_as: Page changes',
      '    paths:',
      '      - postext-diff/',
      '    expire_in: 30 days',
    );
  }

  if (outputs.length > 0) {
    lines.push(
      '',
      'build:',
      '  stage: build',
      ...matrix,
      ...rules,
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

