// Real page composition and publication, including tagged structure,
// foreground override, clipping, reuse and non-TeX fallback characters.
const inline=tex=>'Before $'+tex+'$ after.';
const display=tex=>'Before.\n\n$$\n'+tex+'\n$$\n\nAfter.';
const controls=[
  ['inline',inline('x^2+y^2=z^2')],
  ['fraction',inline('\\frac{x^2}{y_0}')],
  ['root',inline('\\sqrt[3]{x+1}')],
  ['sum',inline('\\sum_{i=1}^{n} x_i')],
  ['display',display('E=mc^2')],
  ['integral',display('\\int_0^1 x^2\\,dx=\\frac13')],
  ['matrix',display('\\begin{pmatrix}1&0\\\\0&1\\end{pmatrix}')],
  ['cases',display('f(x)=\\begin{cases}x&x>0\\\\0&x\\leq 0\\end{cases}')],
  ['label','$$x\\label{x}$$\n\nRefer to $\\eqref{x}$.'],
  ['align',display('\\begin{align}a&=b\\tag{A}\\\\c&=d\\tag{B}\\end{align}')],
  ['styling',inline('\\RN'),{macros:{RN:'\\mathbb{R}^{n}'},fontSizeScale:1.28,color:{model:'hex',hex:'#8422aa'}}],
  ['colour',display('\\sum_{i=0}^n i'),{fontSizeScale:1.5,color:{model:'hex',hex:'#006655'}}],
  ['repeat',('Use $\\vec{A}$ and $\\vec{B}$, then $\\vec{A}$ again. ').repeat(7).trim()],
  ['unknown',inline('a\\unknownControl+b')],
  ['oversize',display('a+b+c+d+e+f+g+h+i+j+k+l+m+n+o+p+q+r+s+t+u+v+w+x+y+z')],
  ['fallback',inline('x+\\text{é}')]
];
export const equations=controls.flatMap(([id,markdown,math],i)=>
  (i===0||i===4||i===8?['2a ua1','4 ua2','']:['2a ua1']).map((mode,j)=>
    [mode,{}, {name:id+'-'+j,markdown,math}]));
