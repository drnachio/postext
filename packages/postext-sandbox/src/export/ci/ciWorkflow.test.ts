import { describe, expect, it } from 'vitest';
// @ts-expect-error Vite's `?raw` import, with no types
import GITLAB_TEMPLATE from '../../../../../ci/gitlab/postext.gitlab-ci.yml?raw';
// @ts-expect-error -- a Node built-in: the package compiles without @types/node.
import * as nodeModule from 'node:module';
import { unzipSync, strFromU8, strToU8 } from 'fflate';
import { ciBuildOutputs, ciWorkflow, yamlScalar, type CiWorkflowOptions } from './ciWorkflow.js';
import { repositoryReadme } from './repositoryReadme.js';
import { repositoryStarter, starterFonts } from './repositoryStarter.js';

const base: CiWorkflowOptions = {
  system: 'github',
  version: '1.124.0',
  outputs: ['pdf'],
  locales: [],
  previews: true,
  publish: 'none',
  strict: false,
};

/** The `with:` block of the step named `name`, as key → raw value. */
function stepInputs(text: string, name: string): Record<string, string> {
  const lines = text.split('\n');
  const at = lines.findIndex((l) => l.trim() === `- name: ${name}`);
  expect(at, `step ${name}`).toBeGreaterThan(-1);
  const out: Record<string, string> = {};
  for (const line of lines.slice(at + 3)) {
    const m = /^ {10}([\w-]+): (.*)$/.exec(line);
    if (!m) break;
    out[m[1]!] = m[2]!;
  }
  return out;
}

/** Indentation: two spaces a level, no tabs, no trailing spaces. */
function wellIndented(text: string): void {
  for (const line of text.split('\n')) {
    expect(line).not.toMatch(/\t|\s$/);
    expect((/^ */.exec(line)![0].length) % 2).toBe(0);
  }
}

/** The YAML parser Vite carries (`yaml`), reached through vitest: the
 *  Sandbox has no YAML dependency of its own. */
const { createRequire } = nodeModule as { createRequire(from: string): { (id: string): unknown; resolve(id: string): string } };
const require_ = createRequire(import.meta.url);
const YAML = createRequire(createRequire(require_.resolve('vitest/package.json')).resolve('vite'))('yaml') as {
  parseDocument(text: string): { errors: unknown[]; warnings: unknown[]; toJS(): unknown };
};

/** The file read back as YAML, with no error or warning. */
function parsed(text: string): Record<string, any> { // eslint-disable-line @typescript-eslint/no-explicit-any
  const doc = YAML.parseDocument(text);
  expect(doc.errors).toEqual([]);
  expect(doc.warnings).toEqual([]);
  return doc.toJS() as Record<string, any>; // eslint-disable-line @typescript-eslint/no-explicit-any
}

/** The keywords a GitLab CI job may use (the CI/CD YAML reference). */
const GITLAB_JOB_KEYS = new Set([
  'after_script', 'allow_failure', 'artifacts', 'before_script', 'cache', 'coverage', 'dast_configuration', 'dependencies',
  'environment', 'extends', 'hooks', 'identity', 'id_tokens', 'image', 'inherit', 'interruptible', 'needs', 'pages', 'parallel',
  'release', 'resource_group', 'retry', 'rules', 'run', 'script', 'secrets', 'services', 'stage', 'tags', 'timeout', 'trigger',
  'variables', 'when', 'manual_confirmation',
]);
const GITLAB_GLOBAL_KEYS = new Set(['default', 'include', 'stages', 'variables', 'workflow', 'image', 'services', 'cache', 'before_script', 'after_script']);
const GITLAB_ARTIFACT_KEYS = new Set(['paths', 'exclude', 'expire_in', 'expose_as', 'name', 'public', 'access', 'reports', 'untracked', 'when']);

