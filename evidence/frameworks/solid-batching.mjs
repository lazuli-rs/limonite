import { createSignal, flush } from './node_modules/solid-js/dist/solid.js';
import { createRoot } from './node_modules/solid-js/dist/solid.js';
const [c, set] = createRoot(() => createSignal(0));
set(1); console.log("Solid 2: read right after set(1):", c());
set(c() + 1); console.log("then set(c()+1), read:", c()); flush(); console.log("after flush:", c());
set(c() + 1); set(c() + 1); flush(); console.log("set(c()+1) twice then flush:", c());
set((x) => x + 1); set((x) => x + 1); flush(); console.log("set(x=>x+1) twice then flush:", c());
