// The split program: where its code went (the first module has none of the chunks' own code; each chunk has its
// function's), then the program itself (its output: expected.out)
import fs from "node:fs";
const dir = new URL("./target/js/", import.meta.url);
const read = (f) => fs.readFileSync(new URL(f, dir), "utf8");
const main = read("split-demo.js");
const chunks = fs.readdirSync(dir).filter((f) => f.startsWith("split-demo.") && f.endsWith(".js") && f !== "split-demo.js");
const where = (m) => [main.includes(m) ? "first" : null, ...chunks.filter((c) => read(c).includes(m))].filter(Boolean).join(" ");
const problems = [];
for (const m of ["MARKER_ONLY_A", "MARKER_ONLY_B", "MARKER_NESTED"]) { const w = where(m); if (w === "first" || w.split(" ").length !== 1) problems.push(`${m} is in: ${w || "nowhere"}`); }
if (chunks.length !== 4) problems.push(`${chunks.length} chunks: ${chunks.join(", ")}`);
if (/function shared\b/.test(chunks.map(read).join(""))) problems.push("shared() is in a chunk, not the first module");
if (problems.length) { console.error(problems.join("\n")); process.exit(1); }
await import(new URL("split-demo.js", dir));
