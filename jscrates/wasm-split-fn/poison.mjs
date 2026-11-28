// After `limonite build`: runs main with WASM_SPLIT_PANIC=1, whose last call panics inside wasm, and checks that JS sees what a panic
// in JS code gives (rt.js): a RustPanic with Rust's message and location, the program poisoned once
// (onRustPoisoned), and Rust code refused afterwards (RustPoisoned).
import { onRustPoisoned, RustPanic } from "./target/js/rt.js";
const seen = [];
onRustPoisoned((p) => seen.push(`onRustPoisoned: ${p instanceof RustPanic ? "RustPanic" : "?"}: ${p.message.replaceAll("\n", " | ")}`));
process.on("uncaughtException", (e) => seen.push(`thrown to JS: ${e.constructor.name}: ${e.message.split("\n").slice(0, 2).join(" | ")}`));
process.env.WASM_SPLIT_PANIC = "1";
const { setTimeout: later } = await import("node:timers/promises");
await import("./target/js/wasm-split-fn.js");
await later(300);
console.log(seen.join("\n"));
const ok = seen.length === 3 && seen[0].startsWith("onRustPoisoned: RustPanic: panicked at src/lib.rs:") && seen[0].includes("histogram: values must be finite, got NaN")
  && seen[1].startsWith("thrown to JS: RustPanic: panicked at src/lib.rs:") && seen[2].startsWith("thrown to JS: RustPoisoned: Rust code panicked earlier");
console.log(ok ? "poison: a wasm panic poisons the program as a JS panic does" : "poison: unexpected");
process.exit(ok ? 0 : 1);
