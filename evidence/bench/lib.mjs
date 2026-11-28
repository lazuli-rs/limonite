export function bench(name, f, n){ // f(n) runs n ops
  for(let i=0;i<8;i++) f(n>>3);
  let best=1e18; for(let i=0;i<7;i++){const t=process.hrtime.bigint(); globalThis.sink=f(n); const d=Number(process.hrtime.bigint()-t); if(d<best)best=d;}
  console.log(name.padEnd(58),(best/n).toFixed(2).padStart(9),'ns/op');
}
