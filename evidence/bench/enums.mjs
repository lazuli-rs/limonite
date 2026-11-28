import {bench} from './lib.mjs';
const keep=new Array(1024);
const K=4096;
// Option<i32>
const on=Array.from({length:K},(_,i)=>i%3?i:null), ot=on.map(x=>x===null?{TAG:'None'}:{TAG:'Some',_0:x}), of=on.map(x=>x===null?{$:0,_0:undefined}:{$:1,_0:x});
bench('Option<i32> sum: nullable', n=>{let s=0;for(let i=0;i<n;i++){const x=on[i&(K-1)];if(x!==null)s=(s+x)|0}return s},2e7);
bench('Option<i32> sum: {TAG:"Some"} 2 shapes', n=>{let s=0;for(let i=0;i<n;i++){const x=ot[i&(K-1)];switch(x.TAG){case 'None':break;case 'Some':s=(s+x._0)|0}}return s},2e7);
bench('Option<i32> sum: {$,_0} 1 shape', n=>{let s=0;for(let i=0;i<n;i++){const x=of[i&(K-1)];if(x.$===1)s=(s+x._0)|0}return s},2e7);
bench('Option<i32> build+store: nullable', n=>{for(let i=0;i<n;i++)keep[i&1023]=i&1?i:null;return keep},2e7);
bench('Option<i32> build+store: object', n=>{for(let i=0;i<n;i++)keep[i&1023]=i&1?{$:1,_0:i}:{$:0,_0:undefined};return keep},2e7);
// 6-variant enum
const mkP=[i=>({$:0,r:i}),i=>({$:1,w:i,h:i}),i=>({$:2,a:i,b:i,c:i}),i=>({$:3}),i=>({$:4,q:i}),i=>({$:5,z:i,y:i})];
const mkM=[(i)=>({$:0,_0:i,_1:undefined,_2:undefined}),(i)=>({$:1,_0:i,_1:i,_2:undefined}),i=>({$:2,_0:i,_1:i,_2:i}),i=>({$:3,_0:undefined,_1:undefined,_2:undefined}),i=>({$:4,_0:i,_1:undefined,_2:undefined}),i=>({$:5,_0:i,_1:i,_2:undefined})];
const mkS=[i=>({TAG:"Circle",r:i}),i=>({TAG:"Rect",w:i,h:i}),i=>({TAG:"Tri",a:i,b:i,c:i}),i=>({TAG:"Nil"}),i=>({TAG:"Q",q:i}),i=>({TAG:"Z",z:i,y:i})];
const vp=Array.from({length:K},(_,i)=>mkP[(i*7+(i>>3))%6](i)),vm=Array.from({length:K},(_,i)=>mkM[(i*7+(i>>3))%6](i)),vs=Array.from({length:K},(_,i)=>mkS[(i*7+(i>>3))%6](i));
const mp=s=>{switch(s.$){case 0:return s.r;case 1:return s.w+s.h;case 2:return s.a+s.b+s.c;case 3:return 0;case 4:return s.q;default:return s.z+s.y}};
const mm=s=>{switch(s.$){case 0:return s._0;case 1:return s._0+s._1;case 2:return s._0+s._1+s._2;case 3:return 0;case 4:return s._0;default:return s._0+s._1}};
const ms=s=>{switch(s.TAG){case "Circle":return s.r;case "Rect":return s.w+s.h;case "Tri":return s.a+s.b+s.c;case "Nil":return 0;case "Q":return s.q;default:return s.z+s.y}};
bench('6-variant match: per-variant shapes, int tag', n=>{let s=0;for(let i=0;i<n;i++)s=(s+mp(vp[i&(K-1)]))|0;return s},1e7);
bench('6-variant match: one shape, int tag', n=>{let s=0;for(let i=0;i<n;i++)s=(s+mm(vm[i&(K-1)]))|0;return s},1e7);
bench('6-variant match: per-variant shapes, string tag', n=>{let s=0;for(let i=0;i<n;i++)s=(s+ms(vs[i&(K-1)]))|0;return s},1e7);
// overwrite in place
const tgt={x:1,y:2,z:3,w:4},src={x:5,y:6,z:7,w:8};
bench('overwrite 4 fields: Object.assign', n=>{for(let i=0;i<n;i++)Object.assign(tgt,src);return tgt.x},2e6);
bench('overwrite 4 fields: emitted copy fn', n=>{const c=(a,b)=>{a.x=b.x;a.y=b.y;a.z=b.z;a.w=b.w};for(let i=0;i<n;i++)c(tgt,src);return tgt.x},2e7);
bench('overwrite: delete keys+assign (__rt.overwrite style)', n=>{for(let i=0;i<n;i++){for(const k in tgt)delete tgt[k];Object.assign(tgt,src)}return tgt.x},2e5);
bench('clone: {...o}', n=>{for(let i=0;i<n;i++)keep[i&1023]={...src};return keep},5e6);
bench('clone: emitted literal', n=>{for(let i=0;i<n;i++)keep[i&1023]={x:src.x,y:src.y,z:src.z,w:src.w};return keep},5e6);
// WeakMap/Map for mixed blocks
const m=new Map();for(let i=0;i<4096;i++)m.set(i*4,i);
bench('mixed block cell read: Map<off,value>', n=>{let s=0;for(let i=0;i<n;i++)s=(s+m.get((i&4095)*4))|0;return s},5e6);
const wm=new WeakMap();const objs=Array.from({length:1024},()=>({}));objs.forEach((o,i)=>wm.set(o,i));
bench('WeakMap.get side-table', n=>{let s=0;for(let i=0;i<n;i++)s=(s+wm.get(objs[i&1023]))|0;return s},5e6);
