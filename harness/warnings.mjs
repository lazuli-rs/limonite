// node harness/warnings.mjs: the build-time warnings (compiler/src/warn.rs, module.rs `emit_warnings`). harness/warnings
// is built with `limonite build` in a folder of its own (outside the repository), and each line of expected.txt,
// `<line> <text>`, must be a `limonite:` warning at that line of src/main.rs; and there must be no other.
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
const ROOT = path.resolve(import.meta.dirname, "..");
const dir = fs.mkdtempSync(path.join(os.tmpdir(), "limonite-warnings-"));
fs.cpSync(path.join(ROOT, "harness/warnings"), dir, { recursive: true });
const r = spawnSync(process.execPath, [path.join(ROOT, "bin/limonite.mjs"), "build"], { cwd: dir, encoding: "utf8", timeout: 600000 });
const err = r.stderr ?? "";
// each warning: its text, then a ` --> src/main.rs:<line>:<col>` line
const got = [];
const ls = err.split("\n");
for (let i = 0; i < ls.length; i++) {
  const m = ls[i].match(/^warning: limonite: (.*)$/);
  if (!m) continue;
  const at = ls.slice(i + 1, i + 4).map((l) => l.match(/--> src\/main\.rs:(\d+):/)).find(Boolean);
  got.push({ line: at ? +at[1] : null, text: m[1] });
}
const want = fs.readFileSync(path.join(dir, "expected.txt"), "utf8").split("\n").filter(Boolean).map((l) => { const [n, ...t] = l.split(" "); return { line: +n, text: t.join(" ") }; });
const missing = want.filter((w) => !got.some((g) => g.line === w.line && g.text.startsWith(w.text)));
const extra = got.filter((g) => !want.some((w) => g.line === w.line && g.text.startsWith(w.text)));
fs.rmSync(dir, { recursive: true, force: true });
if (r.status !== 0) { console.log(err); console.log("warnings: the build failed"); process.exit(1); }
for (const m of missing) console.log(`missing: line ${m.line}: ${m.text}`);
for (const e of extra) console.log(`unexpected: line ${e.line}: ${e.text}`);
console.log(`${want.length - missing.length} of ${want.length} warnings as expected${extra.length ? `, ${extra.length} unexpected` : ""}`);
process.exit(missing.length || extra.length ? 1 : 0);