/** Every job of a GitLab CI file uses known keywords and runs a script. */
function gitlabShaped(doc: Record<string, any>): string[] { // eslint-disable-line @typescript-eslint/no-explicit-any
  const jobs = Object.keys(doc).filter((k) => !GITLAB_GLOBAL_KEYS.has(k));
  for (const name of jobs) {
    const job = doc[name];
    for (const key of Object.keys(job)) expect(GITLAB_JOB_KEYS, `${name}.${key}`).toContain(key);
    if (!name.startsWith('.')) expect(job.script ?? doc[job.extends]?.script, `${name}.script`).toBeTruthy();
    for (const key of Object.keys(job.artifacts ?? {})) expect(GITLAB_ARTIFACT_KEYS, `${name}.artifacts.${key}`).toContain(key);
    if (job.artifacts?.expose_as) for (const p of job.artifacts.paths) expect(p).not.toContain('$');
  }
  return jobs;
}

describe('yamlScalar', () => {
  it('quotes what YAML would read as something else', () => {
    expect(yamlScalar('1.124.0')).toBe("'1.124.0'");
    expect(yamlScalar('true')).toBe("'true'");
    expect(yamlScalar('no')).toBe("'no'");
    expect(yamlScalar("it's: x")).toBe("'it''s: x'");
    expect(yamlScalar('')).toBe("''");
    expect(yamlScalar('*.pdf')).toBe("'*.pdf'");
  });
  it('keeps plain text and expressions plain', () => {
    expect(yamlScalar('book/')).toBe('book/');
    expect(yamlScalar('--strict')).toBe('--strict');
    expect(yamlScalar('--pdf out/book-${{ matrix.locale }}.pdf')).toBe('--pdf out/book-${{ matrix.locale }}.pdf');
    expect(yamlScalar('a,b', true)).toBe("'a,b'");
  });
});

