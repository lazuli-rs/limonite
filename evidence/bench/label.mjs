import {bench} from './lib.mjs';
import {readFileSync} from 'node:fs';
// Reimplements the spike's str_bytes (shim.js:820-830) verbatim in behaviour, and drives it with the
// benchmark's real literal tables, to estimate how much of 4.6ms / ~2000 rows is string encoding.
const rt={_strBytes:[{},{},{},{}],_strBytesNext:0,_encoder:new TextEncoder()};
function str_bytes(s){const memo=rt._strBytes;for(let i=0;i<memo.length;i++)if(memo[i].s===s)return memo[i].r;
 const bytes=Array.prototype.slice.call(rt._encoder.encode(s));const r={buf:bytes,off:0,len:bytes.length};memo[rt._strBytesNext]={s,r};rt._strBytesNext=(rt._strBytesNext+1)%4;return r}
const adj=["pretty","large","big","small","tall","short","long","handsome","plain","quaint","clean","elegant","easy","angry","crazy","helpful","mushy","odd","unsightly","adorable","important","inexpensive","cheap","expensive","fancy"],col=["red","yellow","blue","green","pink","brown","purple","brown","white","black","orange"],noun=["table","chair","house","bbq","desk","car","pony","cookie","sandwich","burger","pizza","mouse","keyboard"];
let seed=1;const R=n=>{seed=(Math.imul(seed,1103515245)+12345)>>>0;return (seed>>>8)%n};
const keep=new Array(1024);
function push(v,s){const r=str_bytes(s);for(let j=0;j<r.len;j++)v.buf[v.len+j]=r.buf[r.off+j];v.len+=r.len}
bench('one row label, spike string model (encode literals)',n=>{for(let i=0;i<n;i++){const v={buf:[],len:0};push(v,adj[R(25)]);v.buf[v.len++]=32;push(v,col[R(11)]);v.buf[v.len++]=32;push(v,noun[R(13)]);keep[i&1023]=v}return keep},1e5);
const enc=new TextEncoder(),L=t=>t.map(s=>({b:enc.encode(s),o:0,n:s.length}));const a2=L(adj),c2=L(col),n2=L(noun);
function push2(v,s){const b=s.b;for(let j=0;j<s.n;j++)v.b[v.n+j]=b[s.o+j];v.n+=s.n}
bench('one row label, pre-encoded Uint8Array literals',n=>{for(let i=0;i<n;i++){const v={b:new Uint8Array(32),n:0};push2(v,a2[R(25)]);v.b[v.n++]=32;push2(v,c2[R(11)]);v.b[v.n++]=32;push2(v,n2[R(13)]);keep[i&1023]=v}return keep},1e6);
bench('one row label, JS strings (Melange)',n=>{for(let i=0;i<n;i++){keep[i&1023]=adj[R(25)]+" "+col[R(11)]+" "+noun[R(13)]}return keep},1e6);
