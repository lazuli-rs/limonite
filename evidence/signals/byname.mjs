// functions with the same name in Solid's bundle and lazuli-signals' output: each minified alone
import fs from "node:fs"; import { spawnSync } from "node:child_process";
const split = (s) => { const out = new Map(), re = /^(?:export )?(?:async function|function) ([\w$]+)\(/gm, st = []; let m; while ((m = re.exec(s))) st.push([m[1], m.index]); for (let k = 0; k < st.length; k++) out.set(st[k][0], s.slice(st[k][1], k + 1 < st.length ? st[k + 1][1] : s.length).replace(/\n(?:var|const|let|class) [\s\S]*$/, "")); return out; };
const sol = split(fs.readFileSync("solid-plain.js", "utf8")), laz = split(fs.readFileSync("sigbench/target/js/sigbench.js", "utf8"));
const min = (t) => spawnSync("npx", ["--yes", "esbuild", "--minify", "--loader=js"], { input: t, encoding: "utf8" }).stdout.length;
const rows = [];
for (const [n, t] of sol) if (laz.has(n)) rows.push([n, min(t), min(laz.get(n))]);
rows.sort((a, b) => (b[2] - b[1]) - (a[2] - a[1]));
let a = 0, b = 0; for (const [n, x, y] of rows) { a += x; b += y; }
console.log(`${rows.length} functions in both: Solid ${a} B, lazuli ${b} B (${(b / a).toFixed(1)}x)\nlargest differences:`);
for (const [n, x, y] of rows.slice(0, 16)) console.log(String(x).padStart(6), String(y).padStart(6), n);
console.log(`\nonly in Solid's bundle: ${[...sol.keys()].filter((n) => !laz.has(n)).length} functions`);