describe('ciWorkflow, GitHub', () => {
  it('writes one job that checks and builds by default', () => {
    const { path, text } = ciWorkflow(base);
    expect(path).toBe('.github/workflows/postext.yml');
    wellIndented(text);
    expect(text).toContain('name: Book\n');
    expect(text).toContain('on:\n  push:\n    branches: [main]\n  pull_request:\n');
    expect(text).toContain('permissions:\n  contents: read\n  pull-requests: write\n');
    expect(text).toContain('jobs:\n  book:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: actions/checkout@v4\n');
    expect(text).not.toContain('tags:');
    expect(text.match(/uses: drnachio\/postext@v1\.124\.0/g)).toHaveLength(2);
    // The action runs the release it is named by: no version input to fall behind Dependabot.
    expect(stepInputs(text, 'Check')).toEqual({ book: 'book/', command: 'check', previews: 'changed', 'artifact-name': 'check' });
    expect(stepInputs(text, 'Build')).toEqual({
      book: 'book/',
      command: 'build',
      args: '--pdf out/book.pdf',
      previews: 'none',
      comment: "'false'",
      'artifact-name': 'outputs',
    });
  });

  it('leaves the comment permission out without previews, and checks strictly when asked', () => {
    const { text } = ciWorkflow({ ...base, previews: false, strict: true, outputs: ['pdf', 'epub', 'html', 'images'] });
    expect(text).not.toContain('pull-requests');
    expect(stepInputs(text, 'Check')).toMatchObject({ args: '--strict', previews: 'none' });
    expect(stepInputs(text, 'Build').args).toBe('--pdf out/book.pdf --epub out/book.epub --html out/html/ --images out/pages/');
  });

  it('builds each edition in a job of its own', () => {
    const { text } = ciWorkflow({ ...base, locales: ['es', 'en'], outputs: ['epub', 'pdf'] });
    wellIndented(text);
    expect(text).toContain('  check:\n');
    expect(stepInputs(text, 'Check').locales).toBe('es,en');
    expect(text).toContain('  build:\n    needs: check\n');
    expect(text).toContain('      matrix:\n        locale: [es, en]\n');
    const build = stepInputs(text, 'Build (${{ matrix.locale }})');
    expect(build).toMatchObject({
      args: '--pdf out/book-${{ matrix.locale }}.pdf --epub out/book-${{ matrix.locale }}.epub',
      locales: '${{ matrix.locale }}',
      'artifact-name': 'outputs-${{ matrix.locale }}',
    });
  });

  it('quotes an edition YAML would read as a boolean', () => {
    const { text } = ciWorkflow({ ...base, locales: ['nb', 'no'] });
    expect(text).toContain("locale: [nb, 'no']");
  });

  it('publishes the HTML edition on Pages from pushes to main', () => {
    const { text } = ciWorkflow({ ...base, publish: 'pages' });
    expect(text).toContain("  pages:\n    needs: book\n    if: github.event_name == 'push' && github.ref == 'refs/heads/main'\n");
    expect(text).toContain('      pages: write\n      id-token: write\n');
    expect(stepInputs(text, 'HTML edition')).toMatchObject({ command: 'html', args: '-o site/', upload: "'false'" });
    expect(text).toContain('      - uses: actions/upload-pages-artifact@v3\n        with:\n          path: site/\n');
    expect(text).toContain('        uses: actions/deploy-pages@v4\n');
  });

  it('publishes every edition under its language, with an index', () => {
    const { text } = ciWorkflow({ ...base, publish: 'pages', locales: ['es', 'en'] });
    expect(text).toContain('    needs: build\n');
    expect(stepInputs(text, 'HTML edition (es)')).toMatchObject({ args: '-o site/es/', locales: 'es' });
    expect(stepInputs(text, 'HTML edition (en)')).toMatchObject({ args: '-o site/en/', locales: 'en' });
    expect(text).toContain('url=es/');
  });

  it('attaches the PDF and EPUB to the release of a v* tag', () => {
    const { text } = ciWorkflow({ ...base, publish: 'release', outputs: ['pdf', 'epub', 'html'] });
    expect(text).toContain("    branches: [main]\n    tags: [v*]\n");
    expect(text).toContain("  release:\n    needs: book\n    if: startsWith(github.ref, 'refs/tags/v')\n");
    expect(text).toContain('      contents: write\n');
    expect(text).toContain("pattern: outputs*");
    expect(text).toContain('gh release create "$GITHUB_REF_NAME"');
    expect(text).toContain('gh release upload "$GITHUB_REF_NAME" dist/*.pdf dist/*.epub --repo "$GITHUB_REPOSITORY" --clobber');
  });

  it('names the moving major tag when asked', () => {
    const pinned = ciWorkflow(base).text;
    expect(pinned).toContain('# Pinned to postext 1.124.0');
    const { text } = ciWorkflow({ ...base, actionRef: 'major' });
    wellIndented(text);
    expect(text.match(/uses: drnachio\/postext@v1\n/g)).toHaveLength(2);
    expect(text).not.toContain('@v1.124.0\n');
    expect(text).toContain('pin @v1.124.0 to repeat a build exactly');
    expect(stepInputs(text, 'Check')).toEqual({ book: 'book/', command: 'check', previews: 'changed', 'artifact-name': 'check' });
  });

  it('builds a PDF for a release that would attach nothing', () => {
    expect(ciBuildOutputs({ outputs: ['html'], publish: 'release' })).toEqual(['pdf', 'html']);
    expect(ciBuildOutputs({ outputs: ['html'], publish: 'pages' })).toEqual(['html']);
  });
});

