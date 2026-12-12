import { describe, expect, it } from 'vitest';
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
    expect(text).toContain('    - postext check book/ --strict --report-format gitlab --report-file gl-code-quality-report.json\n');
    expect(text).toContain('    reports:\n      codequality: gl-code-quality-report.json\n');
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

  it('says so when the book names no family', () => {
    expect(repositoryReadme({ ...base, name: 'X', fonts: [] })).toContain('names no typeface of its own');
  });
});
