import sys,collections,re
def leb(b,i):
    r=s=0
    while 1:
        x=b[i];i+=1;r|=(x&127)<<s;s+=7
        if x<128:return r,i
def run(path):
    b=open(path,'rb').read();i=8;nimp=0;bodies=[];names={};data=0
    while i<len(b):
        sid=b[i];n,j=leb(b,i+1);e=j+n
        if sid==2:
            c,k=leb(b,j)
            for _ in range(c):
                for _ in range(2):
                    l,k=leb(b,k);k+=l
                kind=b[k];k+=1
                if kind==0:_,k=leb(b,k);nimp+=1
                elif kind==1:
                    k+=1;fl,k=leb(b,k);_,k=leb(b,k)
                    if fl&1:_,k=leb(b,k)
                elif kind==2:
                    fl,k=leb(b,k);_,k=leb(b,k)
                    if fl&1:_,k=leb(b,k)
                else:k+=2
        elif sid==10:
            c,k=leb(b,j)
            for _ in range(c):
                l,k=leb(b,k);bodies.append(l);k+=l
        elif sid==11:data=n
        elif sid==0:
            l,k=leb(b,j);nm=b[k:k+l];k+=l
            if nm==b'name':
                while k<e:
                    t=b[k];sz,k2=leb(b,k+1)
                    if t==1:
                        c,q=leb(b,k2)
                        for _ in range(c):
                            ix,q=leb(b,q);l,q=leb(b,q);names[ix]=b[q:q+l].decode('utf8','replace');q+=l
                    k=k2+sz
        i=e
    cat=collections.Counter();tot=0
    for x,l in enumerate(bodies):
        nm=names.get(x+nimp,'?');tot+=l
        m=re.search(r'(?:^|[<\s&(])(?:mut |dyn )?([a-z_][a-z0-9_]*)(?:\[[0-9a-f]+\])?::',nm) or re.match(r'([a-z_0-9]+)',nm)
        cat[m.group(1) if m else nm[:20]]+=l
    print(path.split('/')[-1],'code',tot,'data',data,'fns',len(bodies))
    for k,v in cat.most_common(18):print('  %-26s %7d %4.1f%%'%(k,v,100*v/tot))
for p in sys.argv[1:]:run(p)