describe('ciWorkflow, GitLab', () => {
  it('runs the postext image with a code quality report', () => {
    const { path, text } = ciWorkflow({ ...base, system: 'gitlab', strict: true, outputs: ['pdf', 'epub'] });
    expect(path).toBe('.gitlab-ci.yml');
    wellIndented(text);
    expect(text).toContain("image:\n  name: ghcr.io/drnachio/postext:1.124.0-fonts\n  entrypoint: ['']\n");
    expect(text).toContain('stages: [check, build]\n');
    expect(text).toContain('    - postext check book/ --strict --report-format gitlab,junit --report-file gl-code-quality-report.json,postext-junit.xml\n');
    expect(text).toContain('    reports:\n      codequality: gl-code-quality-report.json\n      junit: postext-junit.xml\n');
    expect(text).toContain('    - postext build book/ --pdf out/book.pdf --epub out/book.epub\n');
    expect(text).not.toContain('pull-requests');
  });

  it('builds the editions in a parallel matrix', () => {
    const { text } = ciWorkflow({ ...base, system: 'gitlab', locales: ['es', 'en'] });
    expect(text).toContain('  parallel:\n    matrix:\n      - LOCALE: [es, en]\n');
    expect(text).toContain('    - postext build book/ --locale "$LOCALE" --pdf "out/book-$LOCALE.pdf"\n');
  });

  it('publishes Pages from the default branch', () => {
    const { text } = ciWorkflow({ ...base, system: 'gitlab', publish: 'pages' });
    expect(text).toContain('stages: [check, build, deploy]\n');
    expect(text).toContain('pages:\n  stage: deploy\n  script:\n    - postext html book/ -o public/\n');
    expect(text).toContain('    - if: $CI_COMMIT_BRANCH == $CI_DEFAULT_BRANCH\n');
  });

  it('links the files of each edition from the release of a v* tag', () => {
    const { text } = ciWorkflow({ ...base, system: 'gitlab', publish: 'release', locales: ['es', 'en'], outputs: ['pdf'] });
    expect(text).toContain('    - if: $CI_COMMIT_TAG =~ /^v/\n');
    expect(text).toContain('        - name: book-es.pdf\n          url: $CI_PROJECT_URL/-/jobs/$CI_JOB_ID/artifacts/raw/out/book-es.pdf\n');
    expect(text).toContain('        - name: book-en.pdf\n');
  });
});

describe('ciWorkflow, GitLab merge request notes (#2000)', () => {
  it('posts the page changes from an image with git, linking the artifacts', () => {
    const { text } = ciWorkflow({ ...base, system: 'gitlab', locales: ['es', 'en'] });
    wellIndented(text);
    const doc = parsed(text);
    expect(gitlabShaped(doc)).toEqual(['check', 'page-changes', 'build']);
    const job = doc['page-changes'];
    expect(job.image).toBe('buildpack-deps:bookworm-scm');
    expect(job.rules).toEqual([{ if: '$CI_PIPELINE_SOURCE == "merge_request_event"' }]);
    expect(job.parallel).toBeUndefined();
    expect(job.artifacts).toMatchObject({ when: 'always', expose_as: 'Page changes', paths: ['postext-diff/'] });
    const script = (job.script as string[]).join('\n');
    expect(script).toContain('releases/download/v1.124.0');
    expect(script).toContain('sha256sum -c -');
    expect(script).toContain('git fetch --no-tags --depth=1 origin "$CI_MERGE_REQUEST_DIFF_BASE_SHA"');
    expect(script).toContain('--locale es --images postext-diff/pages');
    expect(script).toContain('--image-url "$CI_JOB_URL/artifacts/raw/postext-diff/pages"');
    expect(script).toContain('--comment gitlab');
    // The merge request pipeline runs the check, so its widget has the report.
    expect(doc.check.rules[0]).toEqual({ if: '$CI_PIPELINE_SOURCE == "merge_request_event"' });
    expect(doc.check.rules[1]).toEqual({ if: '$CI_COMMIT_BRANCH && $CI_OPEN_MERGE_REQUESTS', when: 'never' });
    expect(text).toContain('POSTEXT_GITLAB_TOKEN');
  });

  it('writes no merge request job or rules without previews', () => {
    const doc = parsed(ciWorkflow({ ...base, system: 'gitlab', previews: false, publish: 'release' }).text);
    expect(gitlabShaped(doc)).toEqual(['check', 'build', 'release']);
    expect(doc.check.rules).toBeUndefined();
  });

  it('keeps the reusable template in ci/gitlab well formed', () => {
    const text = GITLAB_TEMPLATE as string;
    wellIndented(text);
    const doc = parsed(text);
    expect(gitlabShaped(doc)).toEqual(['.postext', 'postext-check', 'postext-page-changes']);
    expect(doc['postext-check'].artifacts.reports).toEqual({ codequality: 'gl-code-quality-report.json', junit: 'postext-junit.xml' });
    expect(doc['postext-page-changes'].extends).toBe('.postext');
    const install = (doc['.postext'].before_script as string[]).join('\n');
    expect(install).toContain('sha256sum -c -');
    expect(install).toContain('releases/latest/download');
    const script = (doc['postext-page-changes'].script as string[]).join('\n');
    expect(script).toContain('"$CI_MERGE_REQUEST_DIFF_BASE_SHA"');
    expect(script).toContain('--comment gitlab');
    expect(Object.keys(doc.variables)).toEqual(['POSTEXT_VERSION', 'POSTEXT_BOOK', 'POSTEXT_LOCALE', 'POSTEXT_CHECK_ARGS', 'POSTEXT_DIFF_ARGS']);
  });
});

