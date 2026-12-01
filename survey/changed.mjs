// Whether the survey's results changed in substance since the last commit: some test's outcome, a crate's count, or
// its problem (not only the Limonite version and the date each result records). Prints what changed; exit 0 when
// something did, 1 when nothing did (the survey workflow proposes results only then).
//   node survey/changed.mjs
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
const here = path.dirname(new URL(import.meta.url).pathname), dir = path.join(here, "results");
// (the differences in any order: the native runner's threads finish tests in a different order each run)
const byTest = (a, b) => (a.test < b.test ? -1 : a.test > b.test ? 1 : 0);
// (nor the machine it ran on: a result recorded on macOS and one from the workflow's Linux are the same when their
// outcomes are)
// (nor how many tests are of the host CPU's own code, nor which error a failing build happened to report first: only
// that it failed, the problem's kind)
const substance = (r) => r && JSON.stringify({ ...r, limonite: undefined, date: undefined, host: undefined, hostOnly: undefined, problem: r.problem?.split(":")[0], differences: r.differences && [...r.differences].sort(byTest) });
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
