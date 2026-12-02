// lazuli-signals' Limonite output grouped by Rust module, each group minified alone (top-level names kept)
import fs from "node:fs"; import { spawnSync } from "node:child_process";
const s = fs.readFileSync("target/js/sigbench.js", "utf8"), g = JSON.parse(fs.readFileSync("target/js-size/sigbench.graph.json", "utf8"));
const text = new Map(); // name -> source text (functions and classes at the top level)
const re = /^(?:export )?(?:async function|function|class) ([\w$]+)/gm;
let m; const starts = [];
while ((m = re.exec(s))) starts.push([m[1], m.index]);
for (let k = 0; k < starts.length; k++) text.set(starts[k][0], s.slice(starts[k][1], k + 1 < starts.length ? starts[k + 1][1] : s.length));
const mod = (p) => { const x = /^(lazuli_signals::[a-z_]+(?:::[a-z_]+)?)/.exec(p ?? ""); if (x) return x[1].replace(/::core$/, "::core::?"); const c = /^([a-z_]+)::/.exec(p ?? ""); return c ? c[1] : "(other)"; };
const groups = new Map();
for (const [n, f] of Object.entries(g.fns)) { if (!text.has(n)) continue; const k = f.crate === "lazuli_signals" ? mod(f.path) : f.crate; (groups.get(k) ?? groups.set(k, []).get(k)).push(text.get(n)); }
const min = (t) => spawnSync("npx", ["--yes", "esbuild", "--minify", "--loader=js"], { input: t, encoding: "utf8", maxBuffer: 1 << 26 }).stdout.length;
const rows = [...groups].map(([k, ts]) => [k, min(ts.join("\n")), ts.length]).sort((a, b) => b[1] - a[1]);
for (const [k, b, n] of rows) console.log(String(b).padStart(7), String(n).padStart(4), "fns ", k);
console.log(String(rows.reduce((a, r) => a + r[1], 0)).padStart(7), "total");
