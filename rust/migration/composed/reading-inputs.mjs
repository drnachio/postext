// A single repository font covers the bases and their readings. The
// embedded fixture uses the same family as the larger registration test.
export const jpFace='packages/postext-pdf/src/__tests__/fixtures/cjk/noto-serif-jp-vertical.ttf';
export function readingInputs(fixture) {
  const book=JSON.parse(fixture('rust/migration/reading-book.json'));
  const all=[];
  for(const [suffix,writingMode] of [['h','horizontal-tb'],['v','vertical-rl']]){
    function add(name,markdown,settings={},change={}){
      const config=structuredClone(book.config);
      config.layout.writingMode=writingMode;
      Object.assign(config.cjk.ruby,settings);
      if(change.margin!==undefined){
        const edge=suffix==='h'?'right':'bottom';
        config.page.margins[edge].value=change.margin;
      }
      all.push({key:name+'-'+suffix,markdown,config});
    }
    const group='私の:ruby[先生]{rt="せんせい" group}の本。';
    const long='「{本|ほんとう}」と書いた。';
    add('book',book.markdown);
    add('plain','私の先生は本を見た。');
    add('paired','私の{先生|せん|せい}の本。');
    add('group',group);
    add('under',group,{position:'under'});
    add('long',long);
    add('narrow',long,{overhang:'none'},{margin:166});
    add('adjacent','{先生|せん|せい}{本|ほん}を見た。');
    add('two-links','[{本|ほん}](https://one.example/)と[:ruby[先生]{rt="せんせい" group}](https://two.example/)。');
    add('full','{本|ほんゃ}を見た。',{smallKana:'full'});
    add('short','私の{先生|し}の本。',{align:'start'});
    add('size',group,{fontSize:{value:0.65,unit:'em'}});
    add('jis','明日{本|ほ}を見た。',{align:'jis'});
    add('mixed',':ruby[先生]{rt="せんせい" group}と:tcy[12]の{本|ほん}。');
    add('end', '先生は{本|ほんとう}。', {align:'center'}, {margin:192});
    add('kana','{本|ゃゅょ}の本。',{smallKana:'full'});
    add('latin',':ruby[ABC]{rt="abc" group}の{本|ほん}。');
    add('space','私の:ruby[先生]{rt="せん せい" mode=jukugo}の本。');
    add('offsets','[本](https://example.org/📖)と{先生|せん|せい}。');
    add('newlines','先生の本。\n\n'+group+'\n\n私の本。');
    add('wrap','私の先生は{本|ほん}を見た。私の{先生|せん|せい}は{本|ほん}を見た。',{}, {margin:135});
  }
  return all;
}
