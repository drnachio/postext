// The same requests in a Rust program, with no foreign interface between:
// cargo build -p postext-session --example replay
import {spawnSync} from 'node:child_process';

const word=n=>{const b=Buffer.alloc(4);b.writeUInt32LE(n);return b;};

export function replayRust(program,suite,data) {
  const names=Object.keys(data);
  const parts=[word(names.length)];
  for(const name of names){const raw=Buffer.from(data[name]);parts.push(word(raw.length),raw);}
  for(const requests of Object.values(suite.cases)){
    parts.push(word(0),word(0));
    for(const [command,payload] of requests){
      const header=Buffer.from(JSON.stringify({...command,version:1}));
      parts.push(word(header.length),word(payload===undefined?0:names.indexOf(payload)+1),header);
    }
  }
  const run=spawnSync(program,[],{input:Buffer.concat(parts),env:{PATH:''},maxBuffer:1024*1024*1024});
  if(run.status!==0)throw Error(run.error?.message??run.stderr.toString());
  let at=0;
  const results={};
  for(const [group,requests] of Object.entries(suite.cases)){
    results[group]=requests.map(()=>{
      const status=run.stdout.readUInt32LE(at),end=at+8+run.stdout.readUInt32LE(at+4);
      const bytes=run.stdout.subarray(at+8,end);
      at=end;
      if(status===1)return {base64:bytes.toString('base64')};
      const value=JSON.parse(bytes.toString());
      return status===2?{failure:value.code,message:value.message}:value;
    });
  }
  if(at!==run.stdout.length)throw Error('the Rust program wrote more replies than requests');
  return results;
}
