import {readFileSync} from 'node:fs';const f=process.argv[2];
try{const m=new WebAssembly.Module(readFileSync(f));const e=new WebAssembly.Instance(m,{}).exports;try{console.log('caught(9) ->',e.caught(9))}catch(x){console.log('caught(9) ->',x.constructor.name,x.message)}}catch(x){console.log(x.message)}
