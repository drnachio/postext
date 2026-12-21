// Ordered controls for the style families checked before publication sections.
// Keep the original root and section captures byte-for-byte reproducible.
export function styleCases(add) {
  const cap={lines:2,chracters:2,leadIn:{words:1,smallCap:true,upperCase:false}};
  const tabs=[{position:'end',algin:'center',leder:'…'},{position:'35%',decimalChr:'.'}];
  const headings={
    headings:{h1:{dropCap:cap},balancing:{enabeld:false},levels:[
      {level:1,letterSpacng:2,dropCap:cap}, {level:2,levelTypo:false,dropCap:false},
    ]},
    headingStyles:[{id:'a',letterSpacng:3,dropCap:cap},{id:'b',wieght:1,dropCap:false}],
    paragraphStyles:[{id:'a',spacing:10,tabStops:tabs,dropCap:cap},{id:'b',fontStyle:'old'}],
  };
  add('style-names',headings,true);
  add('style-overrides',{htmlViewer:{overrides:headings}});
  add('style-order',{...headings,documentTypo:1,bodyText:{tabStops:tabs,snapToGrid:false},
    calloutStyles:[{id:'a',body:{tabStops:tabs}}],htmlViewer:{overrides:{...headings,code:{}}}},true);
  add('style-tabs',{bodyText:{tabStops:tabs},paragraphStyles:[{id:'test',tabStops:tabs}],
    calloutStyles:[{id:'example',body:{tabStops:tabs}}]});
  add('style-leaders',{headings:{levels:[{level:1,dropCap:{leadIn:{smallCap:true}}}]},
    paragraphStyles:[{id:'test',dropCap:{leadIn:{smallCap:true}}}],
    headingStyles:[{id:'test',dropCap:{leadIn:{smallCap:true}}}]});
  const viewer={lineNumbers:{strt:1,enabled:false},canvasViewer:{rowGpa:0,zoom:1},
    checks:{contentInConfig:{maxWord:20,maxChar:90},lang:'en'}};
  add('style-checks',viewer);
  const codeStyle={fontFamil:'Mono',tokens:{keyWord:{italc:true},keyword:{italc:true},function:{colour:'red'},
    unknown:{colour:true},prompt:{bld:false}},inline:{pading:1},callouts:{glyf:1,list:{keepWithListin:false}}};
  add('style-code',{codeStyle},true);
  const comics={draft:true,frame:{margin:1},gutter:{vertcal:1},panel:{pading:2},panelStyles:[{id:'p',naem:'panel'}],
    lettering:{fontSzie:1},balloonStyles:[{id:'q',naem:'balloon'}],cast:[{id:'c',baloonStyle:'q'}]};
  add('style-comics',{comics});
  // These groups are only checked on the primary configuration in 1.x.
  add('style-viewer-scope',{htmlViewer:{overrides:{...viewer,comics,codeStyle,bodyText:{tabStops:tabs}}}});
  add('style-mixed',{...headings,...viewer,codeStyle,comics,bodyText:{tabStops:tabs,letterSpacing:2},
    table:{},pageTemplates:[{id:'p',frames:[{name:'a',roatte:5}]}]},true);
  add('style-valid',{headingStyles:[{id:'a',snapToGrid:false,dropCap:false}],
    paragraphStyles:[{id:'test',snapToGrid:false,letterSpacing:0,tabStops:[{position:'end',align:'end'}]}],
    codeStyle:{inline:{},tokens:{prompt:{bold:false}}},comics:{cast:[{id:'c',balloonStyle:'q'}]},
    canvasViewer:{pageGap:0},checks:{contentInConfig:{maxWords:10}}},true);
}
