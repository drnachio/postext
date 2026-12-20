// Public layout controls for fenced code. Register the same explicit
// font bytes on both sides, including the default listing family alias.
import {readFileSync} from 'node:fs';
const fence=String.fromCharCode(96).repeat(3);
const code=(text,info='')=>[fence+info,text,fence].join('\n');
const pt=value=>({value,unit:'pt'});
const dimension=(top,right,bottom,left)=>({top:pt(top),right:pt(right),bottom:pt(bottom),left:pt(left)});
const page={width:pt(300),height:pt(400),margins:dimension(24,24,24,24)};
const narrow={...page,width:pt(144)};
const long=Array.from({length:73},(_,i)=>'  row '+(i+1)+' = value;').join('\n');
const listing='let sum = x + 1;\nprintln!("{sum}");';
const info='rust';
const pair='alpha  beta\n  indent(42)\nend';
const cases=[
  ['first',code('let a = 1;')],
  ['after-quote','> A **quoted** sentence.\n\n'+code(listing,info)],
  ['following','Before.\n\n'+code(pair)+'\n\nAfter.'],
  ['spaces',code('  name   =   2\n   x   y\n    z')],
  ['gaps',code('one\n\nthree\n\n\nsix')],
  ['tabs',code('\tlet x = 1\n\t\tlet y = x\nfoo\tbar')],
  ['unicode',code('café = "🏮"\né = 42\nprint("猫")')],
  ['windows',code(pair,'text').replaceAll('\n','\r\n')],
  ['adjacent',code('first')+'\n\n'+code('a\nb')+'\n\nFin.'],
  ['explicit',code(pair),{codeStyle:{padding:dimension(3,5,7,9),fontSize:pt(9),lineHeight:pt(11),marginTop:pt(2),marginBottom:pt(4),snapToGrid:false}}],
  ['border','Above.\n\n'+code(pair)+'\n\nBelow.',{codeStyle:{border:{enabled:true,width:pt(1),color:{hex:'#481737',model:'hex'}},backgroundEnabled:false}}],
  ['numbered',code(pair,'text {lineNumbers start=8}')],
  ['title',code(pair,'text {title="A sample"}')],
  ['columns',code(pair),{layout:{layoutType:'double'}}],
  ['break','Before.\n\n:::pagebreak\n\n'+code(pair)],
  ['two-pages',code(long)],
  ['heading','# Source\n\n'+code(listing,'rust')+'\n\nAfter.'],
  ['disabled',code('print(1)','text'),{codeStyle:{blocks:false}}],
  ['indented','Read.\n\n    let x = 1;\n    done()\n\nAfter.',{codeStyle:{indentedCode:true}}],
  ['wrap',code('one two three four five six seven eight nine ten\nshort'),{page:narrow}],
  ['forced',code('x'.repeat(63)),{page:narrow}],
  ['shrink',code('a'.repeat(28)+'\na'),{page:narrow,codeStyle:{overflow:'shrink',minFontScale:0.65}}],
  ['clip',code('xx'.repeat(18)+'\ny'),{page:narrow,codeStyle:{overflow:'clip'}}],
  ['mixed',code('const a = 1;\n// a short example\nreturn "ready";','js')],
];
const swatch=hex=>({hex,model:'hex'});
const inkCases=[
  ['javascript',code('function f(x) { return x * 2; }\n// hello\nlet s = "hello";','js')],
  ['typescript',code('@Test\nlet x: string = name;','tsx')],
  ['python',code('def f(self, x = False):\n    return Foo(x) # next\ns = """two\nlines"""','py')],
  ['json',code('{"key": true, "next": null}\n/* comment */','jsonc')],
  ['shell',code('echo --color "$x"\nif [ -f x ]; then source a; fi','sh')],
  ['console',code('$ make run\noutput\nPS > dir\nx.txt','console')],
  ['css',code('@media print {\n  .card { color: #fee }\n}','css')],
  ['html',code('<b title="a">ok &amp; a</b>\n<!-- note -->','xml')],
  ['md',code('# Title\n  - **words** and _more_.\n  > [a](b)','markdown')],
  ['sql',code('SELECT id, "text", 10 FROM t\nWHERE text IS NOT NULL;','psql')],
  ['custom',code('const a = "b";\n// next','js'),{codeStyle:{tokens:{keyword:{bold:true,color:swatch('#975412')},string:{bold:true,italic:true},comment:{italic:false},operator:{color:swatch('#ff0088')}}}}],
  ['off',code('const x = 1;','js'),{codeStyle:{highlight:'none'}}],
  ['unsupported',code('const x = 1;','unregistered')],
  ['wrap-style',code('const x = "many words and spaces";\n// another sentence with words','js'),{page:narrow}],
  ['tab-style',code('const\tx = 2;\n/* a\tb */\n\tend()','js')],
  ['shrink-style',code('const x = "a".repeat(12);','js'),{page:narrow,codeStyle:{overflow:'shrink',minFontScale:0.6}}],
  ['clip-style',code('const x = "a".repeat(12);','js'),{page:narrow,codeStyle:{overflow:'clip'}}],
  ['multiline',code('let s = `one\n\nthree`;\n/* note\n\n*/','js {lineNumbers}')],
  ['multi',code('true','py')+'\n\n'+code('true','ts')+'\n\n'+code('true','sql')],
  ['quote',code('let s = "café";\nlet x = "é";','js')],
];
export function listings(p,shaping,run,bench){
  for(const [suffix,weight] of [['Regular',400],['Bold',700]]){
    const font=readFileSync(new URL('../../apps/web/public/fonts/JetBrainsMono-'+suffix+'.ttf',import.meta.url));
    for(const style of ['normal','italic'])shaping.noteMeasuredFace('Source Code Pro',weight,style,font);
  }
  const ink=process.argv[2]==='--listings-ink';
  for(const [id,markdown,settings] of ink?inkCases:cases){
    const config={layout:{layoutType:'single'},page,...settings};
    if(ink)config.codeStyle={color:swatch('#242526'),...config.codeStyle};
    run(id,markdown,config);
    if(!bench)continue;
    const samples=[];
    for(let i=0;i<106;i++){
      const start=performance.now();
      p.buildDocument({markdown},config);
      if(i>=5)samples.push(performance.now()-start);
    }
    samples.sort((a,b)=>a-b);
    console.error(JSON.stringify({id,warmup:5,n:101,unit:'ms',p50:samples[50],p95:samples[95],p99:samples[99]}));
  }
}
