// Word-specific checks combine the same scientific controls with
// review-sensitive inline objects, markup and independent source stories.
import {equations} from './pdf-equations.mjs';
const cases=equations.flatMap(([, , {name,markdown,math}])=>
  name.endsWith('-0')?[[name.slice(0,-2),markdown,math]]:[]);
cases.push(['adjacent','Test $x$$y$ and $a$+$b$.'],
  ['marks','A **bold** $x$, *$y$* and a $z$!'],
  ['source','Text $x+3$.\n\n$$x^2$$',{enabled:false}],
  ['isolated','$x$'],['mixed','$x$\n\n$$x$$\n\n$$y$$\n\n$y$.'],
  ['literal','Blank\u00a0$z$\u00a0$z$\u00a0ends.'],
  ['translated','Á 🕊️ $\\phi$ à $\\theta_{n}$ égal.'],
  ['adjacent-spans','New *value $v$ here* followed by **$t$**.']);
export const stories=cases.map(([id,markdown,math])=>({
  id:'eq-'+id,chapters:[{id:'one.md',title:'Dawn',markdown}],config:math?{math}:{},
}));
