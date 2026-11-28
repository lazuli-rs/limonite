import os,re,collections,glob
pats={'as_bytes()':r'\.as_bytes\(\)','into_bytes / as_mut_vec':r'\.into_bytes\(\)|\.as_mut_vec\(','from_utf8*':r'from_utf8(_unchecked|_lossy)?\(','as_bytes_mut':r'as_bytes_mut\(','len_utf8':r'len_utf8\(','char_indices / find':r'\.char_indices\(\)|\.find\('}
want=set('serde_json regex regex-syntax regex-automata url percent-encoding itoa ryu memchr toml toml_edit semver chrono time syn proc-macro2 hashbrown smallvec bytes http mime unicode-segmentation unicode-width idna pulldown-cmark nom winnow heck uuid smol_str compact_str anyhow indexmap'.split())
best={}
for p in glob.glob(os.path.expanduser('~/.cargo/registry/src/*/*')):
    m=re.match(r'(.+?)-(\d+\.\d+.*)$',os.path.basename(p))
    if m and m.group(1) in want: best[m.group(1)]=p
have=collections.Counter();tot=collections.Counter();anyb=[]
for n,d in sorted(best.items()):
    txt=''
    for r,_,fs in os.walk(os.path.join(d,'src')):
        for f in fs:
            if f.endswith('.rs'): txt+=open(os.path.join(r,f),errors='replace').read()
    txt=re.sub(r'//[^\n]*','',txt)
    c={k:len(re.findall(p,txt)) for k,p in pats.items()}
    for k,v in c.items(): tot[k]+=v;have[k]+=v>0
    if any(c[k] for k in list(pats)[:5]): anyb.append(n)
print(len(best),'crates;',len(anyb),'use at least one byte-level string API')
for k in pats: print(f'  {k:26} {tot[k]:5} uses in {have[k]} crates')
print('none:',sorted(set(best)-set(anyb)))
