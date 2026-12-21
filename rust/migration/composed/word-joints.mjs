// Word-breaking controls used by inline-code.mjs --joints.
export function collect(add,body,pt){
  const doi='10.1006/ijhc.2001.0458';
  const address='https://example.org/'+doi;
  const labels={doi,extended:'10.12345/Type-Test?a=3&b=4#sec_2',address,
    plain:'www.example.org/posts/a-b/c.d',ftp:'ftp://example.org/public/edition.pdf',
    secure:'https://foo.bar:8080/a/b?c=one&d=two#end',
    target:'['+doi+'](https://doi.org/'+doi+')',emphasis:'**'+doi+'**',
    styled:'[**'+doi+'**](https://doi.org/'+doi+')',twice:doi+' '+doi,
    french:'https://exemple.fr/ècole/été',lone:'10.1234/abc',other:'10.123/example.pdf',
    join:'country\u2060side',digit:'300\u2009000\u2009000',glue:'300\u202f000\u202f000',
    soft:'coun\u00adtry\u00adside',dash:'1970–2020',date:'2020-06-07'};
  for(const [name,value] of Object.entries(labels)){
    for(const width of [24,36,55,72,95,120,143,199,237]){
      const config={bodyText:{...body,textAlign:'justify'}};
      const measure=['doi','address','target','styled','join','digit','twice'].includes(name)&&width===55;
      add(name+'-'+width,'echo '+value+' now.',{width,measure,config});
      if(width===55||width===120){
        add('frame-'+name+'-'+width,'echo '+value+' now.',{width,frame:true,config,
          measure:width===55&&['doi','target','digit'].includes(name)});
      }
    }
  }
  for(const [key,space] of Object.entries({em:'\u2003',en:'\u2002',thin:'\u2009',narrow:'\u202f',
    figure:'\u2007',hair:'\u200a',medium:'\u205f',wide:'\u3000',ordinary:' ',nbsp:'\u00a0'})){
    for(const width of [28,48,75,140]){
      for(const [name,text,style] of [
        ['plain','red'+space+'blue'+space+'ink',{}],['bold','**red'+space+'blue'+space+'ink**',{}],
        ['digits','300'+space+'000'+space+'000',{}],['greedy','red'+space+'blue'+space+'ink',{optimalLineBreaking:false}],
      ]){
        add('space-'+key+'-'+name+'-'+width,'echo '+text+' now.',{width,config:{bodyText:{...body,textAlign:'justify',...style}}});
      }
    }
  }
}
