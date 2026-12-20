// Supplement book equations with edition switches, local definitions,
// inline punctuation, numbering and interrupted paragraph controls.
const pt=value=>({value,unit:'pt'});
const page={width:pt(300),height:pt(400),margins:{top:pt(24),bottom:pt(24),left:pt(24),right:pt(24)}};
function emit(tex,display,math={},markdown){
  console.log(JSON.stringify({tex,display,markdown,config:{page,locale:'en-us',layout:{layoutType:'single'},math}}));
}
for(const display of [true,false]){
  for(const fontSizeScale of [0.75,1,1.42]){
    for(const tex of ['q^2+5','\\frac{3}{2}','\\sum_{x=0}^\\infty \\frac{1}{x!}']){
      emit(tex,display,{fontSizeScale});
    }
  }
  emit('x+y',display,{enabled:false});
  const macros={R:'\\mathbb{R}',norm:'\\left\\lVert #1\\right\\rVert','\\prodxx':'#1\\otimes #2',RN:'\\norm{\\R}'};
  for(const tex of ['\\R','\\norm x','\\norm{a_{n+2}}','\\prodxx\\R{a}','\\RN']) emit(tex,display,{macros});
}
for(const math of [
  {indentAfterDisplay:false},{snapToGrid:false},{snapTopToGrid:true},
  {marginTop:pt(3),marginBottom:pt(12)},{marginTop:pt(0),marginBottom:pt(0),snapToGrid:false}
]) emit('x^n',true,math);
for(const md of ['Before.\n$$x$$\nAfter.','Before.\n$$\nx\n$$\nAfter.',
  'Before.\n\n$$x$$\nAfter.','$$x$$\n\nAfter.','$$x$$\n\n$$y$$','Before.\n\n$$x$$',
  '$$x\\label{first}$$\n\nSee $\\eqref{first}$.','$$x\\tag{A}$$','$$x\\tag*{A}$$',
  '$$x\\tag{A}\\label{mine}$$\n\nUse $\\ref{mine}$ or $\\eqref{mine}$.'
]) emit('x',true,{},md);
for(const md of ['$x$','Use $x$, $y$ and $z$.','a$x$b','($x$).','$x$+$y$','$a$ = $b$.',
  'a **$x$** b','a *$x$* b','A $x$.\n\nB $y$.','In $\\mathbb{R}$, take $m$, $n$.',
  'before $x$ after '.repeat(19).trim(),'Let $x^2$ be a remnant of $xy$ and $z$. '.repeat(4).trim()
]) emit('x',false,{},md);
