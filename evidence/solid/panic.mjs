import { JSDOM } from 'jsdom';
const d=new JSDOM('<body></body>'); globalThis.document=d.window.document; globalThis.window=d.window; globalThis.Node=d.window.Node;
const { createRoot, createErrorBoundary, createSignal, createRenderEffect, onCleanup, flush } = await import('./node_modules/solid-js/dist/solid.js');
const log=(...a)=>console.log(...a);
class RustPanic extends Error{}
// Emitted shape of a Rust component under panic=unwind: JS exception + try/finally for observable drops.
function Guard(name){ return { drop(){ log('   drop',name) } } }
function cart(){ const g=Guard('RefMut'); try { throw new RustPanic('boom') } finally { g.drop() } }
createRoot(()=>{
  const v=createErrorBoundary(()=>cart(), (e)=>'FALLBACK '+(typeof e==='function'?e():e).message);
  let out; createRenderEffect(()=>{let x=v; while(typeof x==='function')x=x(); return x}, x=>{out=x});
  flush(); log('A. render panic through Solid ->', out);
});
// panic in an event handler: does anything catch it?
let escaped=null; d.window.addEventListener('error',e=>{escaped=e.error?.message; e.preventDefault()});
createRoot(()=>{ createErrorBoundary(()=>{ const b=document.createElement('button'); b.addEventListener('click',()=>cart()); document.body.append(b); b.click(); return b},()=>log('boundary caught handler'))(); });
log('B. handler panic -> reached window.onerror:', escaped);
// cleanup: a Rust value with Drop owned by a Solid owner
const dispose=createRoot(dp=>{ const g=Guard('socket'); onCleanup(()=>g.drop()); return dp});
log('C. dispose:'); dispose(); flush();
// JS throw/unwind through Solid in a memo/effect
process.exit(0)
