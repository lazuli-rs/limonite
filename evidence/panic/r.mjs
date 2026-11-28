import {readFileSync} from 'node:fs';
const m=new WebAssembly.Module(readFileSync('app.wasm'));const mk=()=>new WebAssembly.Instance(m,{}).exports;
const t=(n,f)=>{try{console.log(n.padEnd(34),'->',f())}catch(e){console.log(n.padEnd(34),'->',e.constructor.name+': '+e.message)}};
let a=mk();t('total()',()=>a.total());t('bad_unborrowed(9)  [panics]',()=>a.bad_unborrowed(9));t('total()  after that panic',()=>a.total());
t('apply_discount(9)  [panics]',()=>a.apply_discount(9));t('total()  after that panic',()=>a.total());t('add(5)   after that panic',()=>a.add(5));t('total()  again',()=>a.total());
