// Runs each aliasing test from the design phase as its own program.
import fs from "node:fs"; import path from "node:path"; import { ROOT, compileJs, runJs } from "./lib.mjs";
const src = fs.readFileSync(path.join(ROOT, "evidence/aliasing/src/lib.rs"), "utf8");
const tests = [...src.matchAll(/^#\[test\] fn (a\d+_\w+)\(\)(\{.*\})\s*$/gm)], head = src.slice(0, src.indexOf("#[test]"));
const ub = { a4: "UB", a8: "UB", a14: "UB" }, sb = { a1: 1, a2: 1, a11: 1 };
let bad = 0; const dir = path.join(ROOT, "build/alias"); fs.mkdirSync(dir, { recursive: true });
for (const [, name, body] of tests) {
  const f = path.join(dir, name + ".rs"), out = path.join(dir, name + ".js"); fs.writeFileSync(f, `${head}\nfn ${name}()${body}\nfn main() { ${name}(); println!("passed"); }\n`);
  const c = compileJs(f, out); const r = c.kind === "ok" ? runJs(out) : null;
  const key = name.split("_")[0];
  const res = !r ? "did not compile: " + c.err.slice(0, 200) : r.out === "passed\n" && r.code === 0 ? "passes" : /panicked/.test(r.err) ? "WRONG ANSWER: " + /panicked[^]*?\n([^\n]*)/.exec(r.err)[1] : "refuses: " + (/Error: ([^\n]*)/.exec(r.err)?.[1] ?? r.err.slice(0, 100));
  const status = ub[key] ? "undefined behavior, not counted" : sb[key] ? "only legal under Tree Borrows" : "legal";
  if (!ub[key] && res.startsWith("WRONG")) bad++;
  console.log(`${name.padEnd(36)} ${status.padEnd(32)} ${res}`);
}
console.log(bad, "silent or wrong results");