describe('ciWorkflow, Bitbucket Pipelines', () => {
  it('checks with a JUnit report in test-results and builds, one step per edition', () => {
    const { path, text } = ciWorkflow({ ...base, system: 'bitbucket', locales: ['es', 'en'], outputs: ['pdf'], publish: 'pages' });
    expect(path).toBe('bitbucket-pipelines.yml');
    wellIndented(text);
    const doc = parsed(text);
    expect(Object.keys(doc)).toEqual(['image', 'definitions', 'pipelines']);
    expect(doc.definitions.caches).toEqual({ postext: '.postext-cache' });
    const steps = doc.pipelines.default[0].parallel.steps.map((s: { step: unknown }) => s.step);
    expect(steps.map((s: { name: string }) => s.name)).toEqual(['Book (es)', 'Book (en)']);
    const script = steps[0].script.join('\n');
    expect(script).toContain('--report-format junit --report-file test-results/postext-es.xml');
    expect(script).toContain('postext build book/ --locale es --pdf out/book-es.pdf');
    expect(steps[0].artifacts).toEqual(['out/**']);
    // Bitbucket has no Pages: nothing is published.
    expect(text).not.toContain('html');
  });

  it('compares the pages on pull requests against the destination branch', () => {
    const doc = parsed(ciWorkflow({ ...base, system: 'bitbucket' }).text);
    const step = doc.pipelines['pull-requests']['**'][0].step;
    expect(step.name).toBe('Page changes');
    const script = step.script.join('\n');
    expect(script).toContain('origin "$BITBUCKET_PR_DESTINATION_BRANCH"');
    expect(script).toContain('--comment bitbucket');
    expect(script).not.toContain('--image-url');
    expect(step.artifacts).toEqual(['postext-diff/**']);
    expect(doc.pipelines.default[0].step.name).toBe('Book');
  });

  it('runs no pull request pipeline without previews', () => {
    expect(parsed(ciWorkflow({ ...base, system: 'bitbucket', previews: false }).text).pipelines['pull-requests']).toBeUndefined();
  });
});

