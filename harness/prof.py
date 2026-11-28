import json,glob,collections,subprocess,sys,tempfile
d=tempfile.mkdtemp(); subprocess.run(["node","--cpu-prof","--cpu-prof-dir="+d,sys.argv[1]],capture_output=True)
p=json.load(open(glob.glob(d+"/*")[0])); n={x['id']:x['callFrame']['functionName']+':'+str(x['callFrame']['lineNumber']+1) for x in p['nodes']}
c=collections.Counter(n[s] for s in p['samples']); t=sum(c.values())
for k,v in c.most_common(14): print(f"{100*v/t:5.1f}%  {k}")
