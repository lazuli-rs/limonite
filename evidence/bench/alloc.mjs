import {bench} from './lib.mjs';
const keep=new Array(1024);
for(const sz of [8,24,64,256,4096]){
 bench(`new Uint8Array(${sz})`, n=>{for(let i=0;i<n;i++)keep[i&1023]=new Uint8Array(sz);return keep},3e5);
 bench(`new Array(${sz}) + fill bytes`, n=>{for(let i=0;i<n;i++){const a=new Array(sz);for(let j=0;j<sz;j++)a[j]=65;keep[i&1023]=a}return keep},sz>1000?2e4:3e5);
 bench(`[] push ${sz} bytes`, n=>{for(let i=0;i<n;i++){const a=[];for(let j=0;j<sz;j++)a.push(65);keep[i&1023]=a}return keep},sz>1000?2e4:3e5);
 const pool=new Uint8Array(1<<20);let top=0;
 bench(`arena bump(${sz}) {b,o} + fill`, n=>{for(let i=0;i<n;i++){if(top+sz>(1<<20))top=0;const o=top;top+=sz;for(let j=0;j<sz;j++)pool[o+j]=65;keep[i&1023]={b:pool,o}}return keep},sz>1000?2e4:3e5);
}
// String building: label = adj+" "+col+" "+noun then read back as JS string
const A='expensive',C='yellow',N='sandwich',SP=' ';
const enc=new TextEncoder(),dec=new TextDecoder();
const lit=s=>({b:enc.encode(s),o:0,n:s.length,js:s});
const la=lit(A),lc=lit(C),ln=lit(N),ls=lit(SP);
bench('label: JS concat (rope)', n=>{let t=0;for(let i=0;i<n;i++){const s=A+SP+C+SP+N;keep[i&1023]=s;t+=s.length}return t},1e6);
bench('label: JS concat + flatten', n=>{let t=0;for(let i=0;i<n;i++){const s=A+SP+C+SP+N;t+=s.charCodeAt(s.length-1);keep[i&1023]=s}return t},1e6);
function push(v,s){const b=s.b,o=s.o,n=s.n;let l=v.n;for(let j=0;j<n;j++)v.b[l+j]=b[o+j];v.n=l+n}
bench('label: Uint8Array(cap) + byte-loop pushes', n=>{for(let i=0;i<n;i++){const v={b:new Uint8Array(25),n:0};push(v,la);push(v,ls);push(v,lc);push(v,ls);push(v,ln);keep[i&1023]=v}return keep},1e6);
bench('label: plain Array + byte-loop pushes', n=>{for(let i=0;i<n;i++){const v={b:[],n:0};push(v,la);push(v,ls);push(v,lc);push(v,ls);push(v,ln);keep[i&1023]=v}return keep},1e6);
const pool=new Uint8Array(1<<20);let top=0;
function push2(v,s){const b=s.b,o=s.o,n=s.n;let l=v.o+v.n;for(let j=0;j<n;j++)v.b[l+j]=b[o+j];v.n+=n}
bench('label: arena + byte-loop pushes', n=>{for(let i=0;i<n;i++){if(top+32>1<<20)top=0;const v={b:pool,o:top,n:0};top+=32;push2(v,la);push2(v,ls);push2(v,lc);push2(v,ls);push2(v,ln);keep[i&1023]=v}return keep},1e6);
const bytes=enc.encode('expensive yellow sandwich');const arrb=[...bytes];
bench('decode 25B: TextDecoder', n=>{let t=0;for(let i=0;i<n;i++)t+=dec.decode(bytes).length;return t},5e5);
bench('decode 25B: String.fromCharCode.apply (ASCII)', n=>{let t=0;for(let i=0;i<n;i++)t+=String.fromCharCode.apply(null,bytes).length;return t},5e5);
bench('decode 25B: += fromCharCode loop', n=>{let t=0;for(let i=0;i<n;i++){let s='';for(let j=0;j<25;j++)s+=String.fromCharCode(bytes[j]);t+=s.length}return t},5e5);
bench('encode 25B: TextEncoder.encode', n=>{let t=0;for(let i=0;i<n;i++)t+=enc.encode(A+C+N).length;return t},5e5);
bench('encode 25B: charCodeAt loop into arena', n=>{let t=0;const s=A+C+N;for(let i=0;i<n;i++){for(let j=0;j<s.length;j++)pool[j]=s.charCodeAt(j);t+=pool[3]}return t},5e5);
