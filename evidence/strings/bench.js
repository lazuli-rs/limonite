const A=typeof process!=='undefined'?process.argv.slice(2):arguments_; const rep=A[0],wl=A[1]; const now=typeof performance!=='undefined'?()=>performance.now():()=>preciseTime()*1000;
let sink=0; const use=s=>{sink=(sink+s.length+s.charCodeAt(s.length>>1))|0}; const N=200000;
const T=wl==='label_uni'?'héllo wörld':'hello world';
class BB{constructor(){this.b=new Uint8Array(16);this.n=0} push(x){const u=x.b,n=this.n+u.length;if(n>this.b.length){const c=new Uint8Array(Math.max(n,this.b.length*2));c.set(this.b.subarray(0,this.n));this.b=c}const b=this.b;for(let i=0,j=this.n;i<u.length;i++,j++)b[j]=u[i];this.n=n} js(){return getU8(this.b,0,this.n)}}
const e8=s=>{const u=new Uint8Array(u8len(s));putU8(u,0,s);return u};
const big=(()=>{let s='';for(let i=0;i<1e5;i++)s+='field'+(i%1000+1000)+',';let u=e8(s);return getU8(u,0,u.length)})(), uni='é'.repeat(20000);
const W={label:{
 bytes(){const a={b:e8('Row ')},c={b:e8(' of list: ')},t={b:e8(T)};for(let k=0;k<N;k++){const o=new BB();o.push(a);o.push({b:e8(String(k))});o.push(c);o.push(t);use(o.js())}},
 obj(){const a=RStr.lit('Row '),c=RStr.lit(' of list: '),t=RStr.lit(T);for(let k=0;k<N;k++){const o=new RStr('',0,true);o.pushStr({r:a,o:0,n:a.n});const d=String(k);o.pushText(d,d.length,true);o.pushStr({r:c,o:0,n:c.n});o.pushStr({r:t,o:0,n:t.n});use(o.toJs())}},
 native(){for(let k=0;k<N;k++){let o='Row ';o+=k;o+=' of list: ';o+=T;use(o)}}},
 scan:{bytes(){const u=e8(big);let c=0;for(let r=0;r<5;r++)for(let i=0;i<u.length;i++)if(u[i]===44)c++;sink+=c},
  obj(){const s=RStr.lit(big);const u=s.bytes();let c=0;for(let r=0;r<5;r++)for(let i=0;i<s.n;i++)if(u[i]===44)c++;sink+=c},
  native(){let c=0;for(let r=0;r<5;r++)for(let i=0;i<big.length;i++)if(big.charCodeAt(i)===44)c++;sink+=c}},
 slice_uni:{bytes(){const u=e8(uni);for(let i=0;i+8<u.length;i+=2)sink+=u.subarray(i,i+8)[3]},
  obj(){const s=RStr.lit(uni);for(let i=0;i+8<s.n;i+=2){const x={r:s,o:i,n:8};sink+=x.r.byteAt(x.o+3)}},
  native(){for(let i=0;i+4<uni.length;i++)sink+=uni.slice(i,i+4).charCodeAt(1)}},
 push:{bytes(){const o=new BB(),x={b:new Uint8Array(1)};for(let i=0;i<1e6;i++){x.b[0]=97+i%26;o.push(x)}use(o.js())},
  obj(){const o=new RStr('',0,true);for(let i=0;i<1e6;i++)o.push(97+i%26);use(o.toJs())},
  native(){let s='';for(let i=0;i<1e6;i++)s+=String.fromCharCode(97+i%26);use(s)}},
 // alternate appending text and reading the bytes, up to 20k characters
 alternate:{bytes(){const o=new BB(),x={b:e8('ab')};for(let i=0;i<1e4;i++){o.push(x);sink+=o.b[o.n-1]}use(o.js())},
  obj(){const o=new RStr('',0,true),x=RStr.lit('ab');for(let i=0;i<1e4;i++){o.pushStr({r:x,o:0,n:2});sink+=o.bytes()[o.n-1]}use(o.toJs())},
  native(){let s='';for(let i=0;i<1e4;i++){s+='ab';sink+=s.charCodeAt(s.length-1)}use(s)}},
 // worst case: alternate in-place byte edits and reads as a JS string, 5k chars, 2k rounds
 worst:{bytes(){const o=new BB();o.push({b:e8('a'.repeat(5000))});for(let i=0;i<2000;i++){o.b[i]=98;use(o.js())}},
  obj(){const o=RStr.lit('a'.repeat(5000));for(let i=0;i<2000;i++){o.bytesMut()[i]=98;use(o.toJs())}},
  native(){let s='a'.repeat(5000);for(let i=0;i<2000;i++){s=s.slice(0,i)+'b'+s.slice(i+1);use(s)}}},
}; W.label_uni=W.label; const f=()=>W[wl][rep]();f();f();let best=1e9;for(let k=0;k<5;k++){const s=now();f();best=Math.min(best,now()-s)}(typeof print!=='undefined'&&typeof process==='undefined'?print:console.log)(best.toFixed(2)+(sink===.5?'!':''));
