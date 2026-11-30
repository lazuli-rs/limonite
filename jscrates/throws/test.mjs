// T33 and T34 (docs/TORTURE.md): a panic with a RefMut live, and a JS exception through three Rust frames, with an
// infallible import and with a fallible one, as DESIGN.md 6 says: the fallible one is an Err, nothing poisoned; the
// infallible one and the panic poison, so every later call throws RustPoisoned. Each part poisons the module, and its
// state is the process's (a fresh instance in one process is not built), so T33 runs in a process of its own.
import { spawnSync } from "node:child_process";
import { onRustPoisoned } from "./target/js/rt.js";
const m = await import("./target/js/throws.js");
const t = (f) => { try { return `ok ${f()}`; } catch (e) { return `throws ${e?.constructor?.name}: ${String(e?.message ?? e).split("\n").slice(0, 2).join(" | ")}`; } };
onRustPoisoned((e) => console.log("onRustPoisoned:", e.constructor.name));
if (process.env.PART === "t33") {
  console.log("push", t(() => m.push(1)), t(() => m.push(2)), "len", t(m.len));
  console.log("panic", t(() => m.push(13)));
  console.log("after the panic", "len", t(m.len), "push", t(() => m.push(3)));
} else {
  const ok = () => 7, bad = () => { throw new TypeError("from JS"); };
  console.log("fallible ok", t(() => m.through_caught(ok)), "len", t(m.len));
  console.log("fallible throw", t(() => m.through_caught(bad)), "len", t(m.len));
  console.log("infallible ok", t(() => m.through(ok)), "len", t(m.len));
  console.log("infallible throw", t(() => m.through(bad)));
  console.log("after it", "len", t(m.len));
  console.log("-- T33, a fresh process");
  process.stdout.write(spawnSync(process.execPath, [new URL(import.meta.url).pathname], { env: { ...process.env, PART: "t33" }, encoding: "utf8" }).stdout);
}
