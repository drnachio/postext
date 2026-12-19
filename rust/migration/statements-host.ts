// Signature and timing of 1.149.1's pure equation and callout numbering.
// The helper is private. Exercise the original source through Bun.
import {createReadStream} from 'node:fs';
import {createInterface} from 'node:readline';
import {extractFrontmatter} from '../../packages/postext/src/parse/frontmatter';
import {parseMarkdown} from '../../packages/postext/src/parse/index';
import {resolveAllConfig} from '../../packages/postext/src/pipeline/config';
import {numberStatements,resolveMathRefs} from '../../packages/postext/src/pipeline/text/statementNumbering';
import type {PostextConfig} from '../../packages/postext/src/types';
const boxes=[
  {id:'theorem',numbering:{label:'Theorem'}},
  {id:'lemma',numbering:{label:'Lemma',counter:'theorem'}},
  {id:'definition',numbering:{label:'Definition',numberingTemplate:'{h1}.{h2}.{n}',resetOn:'h2'}},
  {id:'proof',numbering:{label:'Proof',counter:false,bold:false,italic:true},endMark:'□'},
];
const body=String.raw`# Chapter

## First

$$ a=b \label{eq:a}\label{other} $$

$$ A=B \tag{T} \label{named} $$

$$ b=c \notag \label{ignore} $$

:::callout{type="theorem" id="a" title="Zero"}
Alpha.
:::

:::callout{type="definition" id="def"}
Beta.
:::

## Second

$$
\begin{align}
  x &= \begin{aligned} a \\ b \end{aligned} \label{align:a} \\
  y &= 2 \nonumber \label{align:b} \\
  z &= 3 \label{align:c}
\end{align}
$$

:::callout{type="lemma" id="lem"}
Gamma.
:::

:::callout{type="definition" id="def2"}
Delta.
:::

# Third

$$ \begin{gather*} x\label{xx}\\ z\label{zz}\end{gather*} $$

$$ x \tag*{last} \label{end} $$

:::callout{type="proof" id="prf"}
Proof.
:::

$$ \eqref{eq:a} + \ref{align:c} + \eqref{missing} $$
`;
const configs=[];
for(const resetOn of ['never','h1','h2','h3'])for(const counterFormat of ['decimal','lower-roman','upper-alpha'])
 for(const numberingTemplate of ['{n}','{h1}.{h2}.{n}','{h1:upper-roman}/{n:lower-alpha}']){
  configs.push({calloutStyles:boxes,math:{equationNumbering:{resetOn,counterFormat,numberingTemplate,format:'[{n}]'}}});
}
configs.push({},{math:{equationNumbering:{enabled:false}}});
const rows=configs.map(config=>({markdown:body,config}));
const corpus=new Set<string>();
for await(const line of createInterface({input:createReadStream(process.argv[2])})){
  const book=JSON.parse(line);
  for(const {markdown} of book.chapters){
    if(!markdown.includes('\\label{')||corpus.has(markdown)) continue;
    corpus.add(markdown);
    const config={math:book.config?.math,headings:book.config?.headings,headingStyles:book.config?.headingStyles,
      calloutStyles:book.config?.calloutStyles,locale:book.config?.locale};
    rows.push({markdown,config});
  }
}
// The initial standalone-reader timing included front matter in the block
// stream. Retain that control and also test actual chapter semantics.
const chapter=process.argv.includes('--chapter');
const data=rows.map(({markdown,config})=>({markdown,config,
  blocks:parseMarkdown(chapter ? extractFrontmatter(markdown).content : markdown),
  resolved:resolveAllConfig(config as PostextConfig)}));
const samples=[];
for(let i=0;i<101;i++){
  const start=performance.now();
  const result=data.map(d=>numberStatements(d.blocks,d.resolved));
  samples.push(+(performance.now()-start).toFixed(6));
  if(i)continue;
  for(let k=0;k<data.length;k++){
    const {markdown,config,blocks}=data[k]!,{tex,targets,statements}=result[k]!;
    const equations=blocks.flatMap((b,i)=>b.type==='mathDisplay'?[{index:i,raw:b.tex,
      tagged:tex.get(b.sourceStart)??b.tex,resolved:resolveMathRefs(b.tex!,id=>targets.get(id))}]:[]);
    const callouts=blocks.flatMap((b,i)=>{
      if(b.type!=='containerStart')return [];
      const c=statements.get(b.containerId!);
      return c?[{index:i,head:c.head,note:c.note??''}]:[];
    });
    console.log(JSON.stringify({config,markdown,targets:Object.fromEntries(targets),equations,callouts}));
  }
}
console.error(JSON.stringify({host:Bun.version,chapter,corpus:corpus.size,cases:rows.length,msPerPass:samples}));
