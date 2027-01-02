// Run the actual standalone reader in a browser with no network. Only
// pictures should change when a different edition refers to a shared asset.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {onPage} from './session-browser.mjs';

const script = new URL('../crates/engine/src/publication/reader/versions.js', import.meta.url);
const shared = 'data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///ywAAAAAAQABAAACAUwAOw==#pt-asset-0';
const own = 'data:image/svg+xml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciLz4=';

await onPage(async page => {
  await page.setContent(`<div id="pt-versions" hidden>
      <select id="pt-version"><option>first</option><option>constructor</option></select>
      <span id="pt-version-status"></span></div>
    <main class="postext-book"><img src="${shared}"></main>
    <template data-pt-version="constructor">
      <img src="pt-asset:0" alt="pt-asset:0">
      <svg><image href="pt-asset:1"/><image xlink:href="pt-asset:0"/></svg>
      <video poster="pt-asset:1"></video>
      <p>pt-asset:0 &lt;mark&gt;</p><a href="pt-asset:1">Link</a>
      <img src="pt-asset:2"><img src="pt-asset:10"><img src="pt-asset:0-other">
    </template>
    <script type="application/json" id="pt-versions-data">${JSON.stringify({
      initial:'first', param:'edition', words:{showing:'Edition {version}'},
      versions:['first','constructor'].map(name=>({name,label:name,pages:[]})),
      assets:{1:own,2:'data:text/plain;base64,QQ=='},
    })}</script>`);
  await page.addScriptTag({content:readFileSync(script,'utf8')});
  const seen = await page.evaluate(() => {
    const main = document.querySelector('main');
    const change = name => {
      const select = document.getElementById('pt-version');
      select.value = name;
      select.dispatchEvent(new Event('change'));
    };
    const first = main.firstElementChild;
    change('constructor');
    const second = main.firstElementChild;
    change('first');
    const restored = main.firstElementChild === first;
    change('constructor');
    return {
      restored, reused:main.firstElementChild === second,
      images:[...main.querySelectorAll('img')].map(img=>img.getAttribute('src')),
      svg:[...main.querySelectorAll('image')].map(img=>img.getAttribute('href') ?? img.getAttribute('xlink:href')),
      poster:main.querySelector('video').getAttribute('poster'),
      text:main.querySelector('p').textContent, alt:second.alt, link:main.querySelector('a').getAttribute('href'),
      original:document.querySelector('template').content.querySelector('img').getAttribute('src'),
      label:document.getElementById('pt-version-status').textContent,
    };
  });
  assert.deepEqual(seen, {
    restored:true, reused:true, images:[shared,'pt-asset:2','pt-asset:10','pt-asset:0-other'],
    svg:[own,shared], poster:own, text:'pt-asset:0 <mark>', alt:'pt-asset:0',
    link:'pt-asset:1', original:'pt-asset:0', label:'Edition constructor',
  });
});
