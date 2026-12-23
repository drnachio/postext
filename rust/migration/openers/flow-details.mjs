// Separate from the original fifty packages. Numbers are supplied only
// through the source and user settings. Each level keeps its own scope.
export function details(add, pt) {
  function numbered(level, template = '{1}', separator = ' ') {
    level.numberingTemplate = template;
    level.numberSeparator = separator;
  }
  add('own-chapter', ({ mark }) => { mark.content = '{chapterNumber}'; });
  add('plain-ordinal', ({ mark }) => { mark.content = '{numberDecimal}'; });
  add('no-prefix', ({ mark }) => { mark.content = '{number}'; });
  add('prefix-numeral', ({ mark, level }) => { numbered(level); mark.content = '{number}'; });
  add('roman', ({ mark, level }) => { numbered(level); mark.content = '{numberRoman}'; });
  add('human-prefix', ({ title, level }) => {
    numbered(level, 'No. {1}.', ' — ');
    title.content = '{number} · {titleText}';
  });
  add('wrapped', ({ title, level }) => {
    numbered(level, '{1}.', ' · ');
    title.content = '[{number}] {titleText} / {chapterTitle}';
  });
  add('letters', ({ mark, level }) => {
    numbered(level, '{1}.');
    mark.content = '{numberAlpha} {numberRomanLower}';
  });
  add('own-prefix', ({ title }) => { title.content = '{chapterNumber}. {titleText}'; });
  add('mixed-prefix', ({ title, level }) => {
    numbered(level, '{1}', '—');
    title.content = '{chapterNumber}. {titleText}';
  });
  add('muted', ({ level }) => { numbered(level); });
  add('hidden-number', ({ level, attrs }) => { numbered(level); attrs('hidden="true"'); });
  add('ordinary', ({ level }) => { numbered(level, 'Chapter {1}', ' · '); delete level.advancedDesign; });
  add('ordinary-unlisted', ({ level, attrs }) => { delete level.advancedDesign; attrs('toc="false"'); });
  add('sublevel', ({ f, level, title }) => {
    numbered(level);
    title.content = '{number} {titleText}';
    f.config.headings.levels.push({ level: 2, numberingTemplate: '{1}.{2}.', numberSeparator: ' · ' });
  });
  add('next-chapter', ({ f, mark }) => {
    mark.content = '{chapterNumber}';
    f.markdown += '\n\n# Away {#west lead="Brazil" slug="sea"}\n\nTwo new lights.';
  });
  add('separator', ({ level, mark }) => { numbered(level, '第{1:一}章', '　'); mark.content = '{number}'; });
  add('blank-page', ({ mark }) => { mark.content = 'p.{pageNumber} / {totalPages}'; });
  add('column-title', ({ title, lead }) => {
    title.placement.offset.x = pt(124);
    lead.placement.offset = { x: pt(0), y: pt(0) };
    lead.placement.size.height = pt(60);
  });
  add('rtl-title', ({ f, title, lead }) => {
    f.config.direction = 'rtl';
    title.placement.offset.x = pt(124);
    lead.placement.offset = { x: pt(0), y: pt(0) };
  });
  add('mark-color', ({ mark }) => { mark.content = '―'; });
  add('attr-mark', ({ f }) => { f.markdown = f.markdown.replace('Cape Verde','***'); });
  add('attr-key', ({ lead }) => { lead.content = '{attr.slug}'; });
  add('same-words', ({ f, mark }) => {
    f.markdown = f.markdown.replace('lantern', 'Cape Verde');
    mark.content = '{attr.slug}';
  });
  add('attr-shadow', ({ lead, mark }) => {
    mark.content = lead.content;
    mark.placement.offset.y = pt(19);
    mark.placement.offset.x = pt(1);
  });
  add('triple', ({ lead, mark, list }) => {
    mark.content = lead.content;
    const clone = structuredClone(lead);
    clone.id = 'again';
    clone.placement.offset.y = pt(54);
    list.push(clone);
  });
  add('manual-twice', ({ f, mark }) => {
    f.markdown = f.markdown.replace('Cape Verde', 'Cape\\nVerde');
    mark.content = '{attr.lead}';
  });
  add('same-band', ({ title, mark }) => {
    title.placement.offset = { x: pt(120), y: pt(1) };
    mark.placement.offset.y = pt(0);
  });
  add('short-label', ({ picture }) => { picture.placement.size.height = pt(12); picture.fit = 'cover'; });
  add('decorative', ({ picture }) => { picture.decorative = true; });
  add('named-unlisted', ({ f, level, attrs }) => {
    f.config.headingStyles = [{ ...level, id: 'travel', numbered: false }];
    delete level.advancedDesign;
    attrs('style="travel" toc="false"');
  });
  add('named-prefix', ({ f, level, title, attrs }) => {
    numbered(level);
    title.content = '{number} {titleText}';
    f.config.headingStyles = [{ ...level, id: 'travel', numbered: true, numberingTemplate: 'Scene {1}' }];
    delete level.advancedDesign;
    attrs('style="travel"');
  });
}
