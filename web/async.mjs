// Builds examples/async_card.rs, bundles it with Vite, and clicks through it in headless Chrome against a small server.
// The server answers /data?n=1 after 50 ms, /data?n=2 with a 500, and /data?n=3 after 10 ms.
import http from "node:http";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import zlib from "node:zlib";
import { spawn, spawnSync } from "node:child_process";
import { build } from "vite";
const root = path.resolve(import.meta.dirname, "..");
const dir = path.join(root, "web/tmp/async");
fs.mkdirSync(dir, { recursive: true });
const flags = ["+nightly-2026-11-24", "--edition", "2024", "-Awarnings", `-Zcodegen-backend=${root}/compiler/target/debug/librustc_codegen_js.dylib`, "--sysroot", `${root}/build/sysroot`,
  "--target", "wasm32-unknown-unknown", "-Copt-level=3", "-Cpanic=abort", "-Zub-checks=no", "-Zinline-mir-threshold=100", "-Zinline-mir-hint-threshold=300", "-Cstrip=symbols",
  "-L", `${root}/build/crates`, "--extern", `js=${root}/build/crates/libjs.rlib`, "--extern", `solid=${root}/build/crates/libsolid.rlib`, "examples/async_card.rs", "-o", path.join(dir, "main.wasm")];
const c = spawnSync("rustc", flags, { cwd: root, encoding: "utf8", env: { ...process.env, RUSTC_ICE: "0" } });
if (c.status !== 0) { console.error(c.stderr); process.exit(1); }
fs.copyFileSync(path.join(root, "runtime/rt.js"), path.join(dir, "rt.js"));
fs.writeFileSync(path.join(dir, "index.html"), '<!doctype html><body><script type="module" src="/main.js"></script></body>');
await build({ root: dir, logLevel: "error", build: { emptyOutDir: false, modulePreload: { polyfill: false }, rollupOptions: { output: { entryFileNames: "app.js" } } } });
const app = fs.readFileSync(path.join(dir, "dist/app.js"));
console.log(`bundle: ${app.length} bytes min, ${zlib.brotliCompressSync(app).length} brotli`);

const test = `
const w = (ms) => new Promise((r) => setTimeout(r, ms));
for (let i = 0; i < 100 && !document.querySelector("button"); i++) await w(30);
const log = [], d = document.querySelector(".card"), b = d.querySelector("button");
const snap = (s) => log.push(s + ": " + d.querySelector("p").textContent + " | " + (d.querySelector("em")?.textContent ?? "-"));
snap("start");
b.click(); await w(10); snap("clicked 1");
await w(120); snap("after 1");
b.click(); await w(60); snap("after 2");
b.click(); b.click(); await w(5); snap("clicked 3 and 4");
await w(120); snap("after 3 and 4");
await fetch("/result", { method: "POST", body: JSON.stringify(log) });
`;
const want = [
  "start: nothing yet | -",
  "clicked 1: nothing yet | Loading",
  "after 1: HELLO 1 | -",
  "after 2: failed: 500 Internal Server Error | -",
  "clicked 3 and 4: failed: 500 Internal Server Error | Loading",
  "after 3 and 4: HELLO 4 | -",
];
const got = await new Promise((resolve, reject) => {
  let chrome, err = "";
  const srv = http.createServer((q, r) => {
    const u = new URL(q.url, "http://x");
    if (u.pathname === "/result") { let s = ""; q.on("data", (x) => (s += x)); q.on("end", () => { r.end(); chrome.kill(); srv.close(); clearTimeout(t); resolve(JSON.parse(s)); }); return; }
    if (u.pathname === "/") { r.setHeader("content-type", "text/html; charset=utf-8"); r.end(`<!doctype html><meta charset=utf-8><body><script type=module src=/app.js></script><script type=module>${test}</script>`); return; }
    if (u.pathname === "/app.js") { r.setHeader("content-type", "text/javascript"); r.end(app); return; }
    if (u.pathname === "/data") { const n = +u.searchParams.get("n"); if (n === 2) { r.statusCode = 500; r.end(); return; } setTimeout(() => r.end("hello " + n), n === 1 ? 50 : n === 3 ? 60 : 10); return; }
    r.statusCode = 404; r.end();
  });
  const t = setTimeout(() => { chrome?.kill(); srv.close(); reject(new Error("no result: " + (err.match(/CONSOLE[^\n]*/g) ?? []).slice(0, 4).join(" | "))); }, 25000);
  srv.listen(0, "127.0.0.1", () => {
    chrome = spawn("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome", ["--headless=new", "--disable-gpu", "--no-first-run", "--enable-logging=stderr", "--user-data-dir=" + fs.mkdtempSync(path.join(os.tmpdir(), "async-")), `http://127.0.0.1:${srv.address().port}/`]);
    chrome.stderr.on("data", (x) => (err += x));
  });
});
let bad = 0;
for (let i = 0; i < Math.max(want.length, got.length); i++) { const ok = want[i] === got[i]; bad += !ok; console.log(`${ok ? "ok  " : "FAIL"} ${got[i] ?? "(missing)"}${ok ? "" : `\n     want ${want[i]}`}`); }
process.exit(bad ? 1 : 0);
