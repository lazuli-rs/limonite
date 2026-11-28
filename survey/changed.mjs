// Whether the survey's results changed in substance since the last commit: some test's outcome, a crate's count, or
// its problem (not only the Limonite version and the date each result records). Prints what changed; exit 0 when
// something did, 1 when nothing did (the survey workflow proposes results only then).
//   node survey/changed.mjs
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
const here = path.dirname(new URL(import.meta.url).pathname), dir = path.join(here, "results");
const substance = (r) => r && JSON.stringify({ ...r, limonite: undefined, date: undefined });
const committed = (f) => { try { return JSON.parse(execFileSync("git", ["show", `HEAD:survey/results/${f}`], { cwd: here, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] })) } catch { return null } };
const changed = [];
for (const f of fs.readdirSync(dir).filter((f) => f.endsWith(".json")).sort()) {
  const now = JSON.parse(fs.readFileSync(path.join(dir, f), "utf8")), before = committed(f);
  if (substance(now) === substance(before)) continue;
  const what = !before ? "new" : now.same !== before.same || now.native !== before.native ? `${before.same} of ${before.native} -> ${now.same} of ${now.native}` : now.problem !== before.problem ? "its problem changed" : "which tests differ changed";
  changed.push(`${now.crate}: ${what}`);
}
console.log(changed.length ? changed.join("\n") : "no outcome changed");
process.exit(changed.length ? 0 : 1);
