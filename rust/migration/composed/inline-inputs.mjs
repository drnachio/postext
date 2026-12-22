// The link and decimal tab come from the published fields fixture.
export function inlineInputs(fixture){
  const {config,markdown}=JSON.parse(fixture('rust/migration/fields-book.json'));
  config.chipStyles=[{id:'amount',minWidth:{value:55,unit:'pt'}}];
  const samples=[
    ['field','Café :chip[52,5]{style="amount" field="row.price" format="currency"}.','52,5','107,50'],
    ['swatch','Café :swatch{color=#18ac size=8pt border=none}.','#18ac','#a74120'],
    ['link',markdown.split('\n')[0],'/cafe','/coffee']
  ];
  return samples.map(([key,row,a,b])=>({key,row,a,b,config}));
}
export const inlineFace='apps/web/public/fonts/Lora-Regular.ttf';
export const families=['Lora','EB Garamond','Open Sans'];
export const sep='\n\n:::pagebreak\n\n';
