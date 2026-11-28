// The harness must reject each of these, or a green run proves nothing.
import fs from "node:fs";
import path from "node:path";
import { spawnSync } from "node:child_process";
import { ROOT, oracle, runJs, compileJs, compare } from "./lib.mjs";
const dir = path.join(ROOT, "build/selfcheck"); fs.mkdirSync(dir, { recursive: true });
const w = (n, s) => { const p = path.join(dir, n); fs.writeFileSync(p, s); return p; };
const ok = oracle(w("sc_ok.rs", 'fn main(){println!("hi")}')), pan = oracle(w("sc_panic.rs", 'fn main(){println!("hi");let v:Vec<i32>=vec![];println!("{}",v[std::hint::black_box(3)])}')), empty = oracle(w("sc_empty.rs", "fn main(){}"));
const js = (n, s, t) => runJs(w(n, s), t);
const cases = {
  "wrong value": compare(ok, js("a.js", 'console.log("ho")')),
  "swallowed panic": compare(pan, js("b.js", 'console.log("hi")')),
  "panic with wrong message": compare(pan, js("c.js", 'console.log("hi");console.error("thread main panicked at sc_panic.rs:1:1:\\nnope\\n");process.exitCode=101')),
  "JS syntax error": compare(ok, js("d.js", "console.log(")),
  "missing function": compare(ok, js("e.js", 'console.log("hi");missing()')),
  "empty output": compare(ok, js("f.js", "")),
  "oracle prints nothing": compare(empty, js("g.js", "")),
  "timeout": compare(ok, js("h.js", 'console.log("hi");for(;;);', 1500)),
  "Rust compile error": compare(ok, compileJs(w("sc_bad.rs", "fn main(){ x }"), path.join(dir, "bad.js"))),
  "extra output": compare(ok, js("i.js", 'console.log("hi");console.log("hi")')),
};
let bad = 0;
for (const [k, v] of Object.entries(cases)) { if (v.length === 0) bad++; console.log(v.length ? "rejected " : "ACCEPTED ", k); }
const pos = compare(ok, js("j.js", 'console.log("hi")')); if (pos.length) { bad++; console.log("a correct run was rejected", pos); } else console.log("accepted  a correct run");
const none = spawnSync("node", [path.join(ROOT, "harness/run.mjs"), "no_such_test_name"]); if (none.status === 0) { bad++; console.log("ACCEPTED  a run with no tests"); } else console.log("rejected  a run with no tests");
process.exit(bad ? 1 : 0);
