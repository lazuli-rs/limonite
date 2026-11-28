var now=(typeof process!=='undefined')?()=>Number(process.hrtime.bigint())/1e6:()=>preciseTime()*1000;
var out=(typeof process!=='undefined')?console.log:print;
function B(name,f,n){for(var i=0;i<10;i++)f(n>>3);var best=1e9;for(i=0;i<5;i++){var t=now();globalThis.sink=f(n);var d=now()-t;if(d<best)best=d}out(name.padEnd(48)+(best/n*1e6).toFixed(2)+' ns')}
const U=x=>BigInt.asUintN(64,x);
B('LCG BigInt',n=>{let x=1n;for(let i=0;i<n;i++)x=BigInt.asUintN(64,x*6364136223846793005n+1442695040888963407n);return x},1e6);
B('xorshift BigInt',n=>{let x=88172645463325252n;for(let i=0;i<n;i++){x=BigInt.asUintN(64,x^(x<<13n));x=x^(x>>7n);x=BigInt.asUintN(64,x^(x<<17n));}return x},1e6);
B('rotl const inline: asUintN(x<<13)|x>>51',n=>{let x=88172645463325252n;for(let i=0;i<n;i++){x=BigInt.asUintN(64,x<<13n)|(x>>51n);}return x},1e6);
B('rotl const inline, outer asUintN',n=>{let x=88172645463325252n;for(let i=0;i<n;i++){x=BigInt.asUintN(64,BigInt.asUintN(64,x<<13n)|(x>>51n));}return x},1e6);
B('sip round, const inline',n=>{let a=0x736f6d6570736575n,b=0x646f72616e646f6dn,c=0x6c7967656e657261n,d=0x7465646279746573n;for(let i=0;i<n;i++){
a=U(a+b);b=U(U(b<<13n)|(b>>51n));b=U(b^a);a=U(U(a<<32n)|(a>>32n));c=U(c+d);d=U(U(d<<16n)|(d>>48n));d=U(d^c);a=U(a+d);d=U(U(d<<21n)|(d>>43n));d=U(d^a);c=U(c+b);b=U(U(b<<17n)|(b>>47n));b=U(b^c);c=U(U(c<<32n)|(c>>32n));}return a^b^c^d},2e5);
B('sip round, hi/lo i32 pairs',n=>{let al=1,ah=2,bl=3,bh=4,cl=5,ch=6,dl=7,dh=8,t,u;for(let i=0;i<n;i++){
t=(al>>>0)+(bl>>>0);ah=(ah+bh+(t>4294967295?1:0))|0;al=t|0; t=(bl<<13)|(bh>>>19);u=(bh<<13)|(bl>>>19);bl=t^al;bh=u^ah; t=al;al=ah;ah=t;
t=(cl>>>0)+(dl>>>0);ch=(ch+dh+(t>4294967295?1:0))|0;cl=t|0; t=(dl<<16)|(dh>>>16);u=(dh<<16)|(dl>>>16);dl=t^cl;dh=u^ch;
t=(al>>>0)+(dl>>>0);ah=(ah+dh+(t>4294967295?1:0))|0;al=t|0; t=(dl<<21)|(dh>>>11);u=(dh<<21)|(dl>>>11);dl=t^al;dh=u^ah;
t=(cl>>>0)+(bl>>>0);ch=(ch+bh+(t>4294967295?1:0))|0;cl=t|0; t=(bl<<17)|(bh>>>15);u=(bh<<17)|(bl>>>15);bl=t^cl;bh=u^ch; t=cl;cl=ch;ch=t;}return al^bl^cl^dl^ah},2e6);
B('u64 obj field += 1 BigInt',n=>{const s={x:0n};for(let i=0;i<n;i++)s.x=BigInt.asUintN(64,s.x+1n);return s.x},1e6);
B('u64 compare+add loop (while i<n)',n=>{let i=0n,N=BigInt(n),s=0n;while(i<N){s=BigInt.asUintN(64,s+i);i=BigInt.asUintN(64,i+1n)}return s},1e6);
B('u64 %10 digit loop (itoa)',n=>{let t=0;for(let k=0;k<n;k++){let x=12345678901234567n;while(x>0n){t+=Number(x%10n);x=x/10n}}return t},2e4);
B('u128 mul+mask',n=>{let x=1n;for(let i=0;i<n;i++)x=BigInt.asUintN(128,x*0x2360ED051FC65DA44385DF649FCCF645n+1n);return x},2e5);
