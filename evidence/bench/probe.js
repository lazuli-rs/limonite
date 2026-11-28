// hashbrown generic Group (wasm32 -> u64 words): load 8 ctrl bytes, match_tag, lowest set bit. BigInt vs u32 pair.
var now=(typeof process!=='undefined')?()=>Number(process.hrtime.bigint())/1e6:()=>preciseTime()*1000;
var out=(typeof process!=='undefined')?console.log:print;
function B(name,f,n){for(var i=0;i<10;i++)f(n>>3);var best=1e9;for(i=0;i<5;i++){var t=now();globalThis.sink=f(n);var d=now()-t;if(d<best)best=d}out(name.padEnd(44)+(best/n*1e6).toFixed(2)+' ns')}
const buf=new ArrayBuffer(4096),u8=new Uint8Array(buf),u32=new Uint32Array(buf),u64=new BigUint64Array(buf);
for(let i=0;i<4096;i++)u8[i]=(i*37)&127;
const U=x=>BigInt.asUintN(64,x);
B('group match, BigInt',n=>{let t=0;for(let i=0;i<n;i++){const g=u64[i&511];const c=U(g^0x2525252525252525n);let m=U(U(c-0x0101010101010101n)&U(~c))&0x8080808080808080n;if(m!==0n){const lo=Number(m&0xffffffffn)>>>0;t+=lo!==0?(31-Math.clz32(lo&-lo))>>3:4}}return t},5e5);
B('group match, u32 pair',n=>{let t=0;for(let i=0;i<n;i++){const k=(i&511)<<1;const a=u32[k]^0x25252525,b=u32[k+1]^0x25252525;
 const bl=(a>>>0)<0x01010101?1:0;const ml=((a-0x01010101)&~a)&0x80808080;const mh=((b-0x01010101-bl)&~b)&0x80808080;
 if(ml!==0)t+=(31-Math.clz32(ml&-ml))>>3;else if(mh!==0)t+=4+((31-Math.clz32(mh&-mh))>>3);}return t},5e6);
