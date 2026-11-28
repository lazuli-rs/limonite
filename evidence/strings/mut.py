import subprocess,os
src=open('rstr.js').read(); M=[("if (this.b !== null) this.pend += s","") ,("this.js = null; this.ascii = false; return this.b","this.ascii = false; return this.b"),("c < 65536 ? 3 : 4","c < 65536 ? 3 : 3"),("this.pend = '' } return this.b","} return this.b"),("ignoreBOM: true","ignoreBOM: false"),("this.ascii = this.ascii && ascii","")]
os.makedirs('mut',exist_ok=True); open('mut/fuzz.mjs','w').write(open('fuzz.mjs').read())
for a,b in M:
    assert src.count(a)==1,(a,src.count(a)); open('mut/rstr.js','w').write(src.replace(a,b))
    r=subprocess.run(['node','fuzz.mjs'],cwd='mut',capture_output=True,text=True); print('caught' if r.returncode else 'MISSED',repr(a)[:50])
