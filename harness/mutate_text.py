"""Breaks the two-form string in the runtime, one way at a time; tests/forms.rs must notice each."""
import subprocess, os, shutil
src = open("build/out/rt.js").read(); prog = open("build/out/forms.js").read()
d = "build/mut"; os.makedirs(d, exist_ok=True); open(d + "/forms.js", "w").write(prog); shutil.copy("build/package.json", d + "/package.json")
def run():
    r = subprocess.run(["node", d + "/forms.js"], capture_output=True, text=True); return r.returncode, r.stdout
open(d + "/rt.js", "w").write(src); good = run(); assert good[0] == 0
M = [("      this._b = b;\n      this.js = null;", "      this._b = b;"), ("c < 2048 ||", "c < 1024 ||"), ("v._n + s.len : -1;", "v._n : -1;"), ('this.js = ""; this._b = null; this._n = 0; return; }', "this._n = 0; return; }"),
     ("t._b = this._b; t._n = this._n; return t;", "t._n = 0; return t;"), ("if (this.cap > b.length) {", "if (false) {"), ("v._b === null) {\n    const n", "true) {\n    const n"), ("s.js !== null ? new Text(s.js) :", "true ? new Text(s.js) :"),
     ("return a.js === c.js;", "return a.js.length === c.js.length;"), ("c < 65536 ? 3 : 4; return; }", "c < 65536 ? 3 : 3; return; }"), ("this._n = o._n; } else", "this._n = -1; this._b = this._b; } else")]
miss = 0
for a, b in M:
    assert src.count(a) == 1, (a, src.count(a))
    open(d + "/rt.js", "w").write(src.replace(a, b)); r = run()
    ok = r != good; miss += not ok; print("caught" if ok else "MISSED", a[:60])
print(miss, "missed")
