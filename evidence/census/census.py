import re,sys,glob,collections
def norm(t):
    t=t.strip(); t=re.sub(r"'[a-z_]\w*\s*",'',t); return t
for path in sys.argv[1:]:
    txt=open(path).read(); name=path.split('/')[-1].split('-')[0].split('.')[0]
    # drop promoted/const noise lightly: keep all
    locs={}; C=collections.Counter(); ex=collections.defaultdict(collections.Counter); fnname=''; tr=collections.Counter(); trex=collections.Counter()
    for line in txt.split('\n'):
        if line.startswith('fn ') or line.startswith('const ') or line.startswith('static '):
            locs={}; fnname=line[:100]
            for m in re.finditer(r'(_\d+): ([^,()]+(?:<[^()]*>)?)',line): locs[m.group(1)]=m.group(2)
        m=re.match(r'\s+let (?:mut )?(_\d+): (.*);$',line)
        if m: locs[m.group(1)]=m.group(2); continue
        m=re.match(r'\s+(_\d+|\S+) = (?:copy|move) (\S+|\(.*\)) as (.+) \((PtrToPtr|Transmute|PointerExposeProvenance|PointerWithExposedProvenance|PointerCoercion.*)\);',line)
        if not m: continue
        src,to,kind=m.group(2),m.group(3),m.group(4).split('(')[0]
        frm=locs.get(src,'?')
        pm=lambda t: re.match(r'(\*const|\*mut|&mut|&) ?(.*)',t)
        if kind=='PtrToPtr':
            a,b=pm(frm),pm(to)
            if not a or not b: C['PtrToPtr ?']+=1; continue
            x,y=norm(a.group(2)),norm(b.group(2))
            if x==y: k='same pointee'
            elif y=='()' : k='erase to ()'
            elif x=='()' : k='from ()'
            elif y in('u8','std::ffi::c_void'): k='T -> u8'
            elif x in('u8','std::ffi::c_void'): k='u8 -> T'
            elif re.match(r'(std::mem::)?(MaybeUninit|ManuallyDrop|UnsafeCell|Cell|SyncUnsafeCell)',x.replace('std::cell::','').replace('std::mem::','')) or re.match(r'(MaybeUninit|ManuallyDrop|UnsafeCell|Cell)',y.replace('std::cell::','').replace('std::mem::','')): k='transparent wrapper'
            elif x.startswith('[') and not y.startswith('[') : k='[T] -> T (thin)'
            elif y.startswith('['): k='-> array/slice'
            elif x.startswith('dyn') or 'dyn ' in x: k='dyn -> thin'
            else: k='OTHER'
            C['P2P '+k]+=1; ex[k][x[:40]+' => '+y[:40]]+=1
        else: C[kind]+=1; 
        if kind=='Transmute': tr[frm[:45]+' => '+to[:45]]+=1
    print('==',name,dict(C.most_common()))
    for k in ('OTHER','u8 -> T'): print('   ',k,ex[k].most_common(10))
    print('    transmute',tr.most_common(12))
