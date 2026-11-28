// does each reactivity system accept Rust-style values: an object changed in place?
import { shallowRef, triggerRef, ref, effect, isReactive } from "vue";
class Point { constructor(x) { this.x = x } }
let n = 0; const p = shallowRef(new Point(1)); effect(() => { p.value.x; n++ });
p.value.x = 2; console.log("shallowRef, in place:", n); triggerRef(p); console.log("shallowRef + triggerRef:", n);
const r = ref(new Point(1)); let m = 0; effect(() => { r.value.x; m++ }); r.value.x = 5; console.log("ref (deep): runs", m, "proxied", isReactive(r.value));
