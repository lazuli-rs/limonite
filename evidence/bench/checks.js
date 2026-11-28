var A=(typeof process!=='undefined')?process.argv.slice(2):arguments;var which=A[0];
var now=(typeof process!=='undefined')?()=>Number(process.hrtime.bigint())/1e6:()=>preciseTime()*1000;
var out=(typeof process!=='undefined')?console.log:print;
var N=1000,items=[];for(var i=0;i<N;i++)items.push({name:'n',price:i,qty:3});
var s={b:items,o:0,n:N};
function oob(i,n,loc){throw new Error('index out of bounds: the len is '+n+' but the index is '+i)}
function ovf(loc){throw new Error('attempt to add with overflow')}
var F={
 plain(a){let t=0;for(let i=0;i<a.b.length;i++){const it=a.b[i];t+=it.price*it.qty}return t},
 wrap(a){let t=0;const n=a.n;for(let i=0;i<n;i++){const it=a.b[a.o+i];t=t+Math.imul(it.price,it.qty)>>>0}return t},
 bounds(a){let t=0;const n=a.n;for(let i=0;i<n;i++){if(i>=a.n)oob(i,a.n,1);const x=a.b[a.o+i];if(i>=a.n)oob(i,a.n,2);const y=a.b[a.o+i];t=t+Math.imul(x.price,y.qty)>>>0}return t},
 debug(a){let t=0;const n=a.n;for(let i=0;i<n;i++){if(i>=a.n)oob(i,a.n,1);const x=a.b[a.o+i];if(i>=a.n)oob(i,a.n,2);const y=a.b[a.o+i];const p=x.price*y.qty;if(p>4294967295)ovf(1);const r=t+p;if(r>4294967295)ovf(2);t=r}return t}};
var f=F[which];for(i=0;i<3000;i++)f(s);var best=1e9;for(var k=0;k<9;k++){var t=now();for(i=0;i<4000;i++)globalThis.sink=f(s);var d=now()-t;if(d<best)best=d}
out(which.padEnd(8)+(best/4e6*1e6).toFixed(3)+' ns/element');
