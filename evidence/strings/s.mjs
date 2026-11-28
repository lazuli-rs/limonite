// One workload per process: node s.mjs <rep> <workload>
const [rep,wl]=process.argv.slice(2); const enc=new TextEncoder(),dec=new TextDecoder();
// --- bytes: growable Uint8Array
class B{constructor(){this.b=new Uint8Array(16);this.n=0}
 push(u){const n=this.n+u.length;if(n>this.b.length){const c=new Uint8Array(Math.max(n,this.b.length*2));c.set(this.b.subarray(0,this.n));this.b=c}const b=this.b;for(let i=0,j=this.n;i<u.length;i++,j++)b[j]=u[i];this.n=n}}
function decShort(b,n){let s='';if(n<=64){for(let i=0;i<n;i++){const c=b[i];if(c>127)return dec.decode(b.subarray(0,n));s+=String.fromCharCode(c)}return s}return dec.decode(b.subarray(0,n))}
// --- bin: JS string, one char per UTF-8 byte. ASCII text is already the real JS string.
const nonAscii=/[^\x00-\x7f]/;
function binToJs(s){if(!nonAscii.test(s))return s;const u=new Uint8Array(s.length);for(let i=0;i<s.length;i++)u[i]=s.charCodeAt(i);return dec.decode(u)}
function jsToBin(s){if(!nonAscii.test(s))return s;const u=enc.encode(s);let r='';for(let i=0;i<u.length;i++)r+=String.fromCharCode(u[i]);return r}
// --- u16: ordinary JS string, Rust byte offsets mapped when not ASCII
function u8len(s){let n=0;for(let i=0;i<s.length;i++){const c=s.charCodeAt(i);n+=c<128?1:c<2048?2:(c>=0xd800&&c<0xdc00)?(i++,4):3}return n}
const N=200000; let sink=0; const use=s=>{sink=(sink+s.length+s.charCodeAt(s.length>>1))|0};
const TXT=wl==='label_uni'?'héllo wörld':'hello world';
const W={
 label:{bytes(){const a=enc.encode('Row '),c=enc.encode(' of list: '),t=enc.encode(TXT);const num=k=>{const s=String(k),u=new Uint8Array(s.length);for(let i=0;i<s.length;i++)u[i]=s.charCodeAt(i);return u};for(let k=0;k<N;k++){const o=new B();o.push(a);o.push(num(k));o.push(c);o.push(t);use(decShort(o.b,o.n))}},
  bin(){const t=jsToBin(TXT);for(let k=0;k<N;k++){let o='Row ';o+=k;o+=' of list: ';o+=t;use(binToJs(o))}},
  u16(){for(let k=0;k<N;k++){let o='Row ';o+=k;o+=' of list: ';o+=TXT;use(o)}}},
 // parser: walk every byte of a 1 MB ASCII string through len()/byte access
 scan:{bytes(){const u=enc.encode(big);for(let r=0;r<5;r++){let c=0;for(let i=0,n=u.length;i<n;i++)if(u[i]===44)c++;sink+=c}},
  bin(){for(let r=0;r<5;r++){let c=0;for(let i=0,n=big.length;i<n;i++)if(big.charCodeAt(i)===44)c++;sink+=c}},
  u16(){this.bin()}},
 // byte-offset slicing over non-ASCII text: s[i..i+8] at every char boundary, 20k chars
 slice_uni:{bytes(){const u=enc.encode(uni);for(let i=0;i+8<u.length;i+=2)sink+=u.subarray(i,i+8)[3]},
  bin(){const s=jsToBin(uni);for(let i=0;i+8<s.length;i+=2)sink+=s.slice(i,i+8).charCodeAt(3)},
  u16(){const L=u8len(uni);const at=o=>{let n=0,i=0;while(n<o){const c=uni.charCodeAt(i);n+=c<128?1:c<2048?2:3;i++}return i};for(let i=0;i+8<L;i+=2)sink+=uni.slice(at(i),at(i+8)).length}},
 // String::push a char 1M times, then hand over
 push:{bytes(){const o=new B();const x=new Uint8Array(1);for(let i=0;i<1e6;i++){x[0]=97+i%26;o.push(x)}use(dec.decode(o.b.subarray(0,o.n)))},
  bin(){let s='';for(let i=0;i<1e6;i++)s+=String.fromCharCode(97+i%26);use(binToJs(s))},u16(){let s='';for(let i=0;i<1e6;i++)s+=String.fromCharCode(97+i%26);use(s)}},
};
W.label_uni=W.label;
let big='';for(let i=0;i<1e6/10;i++)big+='field'+(i%1000+1000)+','; big=Buffer.from(big).toString('latin1'); const uni='é'.repeat(20000);
const f=()=>W[wl][rep](); f();f(); let best=1e9;for(let k=0;k<5;k++){const s=performance.now();f();best=Math.min(best,performance.now()-s)} console.log(best.toFixed(2)+(sink===.5?'!':''));
