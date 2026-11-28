import {bench} from './lib.mjs';
const M=(1n<<64n)-1n;
// xorshift*-style / LCG mixing
bench('u64 LCG: BigInt asUintN(64, a*b+c)', n=>{let x=1n;for(let i=0;i<n;i++)x=BigInt.asUintN(64,x*6364136223846793005n+1442695040888963407n);return x},2e6);
bench('u64 LCG: hi/lo pair inlined locals', n=>{let lo=1,hi=0;for(let i=0;i<n;i++){
 const bl=0x4C957F2D, bh=0x5851F42D, cl=0xF767814F, ch=0x14057B7E;
 // 64x64->64
 const a0=lo&0xffff,a1=lo>>>16,b0=bl&0xffff,b1=bl>>>16;
 let t=a0*b0; let w0=t&0xffff; let k=t>>>16;
 t=a1*b0+k; let w1=t&0xffff; let w2=(t/65536)>>>0;
 t=a0*b1+w1; k=(t/65536)>>>0;
 const plo=((t<<16)|w0)>>>0; const phi=(a1*b1+w2+k)>>>0;
 const h=(phi+Math.imul(hi,bl)+Math.imul(lo,bh))|0;
 const s=plo+cl; lo=s>>>0; hi=(h+ch+(s>4294967295?1:0))|0;}
 return lo+hi},2e6);
bench('u64 xorshift64: BigInt', n=>{let x=88172645463325252n;for(let i=0;i<n;i++){x=BigInt.asUintN(64,x^(x<<13n));x^=x>>7n;x=BigInt.asUintN(64,x^(x<<17n));}return x},2e6);
bench('u64 xorshift64: BigInt, asUintN on every op', n=>{let x=88172645463325252n;for(let i=0;i<n;i++){x=BigInt.asUintN(64,x^BigInt.asUintN(64,x<<13n));x=BigInt.asUintN(64,x^(x>>7n));x=BigInt.asUintN(64,x^BigInt.asUintN(64,x<<17n));}return x},2e6);
bench('u64 xorshift64: hi/lo', n=>{let l=1,h=7;for(let i=0;i<n;i++){h^=(h<<13)|(l>>>19);l^=l<<13; const l2=l^((l>>>7)|(h<<25)); h^=h>>>7; l=l2; h^=(h<<17)|(l>>>15); l^=l<<17;}return l+h},2e6);
bench('u64 counter += 1: BigInt asUintN', n=>{let x=0n;for(let i=0;i<n;i++)x=BigInt.asUintN(64,x+1n);return x},5e6);
bench('u64 counter: checked (>MAX test)', n=>{let x=0n;for(let i=0;i<n;i++){x=x+1n;if(x>0xffffffffffffffffn)throw 1}return x},5e6);
bench('u64 counter: Number (f64 safe-int)', n=>{let x=0;for(let i=0;i<n;i++)x=x+1;return x},5e6);
// through object fields (boxed BigInt heap)
bench('u64 state in object field: BigInt', n=>{const s={x:1n};for(let i=0;i<n;i++)s.x=BigInt.asUintN(64,s.x*6364136223846793005n+1n);return s.x},2e6);
bench('u64 state in BigUint64Array', n=>{const s=new BigUint64Array(1);s[0]=1n;for(let i=0;i<n;i++)s[0]=s[0]*6364136223846793005n+1n;return s[0]},2e6);
// noinline call boundary
const step=(()=>{function step(x){ if(globalThis.zz) try{}finally{} return BigInt.asUintN(64,x*6364136223846793005n+1n)} return step})();
bench('u64 via fn call returns BigInt', n=>{let x=1n;for(let i=0;i<n;i++)x=step(x);return x},2e6);
// siphash round (1-3) 
const rotl=(x,b)=>BigInt.asUintN(64,x<<b)|(x>>(64n-b));
bench('SipRound BigInt (per round)', n=>{let a=0x736f6d6570736575n,b=0x646f72616e646f6dn,c=0x6c7967656e657261n,d=0x7465646279746573n;for(let i=0;i<n;i++){a=BigInt.asUintN(64,a+b);b=rotl(b,13n);b^=a;a=rotl(a,32n);c=BigInt.asUintN(64,c+d);d=rotl(d,16n);d^=c;a=BigInt.asUintN(64,a+d);d=rotl(d,21n);d^=a;c=BigInt.asUintN(64,c+b);b=rotl(b,17n);b^=c;c=rotl(c,32n);}return a^b^c^d},5e5);
