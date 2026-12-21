// English technical names and multilingual editorial data shared with the
// existing host. Print for review, never modify a fixture or source file.
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
const require = createRequire(new URL('../../packages/postext-cli/package.json', import.meta.url));
const {bundleBaseConfig} = await import(pathToFileURL(require.resolve('postext/bundle')).href);
const keys = ('en es fr de it el ru uk be bg sr mk kk ky tt ba tg mn pt ca nl zh-Hans zh-Hant ja ko ar ' +
  'sr-Latn af cs cy da et eu fi ga gl hr hu is la lt lv nb nn pl ro sk sl sv tr ' +
  'hi bn pa gu ta te kn ml th lo km my').split(' ').sort();
if (process.argv.includes('--supplement')) {
  const {defaultExampleResourceType,effectiveResourceTypes} = await import(pathToFileURL(require.resolve('postext')).href);
  const [unnumbered] = effectiveResourceTypes({resourceTypes:[]},[{typeId:'unnumbered'}]);
  const examples = keys.map(tag =>
    '  ' + JSON.stringify(tag.toLowerCase()) + ': ' + JSON.stringify(defaultExampleResourceType(tag)));
  console.log('{\n  "unnumbered": ' + JSON.stringify(unnumbered) + ',\n' + examples.join(',\n') + '\n}');
} else {
  const entries = keys.map(tag => {
    const {resourceTypes} = bundleBaseConfig(tag);
    return '  ' + JSON.stringify(tag.toLowerCase()) + ': ' + JSON.stringify(resourceTypes);
  });
  console.log('{\n  "colorPalette": ' + JSON.stringify(bundleBaseConfig().colorPalette) + ',\n' + entries.join(',\n') + '\n}');
}
