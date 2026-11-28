import { createSignal, createMemo, createRoot, createRenderEffect, createStore, flush, isWrappable, createErrorBoundary, Errored, createComponent, markRaw } from './node_modules/solid-js/dist/solid.js';
const log=(...a)=>console.log(...a);
class Point{constructor(x,y){this.x=x;this.y=y}}          // how we emit a Rust struct
log('isWrappable(class instance)', isWrappable(new Point(1,2)), ' plain', isWrappable({x:1}));

// 1. in-place write keeps identity -> does a signal notice?
createRoot(()=>{
  const [p,setP]=createSignal(new Point(1,2)); let runs=0;
  createRenderEffect(()=>p().x, v=>{runs++; log('  default equals saw x =',v)});
  flush();
  setP(q=>{q.x=99; return q}); flush();
  log('1. in-place update, default equals: effect runs =',runs);
});
createRoot(()=>{
  const [p,setP]=createSignal(new Point(1,2),{equals:false}); let runs=0;
  createRenderEffect(()=>({v:p().x}), v=>{runs++;});
  flush(); setP(q=>{q.x=99; return q}); flush();
  log('2. in-place update, equals:false : effect runs =',runs);
});
// 3. store wrapping an emitted class instance
createRoot(()=>{
  const pt=new Point(1,2);
  const [s,setS]=createStore({pt}); let runs=0;
  createRenderEffect(()=>s.pt.x, v=>{runs++});
  flush();
  setS(d=>{d.pt.x=5}); flush();
  log('3. store: runs =',runs,' proxy===original?', s.pt===pt, ' original.x =',pt.x,' store.x =',s.pt.x, ' instanceof', s.pt instanceof Point);
});
// 4. typed-array field (how Vec<u8>/Vec<i32> is stored)
createRoot(()=>{
  const arr=new Int32Array([1,2]);
  const [s,setS]=createStore({arr}); let runs=0;
  createRenderEffect(()=>s.arr[0], v=>{runs++});
  flush(); try{ setS(d=>{d.arr[0]=7}); flush(); }catch(e){log('  threw',e.message)}
  log('4. typed array in store: runs =',runs,' value',s.arr[0]);
});