describe('ciWorkflow, Azure Pipelines', () => {
  it('publishes the JUnit report and the outputs, editions in a matrix', () => {
    const { path, text } = ciWorkflow({ ...base, system: 'azure', locales: ['es', 'pt-BR'], outputs: ['pdf', 'epub'] });
    expect(path).toBe('azure-pipelines.yml');
    wellIndented(text);
    const doc = parsed(text);
    expect(doc.trigger).toEqual({ branches: { include: ['main'] } });
    const [book, changes] = doc.jobs;
    expect(book.strategy.matrix).toEqual({ es: { LOCALE: 'es' }, pt_BR: { LOCALE: 'pt-BR' } });
    const tasks = book.steps.map((s: { task?: string; displayName?: string }) => s.task ?? s.displayName);
    expect(tasks).toEqual(['Cache@2', 'Install postext 1.124.0', 'Check', 'PublishTestResults@2', 'Build', 'PublishPipelineArtifact@1']);
    expect(book.steps[3].inputs).toMatchObject({ testResultsFormat: 'JUnit', testResultsFiles: 'postext-junit.xml' });
    expect(book.steps[3].condition).toBe('succeededOrFailed()');
    expect(book.steps[1].bash).toContain('##vso[task.prependpath]$BIN');
    expect(changes.job).toBe('page_changes');
    expect(changes.condition).toBe("eq(variables['Build.Reason'], 'PullRequest')");
    const compare = changes.steps.find((s: { displayName?: string }) => s.displayName === 'Compare the pages');
    expect(compare.env).toEqual({ SYSTEM_ACCESSTOKEN: '$(System.AccessToken)' });
    expect(compare.bash).toContain('origin "$SYSTEM_PULLREQUEST_TARGETBRANCH"');
    expect(compare.bash).toContain('--comment azure');
    expect(changes.steps[0]).toEqual({ checkout: 'self', persistCredentials: true });
  });

  it('writes one job without previews', () => {
    expect(parsed(ciWorkflow({ ...base, system: 'azure', previews: false }).text).jobs).toHaveLength(1);
  });
});

describe('repository starter', () => {
  const manifest = {
    config: { bodyText: { fontFamily: 'Lora' }, headings: { fontFamily: 'House Sans' } },
    fonts: [{ name: 'House Sans', variants: [] }],
  } as Parameters<typeof starterFonts>[0];
  const files = { 'preset.json': strToU8('{}'), 'chapters/01.md': strToU8('# One'), 'fonts/house.ttf': new Uint8Array([1]) };

  it('names where each family comes from', () => {
    const fonts = starterFonts(manifest, files);
    expect(fonts).toContainEqual({ family: 'Lora', source: 'google' });
    expect(fonts).toContainEqual({ family: 'House Sans', source: 'bundled' });
  });

  it('holds the book in book/, the workflow and a README', () => {
    const zip = unzipSync(repositoryStarter({ files, manifest, name: 'Field notes', options: { ...base, locales: ['es', 'en'] } }));
    expect(Object.keys(zip).sort()).toEqual(['.github/workflows/postext.yml', '.gitignore', 'README.md', 'book/chapters/01.md', 'book/fonts/house.ttf', 'book/preset.json']);
    const readme = strFromU8(zip['README.md']!);
    expect(readme).toContain('# Field notes');
    expect(readme).toContain('npx postext-cli@1.124.0 build book/ --locale es --pdf out/book-es.pdf');
    expect(readme).toContain('docker run --rm -v "$PWD:/work" ghcr.io/drnachio/postext:1.124.0 check book/ --locale es');
    expect(readme).toContain('| House Sans | In the book (`book/fonts/`) |');
    expect(readme).toContain('| Lora | Google Fonts');
  });

  it('says where the comment token goes', () => {
    expect(repositoryReadme({ ...base, system: 'gitlab', name: 'X', fonts: [] })).toContain('`POSTEXT_GITLAB_TOKEN`');
    expect(repositoryReadme({ ...base, system: 'azure', name: 'X', fonts: [] })).toContain('Contribute to pull requests');
    expect(repositoryReadme({ ...base, name: 'X', fonts: [] })).not.toContain('token');
  });

  it('says so when the book names no family', () => {
    expect(repositoryReadme({ ...base, name: 'X', fonts: [] })).toContain('names no typeface of its own');
  });
});
