// Ordered pairs of literal Unicode tokens with deterministic third
// token, language, direction and style. Keep source jumps in the input.
const locales=['ja','zh','zh-Hans','de','es','ar','el','tr','en','fr','ko','zh-Hant'];
export function* matrix(){
 const words=['智','字','☀️','😻','…',' . . .','… ','.','--','-', '\u2009','\u00a0','\u3000','!?','!','?',' 。',' ',' \u3000',' a','A','أ','Á','€', '想','̣','α','Œ','ß','。','は','😄','か\u3099','👩‍👩‍👧‍👦','한','𝔓','𐐨','𠮷','①','‼','?!','‥','龘','齉','はなれた','د.','¡','\\','……','.. .','.\u00a0.','\n','\u2028','\u2067ع\u2069'];
 for(let i=0;i<words.length;i++)for(let j=0;j<words.length;j++){
    const parts=[words[i],words[j],words[(i*3+j*5)%words.length]];
    const spans=parts.map((text,k)=>({text,bold:k===0,italic:k===1}));
    const text=parts.join('');
    const sourceMap=Array.from({length:text.length},(_,n)=>12+n+Math.floor(n/3));
    yield {key:'stress/'+i+'/'+j,text,spans,sourceMap,locale:locales[(i+j*3)%locales.length],vertical:(i+j)%3!==0};
 }
}

// Exhaust adjacent literals, escapes, delimiters and role openers.
// The second group covers greed and the end of long marker runs.
export function adjacent(){
 const raw=['a','+','^','~','*','_','~s~','^n^','__b__','*i*','**b**',':ref{to=x text="two"}','@fig:egg',':tcy[24]',':tcy[25]',':rtl[x]',':rtl[y]',':ltr[ABC]',':ruby[銀河]{rt=ぎんが group}','{犬|いぬ}',':chip[*sun*]','@sun','[#id]','[@ref]','[^1]','\\*','\\^','$x$','\u2028','  ','🌒','  . . .','`One`','笑','؟'];
 const data=[];
 for(let i=0;i<raw.length;i++)for(let j=0;j<raw.length;j++){
   const line=raw[i]+raw[j];
   data.push({key:'s/'+i+'/'+j,text:':::page\n::panel\nAda: A '+line+' Z\n:::',locale:'ja',vertical:true});
 }
 for(const m of ['~','^','*','_','+'])for(let i=1;i<=16;i++){
   data.push({key:'repeat/'+m+i,text:':::page\n::panel\nAda: A '+m.repeat(i)+' Z\n:::',locale:'en',vertical:false});
 }
 return data;
}
