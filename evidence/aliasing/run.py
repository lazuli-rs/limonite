import os, re, subprocess, sys

crate = sys.argv[1]
src = open(os.path.join(crate, "src/lib.rs")).read()
tests = re.findall(r"fn (a\d+_[a-z_]+)", src)
base = ["cargo", "+nightly-2026-11-24", "miri"]
target = ["--target", "i686-unknown-linux-gnu"]

subprocess.run(base + ["setup"] + target, cwd=crate, capture_output=True)

def run(flags, test):
    env = dict(os.environ, MIRIFLAGS=flags)
    r = subprocess.run(base + ["test"] + target + ["-q", "--", "--exact", test],
                       cwd=crate, env=env, capture_output=True, text=True)
    out = r.stdout + r.stderr
    if r.returncode == 0 and "1 passed" in out:
        return "ok"
    if "Undefined Behavior" in out:
        return "UB"
    if "panicked" in out:
        return "PANIC"
    m = re.search(r"error.{0,70}", out)
    return "ERR " + (m.group(0) if m else "?")

print(f"{'test':36} {'stacked':10} tree")
for t in tests:
    print(f"{t:36} {run('', t):10} {run('-Zmiri-tree-borrows', t)}", flush=True)
