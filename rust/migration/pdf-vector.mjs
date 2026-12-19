// Exercise the real Markdown resource route. Keep the same source artwork
// available to both exporters. A form count alone cannot detect missing art.
const plate = (name, body, copies = 1, conformance = '2u ua1') => [
  conformance, {}, {
    name, copies,
    svg: '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 100">' + body + '</svg>',
  },
];
const floor = '<rect width="200" height="100" fill="#d4edf1"/>';
const red = '<rect x="20" y="12" width="100" height="65" rx="9" fill="#c13e50"/>';
const blue = '<circle cx="120" cy="50" r="44" fill="#1847b1"/>';
const circles = red + blue;
const line = '<path d="M7 25 C40 111 78 7 110 72 Q182 103 193 21" stroke="#146026" stroke-width="2" fill="none"/>';
function frame() {
  let seed = 7;
  const n = span => (span * (seed = (seed * 16807) % 2147483647) / 2147483647).toFixed(2);
  const pair = () => n(200) + ' ' + n(100);
  return Array.from({length:250}, () => '<path d="M' + pair() + ' C' + pair() + ' ' + pair() + ' ' + pair()
    + '" fill="none" stroke="#7a5c2e" stroke-width="0.4"/>').join('');
}
const stops = '<stop stop-color="#1e3a8a"/><stop offset=".35" stop-color="#eb561e"/><stop offset="1" stop-color="#60a5fa"/>';
const gradient = (id, tag, attrs, body = stops) => '<defs><' + tag + ' id="' + id + '" ' + attrs + '>' + body
  + '</' + tag + '></defs>';
const grad = '<rect x="10" y="5" width="180" height="90" fill="url(#g)"/>';
const axis = gradient('g','linearGradient','x1="0%" y1="0%" x2="95%" y2="20%"');
const radial = gradient('g','radialGradient','cx="50%" cy="50%" r="50%"');
const ramp = gradient('g','linearGradient','', '<stop stop-color="#173a87" stop-opacity="0"/><stop offset="1" stop-color="#973001"/>');
const mask = '<defs><mask id="m"><rect width="200" height="100" fill="white"/><circle cx="80" cy="50" r="30" fill="black"/></mask></defs>';
const repeat = frame();
export const vectors = [
  plate('paths',floor + circles + line),
  plate('nested',floor + '<g transform="translate(30 19) rotate(12)"><g transform="scale(.67 .73)">' + circles + line + '</g></g>'),
  plate('evenodd','<path fill="#642d84" fill-rule="evenodd" d="M5 5h190v90H5z M40 29h120v42H40z"/>'),
  plate('stroke','<path d="M10 80L40 13 83 64 110 15 181 67" stroke="#0d3a68" stroke-linecap="round" stroke-linejoin="round" stroke-width="5" stroke-dasharray="14 9" stroke-dashoffset="4" fill="none"/>'),
  plate('clip','<defs><clipPath id="c"><circle cx="94" cy="56" r="39"/></clipPath></defs><g clip-path="url(#c)">' + floor + circles + '</g>'),
  plate('reuse',repeat,8),
  plate('isolated',floor + '<g opacity=".43">' + circles + '</g>'),
  plate('alpha',floor + '<path d="M7 70 L94 9 190 70Z" fill="#268391" stroke="#1b2453" fill-opacity=".41" stroke-opacity=".7" stroke-width="9"/>'),
  plate('blend',floor + red + '<g style="mix-blend-mode:multiply">' + blue + '</g>'),
  plate('axis',axis + grad),
  plate('radial',radial + grad),
  plate('ramp',floor + ramp + grad),
  plate('mask',floor + mask + '<g mask="url(#m)">' + circles + '</g>'),
  plate('gradientStroke',axis + line.replace('#146026','url(#g)')),
  plate('archive',floor + circles + line,1,'1a ua1'),
  plate('modern',floor + circles + line,1,'4 ua2'),
  plate('classicAlpha',floor + '<g opacity=".43">' + circles + '</g>',1,'1b'),
  plate('filter','<defs><filter id="f"><feGaussianBlur stdDeviation="3"/></filter></defs><g filter="url(#f)">' + circles + '</g>'),
  plate('text',floor + '<text x="20" y="60" font-family="Lora" font-size="32" fill="#235946">Luz</text>'),
  plate('single',repeat),
];
