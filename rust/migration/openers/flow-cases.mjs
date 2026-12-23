// Real source-driven Word cases. The original host resolves the
// configuration directly. The Rust probe consumes the actual project and source
// before composition and receives no boxes, widths, maps or Word output.
import { readFileSync } from 'node:fs';
import { details } from './flow-details.mjs';

const read = file => readFileSync(new URL(file, import.meta.url));
const base = JSON.parse(read('./publication.json'));
const image = read('../../../packages/postext-idml/corpus/pictures/lamp.png');
const files = { 'lamp.png': image.toString('base64') };
const pt = value => ({ value, unit: 'pt' });

export const resources = id => id === 'lamp.png' ? new Uint8Array(image) : undefined;

export function cases(extended = false) {
  const cases = [];
  function add(id, customize = () => {}) {
    const f = structuredClone(base);
    const level = f.config.headings.levels[0];
    const list = level.advancedDesign.slot.elements;
    const [title, lead, mark, picture, rule] = list;
    const attrs = s => { f.markdown = f.markdown.replace('slug="lantern"', 'slug="lantern" ' + s); };
    customize({ f, level, title, lead, mark, picture, rule, list, attrs });
    cases.push({
      id, files, title: f.title, author: f.author, date: f.date, resources: f.resources,
      config: f.config, chapters: [{ id: 'body.md', title: '', markdown: f.markdown }],
    });
  }
  if (extended) {
    details(add, pt);
    return cases;
  }
  add('base');
  add('column', ({ level }) => { level.span = 'column'; });
  add('off', ({ level }) => { level.advancedDesign.enabled = false; });
  add('hidden', ({ attrs }) => attrs('hidden="true"'));
  add('unlisted', ({ attrs }) => attrs('toc="false"'));
  add('prefix', ({ title }) => { title.content = 'Landfall · {titleText} · I'; });
  add('chapter', ({ title }) => { title.content = '{chapterTitle}'; });
  add('cover', ({ title }) => { title.content = '{title}'; });
  add('without-title', ({ list }) => { list.shift(); });
  add('byline', ({ f, mark }) => {
    f.markdown = f.markdown.replace('author: A. Green','author: Lee Page');
    mark.content = '{author}';
  });
  add('manual', ({ f }) => { f.markdown = f.markdown.replace('Cape Verde','Cape\\nVerde'); });
  add('twice', ({ f }) => { f.markdown = f.markdown.replace('Cape Verde','Cape\\n\\nVerde'); });
  add('emoji', ({ f }) => { f.markdown = f.markdown.replace('Cape Verde','🌊 Cafe\u0301 Verde'); });
  add('styled', ({ f }) => { f.markdown = f.markdown.replace('First light {', 'First *light* {'); });
  add('mixed', ({ lead }) => { lead.content = 'Near {attr.lead}'; });
  add('missing', ({ lead }) => { lead.content = '{attr.absent}'; });
  add('duplicate', ({ mark }) => { mark.content = '{attr.lead}'; });
  add('shadow', ({ lead, mark }) => {
    mark.content = lead.content;
    mark.placement.offset.y = pt(18.5);
  });
  add('kicker', ({ lead, title }) => {
    lead.placement.offset.y = pt(0);
    title.placement.offset.y = pt(18);
  });
  add('reordered', ({ list }) => { list.reverse(); });
  add('named', ({ f, attrs, level }) => {
    f.config.headingStyles = [{ ...level, id: 'voyage' }];
    delete level.advancedDesign;
    attrs('style="voyage"');
  });
  add('portrait', ({ attrs, picture }) => {
    attrs('photo="lamp"');
    picture.resourceId = '{attr.photo}';
  });
  add('color', ({ lead, title }) => {
    lead.color = { hex: '#334455' };
    lead.italic = true;
    title.fontWeight = 700;
    title.fontSize = pt(16);
    title.color = { hex: '#CC7744' };
    title.align = 'center';
  });
  add('alternate', ({ mark, lead }) => { mark.parity = 'even'; lead.parity = 'odd'; });
  add('second', ({ f }) => {
    f.markdown += '\n\n# Away {#west lead="Brazil" slug="sea"}\n\nTwo new lights.';
  });
  return cases;
}
