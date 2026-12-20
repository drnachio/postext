// Pipe into layout-host.mjs --stdin --column-warnings. Short closing
// bands must not detach a title from the text it introduces.
const record=(id,markdown,config={})=>console.log(JSON.stringify({id,markdown,config}));
record('review','# Day\n\nOne **small** light 🏮.\n\nA [reference](https://example.net).');
for(const [columns,layout] of [[2,{}],[3,{layoutType:'multiple',columnCount:3}]]){
  for(const [name,first] of Object.entries({plain:'',chapter:'# Day',sub:'## Later',pair:'# Day\n\n## Later',inside:'Before.\n\n## Later'})){
    for(const n of [1,2,3,4,5,6,9,12]){
      const entries=Array.from({length:n},(_,i)=>'Line '+(i+1)+'.');
      record([columns,name,n].join('-'),[first,...entries].filter(Boolean).join('\n\n'),{layout});
    }
  }
  for(const [policy,headings] of Object.entries({normal:{},detached:{keepWithNext:false},fill:{keepWithNextSplit:'fill'},off:{balancing:{trailing:false}}})){
    for(const n of [1,2,3,4,6,9]){
      const text='First line.  \n'.repeat(n-1)+'Last line.';
      record([columns,policy,'lines',n].join('-'),'# Day\n\n'+text+'\n\nAfter.',{layout,headings});
    }
  }
}

// Check less common widow policies, head levels and long opening runs.
for(const columns of [2,3,4]){
  for(const [prefix,head] of Object.entries({title:'# Heading',sub:'### Subheading',pair:'# Head\n\n## Name',inside:'Before.\n\n## Name'})){
    for(const n of [1,2,3,4,5,8,11,15,23]){
      for(const count of [1,3]){
        const cfg={layout:{layoutType:'multiple',columnCount:columns},bodyText:{widowMinLines:count,orphanMinLines:count}};
        const source=head+'\n\n'+Array.from({length:n},(_,i)=>'Row '+(i+1)+'.').join('  \n')+'\n\nEnd.';
        record([columns,prefix,'widow',n,count].join('-'),source,cfg);
      }
    }
  }
}
for(const columnCount of [-2,0,1.9,3,3.49,3.5,4,5,6,7,8,8.5,9,999999,'4','unknown']){
  record('limit-'+typeof columnCount+'-'+columnCount,'A.\n\nB.\n\nC.\n\nD.',{layout:{layoutType:'multiple',columnCount}});
}
record('unused','A.\n\nB.',{layout:{layoutType:'double',columnCount:2}});
record('style-bound','First.',{headingStyles:[{id:'alt',name:'Alternate',level:2,layout:{layoutType:'multiple',columnCount:2}}]});
