// Pure protocol fixture runner shared by Node, a browser and its module worker.
// Transfer raw bytes to the session. Base64 here is just for transporting
// fixtures and comparing exact binary replies across external test processes.
export function replay(library, suite) {
  function encode(data) {
    let text = '';
    for (let i=0;i<data.length;i+=16384) text+=String.fromCharCode(...data.subarray(i,i+16384));
    return btoa(text);
  }
  const inputs = new Map(Object.entries(suite.inputs).map(([k,v])=>[k,Uint8Array.from(atob(v),c=>c.charCodeAt(0))]));
  const results = {};
  for (const [group,requests] of Object.entries(suite.cases)) {
    const session = library.session();
    try {
      results[group] = requests.map(([{op,...fields},payload])=>{
        try {
          const value=session.request(op,fields,inputs.get(payload));
          return value instanceof Uint8Array ? {base64:encode(value)} : value;
        } catch(e) {
          if (!e.code) throw e;
          return {failure:e.code,message:e.message};
        }
      });
    } finally {session.close();}
  }
  return results;
}
