import {WASI} from 'node:wasi';import {readFileSync} from 'node:fs';
const w=new WASI({version:'preview1',args:['x'],returnOnExit:true});const m=await WebAssembly.compile(readFileSync('target/wasm32-wasip1/release/dx.wasm'));
console.log('imports:',[...new Set(WebAssembly.Module.imports(m).map(i=>i.module))].join());
try{const i=await WebAssembly.instantiate(m,w.getImportObject());console.log('exit',w.start(i))}catch(e){console.log('TRAP',e.constructor.name,e.message)}
