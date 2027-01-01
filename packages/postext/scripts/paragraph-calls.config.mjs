// Capture the inputs of the checkout tests for replay through the public
// API of two separately installed packages. Keep the tests' own assertions.
import { defineConfig } from 'vitest/config';

const groups = {
  'cjk': [
    'composer', 'composerEdges', 'dashRule', 'designNumberSeams',
    'fuzz', 'headingNumberMark', 'japaneseDash', 'japaneseSpacing',
    'keepAllLatinQuotation', 'kinsokuJa', 'latinFastPath', 'punctuation',
    'runt', 'sharedMarks',
  ],
  'editing': [
    'openingSpaces',
  ],
  'hyphenation': [
    'catalanHyphenation', 'compoundBreaks', 'hyphenAcrossColumns', 'hyphenationRules',
    'passageLanguage', 'raggedHyphenation', 'softHyphenEdges', 'wordBreaks',
  ],
  'measure': [
    'breakOpportunities', 'dashBreaks', 'gradedRunt', 'ideographicEnd',
    'justifyTracking', 'lineEndPieces', 'measureCache', 'measureCacheKeepBreaks',
    'noBreakSpaces', 'numbersWhole', 'overStretch', 'plainGeminateHead',
    'plainWordsWhole', 'punctuationGlue', 'runtFixStretchLimit', 'runtLastLine',
    'segmentWidthsOnly', 'spaceLimitRatio', 'tableCellNoBreakSpaces', 'textWrapMeasure',
    'tracking', 'urlBreaks', 'wordCacheOrder',
  ],
  'paint': [
    'scriptContext',
  ],
  'parse': [
    'scripts',
  ],
  'pipeline/text': [
    'chips', 'hardBreaks', 'justifiedHardBreaks', 'raggedOptimal',
    'scriptStacking', 'tabStops', 'textFaces',
  ],
  'rtl': [
    'arabicLeadingNumbers', 'arabicWords', 'kashida', 'rtlLines',
  ],
  'vertical': [
    'compositionPaint', 'measurePaint',
  ],
};

export default defineConfig({
  plugins: [{
    name: 'capture-paragraph-calls',
    enforce: 'pre',
    transform(code, id) {
      const operation = id.endsWith('/src/measure/plain.ts') ? 'measureBlock'
        : id.endsWith('/src/measure/rich/measure.ts') ? 'measureRichBlock' : undefined;
      if (!operation) return;
      const signature = '): MeasuredBlock {';
      const start = code.indexOf('export function ' + operation + '(');
      const end = code.indexOf(signature, start);
      if (start < 0 || end < 0) throw Error('Could not instrument ' + operation);
      const at = end + signature.length;
      const capture = '\n  globalThis.captureParagraphCall("' + operation + '", arguments);\n';
      return code.slice(0, at) + capture + code.slice(at);
    },
  }],
  test: {
    environment: 'node',
    include: Object.entries(groups).flatMap(([folder, names]) =>
      names.map(name => 'src/__tests__/' + folder + '/' + name + '.test.ts')),
    setupFiles: ['src/__tests__/freezeMeasured.ts', 'scripts/paragraph-calls.mjs'],
    testTimeout: 60_000,
  },
});
