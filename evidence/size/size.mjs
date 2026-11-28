import fs from 'fs'; import zlib from 'zlib'; const O=(process.env.SIZE_WORK ?? new URL('./work', import.meta.url).pathname).replace(/\/?$/, '/')+'out/';
const br=b=>zlib.brotliCompressSync(b,{params:{[zlib.constants.BROTLI_PARAM_QUALITY]:11}}).length, gz=b=>zlib.gzipSync(b,{level:9}).length;
console.log('fw          raw1   gz1   br1 |  raw50  gz50  br50 | br/component');
for(const fw of ['preact','solid','svelte','react','leptos','dioxus']){const m=n=>{const bs=fs.existsSync(O+`${fw}${n}.js`)?[fs.readFileSync(O+`${fw}${n}.js`)]:[fs.readFileSync(O+`${fw}${n}/o.wasm`),fs.readFileSync(O+`${fw}${n}/app.min.js`)];return [bs.reduce((s,b)=>s+b.length,0),bs.reduce((s,b)=>s+gz(b),0),bs.reduce((s,b)=>s+br(b),0)]};
const a=m(1),b=m(50);console.log(fw.padEnd(8),a.map(x=>(x/1000).toFixed(1).padStart(7)).join(''),'|',b.map(x=>(x/1000).toFixed(1).padStart(7)).join(''),'|',((b[2]-a[2])/49).toFixed(0),'raw/comp',((b[0]-a[0])/49).toFixed(0))}
