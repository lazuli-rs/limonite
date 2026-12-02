// minified sizes of the four functions: Floating UI's, the hand-lowered, and Limonite's current output (each Rust
// function's pieces: closures, its future class, its poll function, its export shim)
import fs from "node:fs"; import { spawnSync } from "node:child_process"; import zlib from "node:zlib";
const grab = (src, name) => {
  const m = new RegExp(`^(?:export )?(?:async function|function|class|var|const|let) ${name.replace(/\$/g, "\\$")}\\b`, "m").exec(src);
  if (!m) throw new Error("no " + name);
  // past the name, an `= `, `async`, the parameter list and `=>`; then the body, by bracket depth
  let i = m.index + m[0].length;
  const ws = () => { while (/\s/.test(src[i])) i++; };
  const bal = () => { let d = 0; for (; i < src.length; i++) { const c = src[i]; if ("({[".includes(c)) d++; else if (")}]".includes(c) && --d === 0) { i++; return; } } };
  ws(); if (src[i] === "=") { i++; ws(); if (!"({".includes(src[i]) && !src.startsWith("async", i)) { i = src.indexOf(";", i) + 1; return src.slice(m.index, i).replace(/^export /, ""); } } if (src.startsWith("async", i)) { i += 5; ws(); }
  if (src[i] === "(") { bal(); ws(); } if (src.startsWith("=>", i)) { i += 2; ws(); }
  while (!"({".includes(src[i])) i++;
  bal(); if (src[i] === ";") i++;
  return src.slice(m.index, i).replace(/^export /, "");
};
const min = (text) => { const r = spawnSync("npx", ["--yes", "esbuild", "--minify", "--loader=js"], { input: text, encoding: "utf8" }); if (r.status) throw new Error(r.stderr); return r.stdout; };
const size = (text) => { const m = min(text); return [m.length, zlib.brotliCompressSync(m).length]; };
const ref = fs.readFileSync("ref-core-plain.mjs", "utf8"), low = fs.readFileSync("ideal/lowered.mjs", "utf8"), out = fs.readFileSync("port-fui/target/js/port_fui.js", "utf8");
const g = JSON.parse(fs.readFileSync("port-fui/target/js-size/port_fui.graph.json", "utf8"));
const ours = (re, extra) => Object.entries(g.fns).filter(([n, f]) => re.test(f.path ?? "") || extra.includes(n)).map(([n]) => n).filter((n) => { try { grab(out, n); return true; } catch { return false; } });
const groups = [
  ["detectOverflow", ["detectOverflow"], ["detectOverflow"], ours(/core::detect(Overflow|_overflow)/, ["detectOverflow$future", "drop$detectOverflow$future", "limonite_export_detectOverflow", "detectOverflow"])],
  ["flip (and its fn)", ["flip"], ["flip", "flipFn"], ours(/middleware::flip|core::flip/, ["fn$future$3", "flip", "limonite_export_flip"])],
  ["computePosition", ["computePosition"], ["computePosition", "MAX_RESET_COUNT"], ours(/compute_position::compute|compute_position::coords/, ["compute$future", "computePosition", "limonite_export_computePosition"])],
  ["getOppositePlacement, getAlignmentSides", ["getOppositePlacement", "getAlignmentSides"], ["getOppositePlacement", "getAlignmentSides"], ["getOppositePlacement", "getAlignmentSides"]],
];
const kb = ([m, b]) => `${(m / 1024).toFixed(1).padStart(5)} KB (${(b / 1024).toFixed(1)} br)`;
console.log("".padEnd(42), "Floating UI".padEnd(20), "hand-lowered".padEnd(20), "Limonite now");
const tot = [[0, 0], [0, 0], [0, 0]];
for (const [label, r, l, o] of groups) {
  const s = [size(r.map((n) => grab(ref, n)).join("\n")), size(l.map((n) => grab(low, n)).join("\n")), size(o.map((n) => grab(out, n)).join("\n"))];
  s.forEach((x, i) => { tot[i][0] += x[0]; tot[i][1] += x[1]; });
  console.log(label.padEnd(42), kb(s[0]).padEnd(20), kb(s[1]).padEnd(20), kb(s[2]), `  (${o.length} pieces)`);
}
console.log("total".padEnd(42), kb(tot[0]).padEnd(20), kb(tot[1]).padEnd(20), kb(tot[2]));
