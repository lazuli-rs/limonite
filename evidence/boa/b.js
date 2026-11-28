// Code shaped like our backend's output.
class Point{constructor(x,y){this.x=x;this.y=y}}
class Elem{constructor(b,o){this.b=b;this.o=o} get $v(){return this.b[this.o]} set $v(x){this.b[this.o]=x}}
function fib(n){return n<2?n:(fib(n-1|0)+fib(n-2|0))|0}
function sieve(n){const a=new Uint8Array(n+1);let c=0;for(let i=2;i<=n;i=i+1|0){if(a[i]===0){c=c+1|0;for(let j=i+i|0;j<=n;j=j+i|0)a[j]=1}}return c}
function structs(n){const v=[];for(let i=0;i<n;i=i+1|0)v.push(new Point(i,i+1|0));let s=0;for(let i=0;i<n;i=i+1|0){const p=v[i];p.x=p.x+p.y|0;s=s+p.x|0}return s}
function elems(n){const b=new Int32Array(1024);for(let i=0;i<n;i=i+1|0){const e=new Elem(b,i&1023);e.$v=e.$v+i|0}return b[7]}
function big(n){let h=0xcbf29ce484222325n;for(let i=0;i<n;i=i+1|0){h=BigInt.asUintN(64,(h^BigInt(i&255))*0x100000001b3n)}return h}
function t(name,f){f();let best=1e9;for(let k=0;k<3;k++){const s=Date.now();f();best=Math.min(best,Date.now()-s)}return name+' '+best+'ms'}
[t('fib(24)',()=>fib(24)),t('sieve 1M',()=>sieve(1000000)),t('structs 200k',()=>structs(200000)),t('elem 500k',()=>elems(500000)),t('u64 BigInt 100k',()=>big(100000))].join('\n')
