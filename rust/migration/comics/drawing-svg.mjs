// Optional independent replay of the emitted SVG with the existing CLI codec.
// Use only the three locally generated directories from comic_paint.rs.
import {readFileSync,readdirSync,writeFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {join} from 'node:path';
const require=createRequire(new URL('../../../packages/postext-cli/package.json',import.meta.url));
const {Resvg}=require('@resvg/resvg-js');
for(const doc of ['cut','rough','spread']){
  const dir=join(process.argv[2],doc);
  for(const name of readdirSync(dir).filter(n=>/^\d+\.svg$/.test(n))){
    const input=join(dir,name);
    const picture=new Resvg(readFileSync(input),{font:{loadSystemFonts:false}}).render();
    writeFileSync(input+'.png',picture.asPng(),{flag:'wx'});
  }
}
