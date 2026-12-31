// The same requests in a Rust program, with no foreign interface between:
// cargo build -p postext-session --example replay
import {spawnSync} from 'node:child_process';

const word=n=>{const b=Buffer.alloc(4);b.writeUInt32LE(n);return b;};

export function requestsRust(suite,data) {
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
  return Buffer.concat(parts);
}

export function replayRust(program,suite,data) {
  const run=spawnSync(program,[],{input:requestsRust(suite,data),env:{PATH:''},maxBuffer:1024*1024*1024});
  if(run.status!==0)throw Error(run.error?.message??run.stderr.toString());
  return repliesRust(suite,run.stdout);
}

export function repliesRust(suite,output) {
  let at=0;
  const results={};
  for(const [group,requests] of Object.entries(suite.cases)){
    results[group]=requests.map(()=>{
      if(at+8>output.length)throw Error(group+' missing reply header');
      const status=output.readUInt32LE(at),end=at+8+output.readUInt32LE(at+4);
      if(end>output.length)throw Error(group+' incomplete reply');
      if(status>2)throw Error(group+' invalid reply status '+status);
      const bytes=output.subarray(at+8,end);
      at=end;
      if(status===1)return {base64:bytes.toString('base64')};
      const value=JSON.parse(bytes.toString());
      return status===2?{failure:value.code,message:value.message}:value;
    });
  }
  if(at!==output.length)throw Error('the Rust program wrote more replies than requests');
  return results;
}
