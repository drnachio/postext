// Capture the original public checker before any archive default removal.
import {styleCases} from './style-cases.mjs';
import {strict as assert} from 'node:assert';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
const require=createRequire(new URL('../../../packages/postext-cli/package.json',import.meta.url));
const p=await import(pathToFileURL(require.resolve('postext')));
assert.equal(p.activeEngineKind(),process.env.POSTEXT_ENGINE);
const pt=value=>({value,unit:'pt'});
const bad={bodyText:{fontSzie:pt(19)},layout:{guterWidth:pt(7)}};
const frame={pageTemplates:[{id:'p',frames:[{name:'a',roatte:5}]}]};
const cases=[];
function add(name,config,timed=false){cases.push({name,config,timed});}
add('default',{},true);
add('ignored-schema',{$schema:'https://postext.dev/schema/config.json'});
add('valid',{bodyText:{fontSize:pt(19)},layout:{gutterWidth:pt(7)}},true);
add('typos',bad,true);
add('frame',frame);
add('combined',{...bad,...frame},true);
add('book',{page:{widht:pt(180)},bodyText:{FontSize:12,textAlgin:'left',hangingIndnet:2},
  layout:{columCount:3,LooongUnknown:'x'},math:{enalbed:true},footnotes:{separatr:'*'},
  markdown:{lineBreak:false},links:{colour:'#036'},tableStyle:{cellPaddign:pt(5)},captionStyle:{gapp:4}});
add('user-keys',JSON.parse('{"bodyText":{"constructor":3,"toString":1,"__proto__":{},"suffix.0":"", "▲":false,"id/~":"hello","":0}}'));
add('viewer',{htmlViewer:{overrides:{...bad,htmlViewer:{},$schema:1,body:true}}});
add('top',{code:{},mermaid:{},tables:[],body:1,wat:'test',headdings:{},widow:1,CustomFonts:null});
add('keyboard',{bodyText:{foNtSZIE:19,fonSize:16,fnonSize:5,colorz:{},colorful:true,hyphenashun:{}},
  layout:{GutterWIDTH:null,láyoutType:5,columnCounn:3}});
const layer={fontFamily:'No',strokeWidth:1,font:{fontFamily:'No',familyy:'No'},node:{boder:1},
  edge:{route:2},group:{fiill:3},note:{stoke:'x'},spacing:{nodes:3}};
const nested={...layer,types:{flowchart:layer,sequenc:{fontFamily:1},pie:{lineColor:'red'}},
  classes:[{id:'sample',fill:'red',edge:{labl:1},node:{radus:3}},{id:'vivid',stroke:'blue'}]};
add('diagrams',{diagrams:{...nested,print:{minStrokWidth:1},grid:{}}},true);
add('themes',{diagramThemes:[{id:'light',...nested,grid:{spacng:2}},{id:'dark',fill:'red'}]});
add('viewer-diagrams',{htmlViewer:{overrides:{diagrams:nested}}});
add('layer-and-viewer',{...bad,diagrams:nested,htmlViewer:{overrides:bad}},true);
add('nearby-keys',{bodyText:{textAlign:'left',fontFamily:'EB Garamond',hyphenation:{enabled:false},fontSize:pt(12)},
  page:{dpi:72},layout:{layoutType:'single'},diagrams:{font:{family:'Open Sans'},types:{class:{edge:{width:pt(2)}}}}});
add('resource-names',{variables:{fontSzie:12},conditions:{variables:{fontSzie:12}},
  diagrams:{types:{notAType:{types:{notAType:{}}}}}});
add('unusual-case',{bodyText:{zoe:'Zoë',foñtSize:0,'fo🦉tSize':0,constructor:0,null:null}});
if(process.argv.includes('--styles')){
  cases.length=0;
  styleCases(add);
}
const warnings=c=>p.collectConfigWarnings(c).filter(w=>w.kind==='unknownConfigKey');
for(const row of cases){
  const found=warnings(row.config);
  const fields=found.map(w=>[w.path,w.value,w.suggestion??null]);
  const messages=found.map(w=>p.formatWarning(w));
  const result={...row,fields,messages};
  if(row.timed&&process.argv.includes('--measure')){
    const ms=[];
    for(let i=0;i<106;i++){
      const start=performance.now();
      const check=warnings(row.config);
      const elapsed=performance.now()-start;
      if(i>=5)ms.push(elapsed);
      assert.deepEqual(check,found);
    }
    result.ms=ms;
  }
  console.log(JSON.stringify(result));
}
