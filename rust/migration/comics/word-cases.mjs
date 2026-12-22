// Word end positions in mixed-script and normalized strings.
// Probe exact UTF-16 boundaries independently of prepared dialogue.
import {strict as assert} from 'node:assert';
import {writeFileSync} from 'node:fs';
import {join} from 'node:path';

const snippets=['','ＡＢＣ１２と京都','𝑥猫の海岸','東京へ帰る','ﾎﾟｽﾃｯｸｽの試験','カ\u3099ラスのプリン','ｶﾞｷﾞｸﾞｹﾞｺﾞ',
  'タヌキ・ネコ','新しい本を読む。','蘭盧老不練識兀嗀','台北市中心','𠀀𠀁漢字𠮷野家','第①章 の 終わり',
  'Book 23。テスト 3.14','あら、どうしたの。','半角ｶﾅ\n全角カナ','山寺の鐘が鳴る。','月と🌔と船','高速道路と車',
  '先生は、今どこ？','火星に行きたい','コーヒーを飲む','日本語を話しますか','京都の花火大会','日本語と한글',
  '这是一本中文书。','今天天气很好！','臺北車站入口','廣東話、普通話','数字1234と漢字','成都市中心',
  'こんにちは世界','寿司を二つ下さい','秋の気配','軽いＡＢＣ重い','言葉とことばとコトバ。','Ａ１Ｂ２。',
  '赤い風船  二個','漢字で書く。','スマートフォン。','中国经济发展研究','東京スカイツリー','木 木\t木',
  'きょうはどこへ行く','彼女の名前は木村。','仙台駅東口','富士山を見る','的中文。','杭州西湖',
  '𠮷の字は吉とは違う。','旅人は歩く。','テスト—a―東京','駅前で待っている。'];
const characters=['海','月','山','夜','桜','漢','字','山口','一人','いる','では','ダ','ー','ト','っ','の','，','！','。',
'あ','う','か','ッ','今日','東京','月光','𠮷','。','１２','4','猫','ｶﾞ','𠀀','橋','電','研','社','船','ん','に','来','要','東','京'];
let seed=920341;
const random=()=>{seed=(Math.imul(seed,1664525)+1013904223)>>>0;return seed};
for(let i=0;i<512;i++){
  const n=1+random()%26;
  snippets.push(Array.from({length:n},()=>characters[random()%characters.length]).join(''));
}
// A second independent distribution includes voiced and half-width kana,
// supplementary ideographs, flags, emoji, ASCII and Japanese punctuation.
snippets.push('カ\u3099ラスのフ\u309aリン','か\u3099く','カ゛ラス','か\u309aね','木\u0301下','木\ufe00下',
  '東京\u{e0100}都','𠮷\u{e0100}野家','ｶﾞｷﾞｸﾞｹﾞｺﾞ','あんまりね。','木、林、森','あ\u309bい',
  '1.2日','オリンピック','和文・欧文の両方を表示','カフェ\u0301テリア','気持ちいい','a\u0301漢字');
seed=937;
const mixed=['天','東京','京','木','あ','カ','カカ','ね','ッ','ど','Ａ','ｶﾞ','𠮷','０','?','「','。','ｻ','ﾊﾞ','第',
  "'",'は','・','た','。','🎣','っ','て','が','ク','日','月','歌','家','橋','猫','中国','本','🇯🇵','🌇','—'];
for(let i=0;i<4608;i++){
  let text='';
  for(let n=random()%10+3;n>0;n--)text+=mixed[random()%mixed.length];
  snippets.push(text);
}
const rows=snippets.map((text,i)=>({key:'stress/'+i,text,japanese:i%2===0}));
const words=['zh','ja'].map(s=>new Intl.Segmenter(s,{granularity:'word'}));
const expected=rows.map(({key,text,japanese})=>{
  const control=Array.from(words[Number(japanese)].segment(text),s=>[s.index+s.segment.length,!!s.isWordLike]);
  assert.equal(control.at(-1)?.[0]??0,text.length);
  return {key,control};
});
for(const [name,list] of [['inputs',rows],['results',expected]]){
  writeFileSync(join(process.argv[2],'words-'+name+'.jsonl'),list.map(v=>JSON.stringify(v)+'\n').join(''),{flag:'wx'});
}
