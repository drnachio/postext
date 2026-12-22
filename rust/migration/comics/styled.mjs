// Explicit runs supplied by lettering clients, including the formerly
// non-terminating emphasized line break (#2603). Use a bounded process.
export function* styled(){
  const controls=[
    ['ja','Wind\n雨'],
    ['ja','Wind\u2028雨'],
    ['ja','A\n','\n月','影'],
    ['ar','ب\n Sky',' ¡ Arriba !',' ظِلّ'],
    ['zh','雨\n雲','!  ...','\nhello  world'],
    ['en','Wind \n ','Sky','\u2028   rain'],
    ['en','\n','\n',' '],
    ['ja','光。 ', '！? !', '月。'],
    ['ja','海!','? 星?!?','い'],
    ['ja','字 ', '!? ', '… a … b'],
    ['zh','...','… …','… … …'],
    ['zh','… ', '… …', '走？'],
    ['zh','中 . . . ', '文 !? ', '‥ 人'],
    ['en','  . ','. . ..',' . .'],
    ['en','A\u00a0\u00a0B\u3000C','。\u202f','\t D\u2009E'],
    ['de','Straße', '–straße—groß', ' über-rot'],
    ['el','ἥλιος ΐ','ᾠδή ῥῆμα,',' Καλημέρα!'],
    ['az-Latn','i ı İ ','bəli', ' yuxarı.'],
    ['tr','İzmir ve ', 'ışık',' 🌓🌒'],
    ['en','𝔓 𐐨𐐨', 'ß ﬃ','ΐ ς'],
    ['fr','« Une ! ', 'question ?',' » Mais oui…'],
    ['ca','Amb el gat, ', 'una gateta i ', 'el sol.'],
    ['ru','И по ту ', 'сторону, ','из окна.'],
    ['uk','Для сна є ', 'що сказати. ', 'Від ранку.'],
    ['ja','そよ風が','吹かぬ夜には','静かだね。'],
    ['ja','お茶を','飲んだ。明日、', 'また会おう！'],
    ['zh-Hant','不願在', '街角等你。', '書和詩'],
    ['ja','狐と🌘','月。', '星？'],
    ['zh-Hans','甲 乙 .. . ！',' 龘 𠮷 ', '三。'],
    ['ar','A','ع','B'],
    ['en','A','‥','山'],
    ['en','🌓 -rise! ','brave—night...','follow/you'],
  ];
  for(const [i,[locale,...parts]] of controls.entries()){
    const spans=parts.map((text,k)=>({text,bold:k===0,italic:k===1}));
    const text=parts.join('');
    const sourceMap=Array.from({length:text.length},(_,n)=>40+n+Math.floor(n/3));
    yield {key:'styled/'+i,text,spans,sourceMap,locale,vertical:i%3!==0};
  }
}
