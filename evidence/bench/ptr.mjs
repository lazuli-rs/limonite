import {bench} from './lib.mjs';
const N=1000;
const arr=Array.from({length:N},(_,i)=>i), ta=Int32Array.from(arr);
// slice sums
const sl={b:arr,o:0,n:N}, st={b:ta,o:0,n:N};
bench('sum raw array (baseline)', n=>{let s=0;for(let k=0;k<n;k+=N){for(let i=0;i<N;i++)s=(s+arr[i])|0}return s},2e7);
bench('sum slice {b,o,n} Array, bounds checked', n=>{let s=0;for(let k=0;k<n;k+=N){const x=sl;for(let i=0;i<x.n;i++){if(i>=x.n)throw 1;s=(s+x.b[x.o+i])|0}}return s},2e7);
bench('sum slice {b,o,n} Int32Array', n=>{let s=0;for(let k=0;k<n;k+=N){const x=st;for(let i=0;i<x.n;i++){if(i>=x.n)throw 1;s=(s+x.b[x.o+i])|0}}return s},2e7);
// slice::Iter with ptr/end records
class P{constructor(b,o){this.b=b;this.o=o} get v(){return this.b[this.o]} set v(x){this.b[this.o]=x} add(n){return new P(this.b,this.o+n)}}
bench('iter ptr!=end, record per step {b,o} literal', n=>{let s=0;for(let k=0;k<n;k+=N){let it={p:{b:ta,o:0},e:{b:ta,o:N}};for(;;){if(it.p.b===it.e.b&&it.p.o===it.e.o)break;const c=it.p;it.p={b:c.b,o:c.o+1};s=(s+c.b[c.o])|0}}return s},2e7);
bench('iter ptr!=end, class P, .add(1).v', n=>{let s=0;for(let k=0;k<n;k+=N){let it={p:new P(ta,0),e:new P(ta,N)};for(;;){if(it.p.b===it.e.b&&it.p.o===it.e.o)break;const c=it.p;it.p=c.add(1);s=(s+c.v)|0}}return s},2e7);
// deref polymorphism: &mut i32 pointing at array elem / boxed local / obj field
function incBO(p){p.b[p.o]=(p.b[p.o]+1)|0}
class Cell{constructor(v){this.v=v}}
class FX{constructor(b){this.b=b} get v(){return this.b.x} set v(x){this.b.x=x}}
class FY{constructor(b){this.b=b} get v(){return this.b.y} set v(x){this.b.y=x}}
function incV(p){p.v=(p.v+1)|0}
const o1={x:1,y:2},o2={z:0,y:1,x:2};
const mkBO=[()=>({b:arr,o:3}),()=>({b:[1],o:0}),()=>({b:o1,o:'x'}),()=>({b:o2,o:'y'}),()=>({b:ta,o:3})];
const mkV=[()=>new P(arr,3),()=>new Cell(1),()=>new FX(o1),()=>new FY(o2),()=>new P(ta,3)];
function run(mk,f,ids){const m=ids.map(i=>mk[i]);const L=m.length;return n=>{for(let k=0;k<n;k++)f(m[k%L]());return o1.x}}
// fresh function copies so ICs are isolated
const copy=(src)=>new Function('return '+src)();
bench('&mut i32 {b,o}: only Array elems', run(mkBO,copy(incBO.toString()),[0]),5e6);
bench('&mut i32 {b,o}: elem+box', run(mkBO,copy(incBO.toString()),[0,1]),5e6);
bench('&mut i32 {b,o}: elem+box+field x+field y+typed', run(mkBO,copy(incBO.toString()),[0,1,2,3,4]),5e6);
bench('&mut i32 .v: only elems', run(mkV,copy(incV.toString()),[0]),5e6);
bench('&mut i32 .v: elem+cell', run(mkV,copy(incV.toString()),[0,1]),5e6);
bench('&mut i32 .v: elem+cell+fx+fy', run(mkV,copy(incV.toString()),[0,1,2,3]),5e6);
bench('&mut i32 .v: elem+cell+fx+fy+typed', run(mkV,copy(incV.toString()),[0,1,2,3,4]),5e6);
// Proxy view
const prox=new Proxy(ta,{get:(t,k)=>t[k],set:(t,k,v)=>{t[k]=v;return true}});
bench('sum via Proxy view', n=>{let s=0;for(let k=0;k<n;k+=N){for(let i=0;i<N;i++)s=(s+prox[i])|0}return s},2e6);
class Pun{constructor(b,o){this.b=b;this.o=o} get v(){const w=this.b[this.o>>2];return (w>>>((this.o&3)<<3))&255}}
bench('punned byte read via class getter', n=>{let s=0;for(let k=0;k<n;k+=N){for(let i=0;i<N;i++)s=(s+new Pun(arr,i).v)|0}return s},2e7);
// erased cast per access (Vec via Unique<u8>)
class Blk{constructor(a,k){this.a=a;this.k=k}}
class E{constructor(b,o){this.b=b;this.o=o}} // erased: block + byte off
const blk=new Blk(arr,7), er=new E(blk,0);
function cast(p,k,sh){const b=p.b; if(b.k===k) return new P(b.a,p.o>>sh); throw 1}
bench('Vec get: erased->typed cast each access', n=>{let s=0;for(let k=0;k<n;k+=N){for(let i=0;i<N;i++)s=(s+cast(er,7,2).add(i).v)|0}return s},2e7);
