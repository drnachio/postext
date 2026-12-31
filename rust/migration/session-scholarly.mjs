// Compare the plan, XML and both binary companions on every session host.
import assert from 'node:assert/strict';

export function scholarlyCases(cases, data) {
  data.plateBook = JSON.stringify({
    version: 2, configVersion: 29, id: 'proofs', name: 'Proofs',
    chapters: [{ file: 'p.md', title: 'Proofs' }],
    resources: [{
      id: 'chart', typeId: 'figure', kind: 'svg', altText: 'Catalogue',
      svg: { fileId: 'gallery:opaque' },
    }],
  });
  data.plateText = '# Proofs\n\n![Left strip](chart.svg)\n\n![Right strip](./chart.svg)\n';
  data.plateArt = '<svg xmlns="http://www.w3.org/2000/svg"><title>Sample</title></svg>';
  const names = ['jats', 'bits'].map(format => {
    const name = `markdown-figures-${format}`;
    cases[name] = [
      [{ op: 'file', name: 'preset.json' }, 'plateBook'],
      [{ op: 'file', name: 'p.md' }, 'plateText'],
      [{ op: 'open', kind: 'project' }],
      [{ op: 'scholarlyFigures' }],
      [{ op: 'scholarlyFigure', index: 0, format: 'svg' }, 'plateArt'],
      [{ op: 'scholarlyRecord', format, hostFigures: true }],
      [{ op: 'companions' }],
      [{ op: 'companion', index: 0 }],
      [{ op: 'companion', index: 1 }],
    ];
    return name;
  });
  return results => {
    for (const name of names) {
      const [, , , requests, , record, files, ...assets] = results[name];
      assert.deepEqual(requests, ['chart']);
      assert.deepEqual(record.assetIds, ['chart', 'chart']);
      assert.deepEqual([...record.xml.matchAll(/<alt-text>(.*?)<\/alt-text>/g)].map(m => m[1]),
        ['Left strip', 'Right strip']);
      assert.equal(files.length, 2);
      assert.notEqual(files[0].name, files[1].name);
      for (const [i, file] of files.entries()) {
        assert.ok(record.xml.includes(`xlink:href="${file.name}"`));
        assert.equal(Buffer.from(assets[i].base64, 'base64').toString(), data.plateArt);
      }
    }
  };
}
