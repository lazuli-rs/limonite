// args: mode set ; run standalone in node or jsc
var A=(typeof process!=='undefined')?process.argv.slice(2):arguments; var mode=A[0], ids=A[1].split(',').map(Number);
var now=(typeof process!=='undefined')?()=>Number(process.hrtime.bigint())/1e6:()=>preciseTime()*1000;
var out=(typeof process!=='undefined')?console.log:print;
class P{constructor(b,o){this.b=b;this.o=o} get v(){return this.b[this.o]} set v(x){this.b[this.o]=x}}
class Cell{constructor(v){this.v=v}}
class FX{constructor(b){this.b=b} get v(){return this.b.x} set v(x){this.b.x=x}}
class FY{constructor(b){this.b=b} get v(){return this.b.y} set v(x){this.b.y=x}}
var arr=[];for(var i=0;i<1000;i++)arr.push(i);var ta=Int32Array.from(arr);var o1={x:1,y:2},o2={z:0,y:1,x:2};
var mkBO=[i=>({b:arr,o:i%1000}),i=>({b:[1],o:0}),i=>({b:o1,o:'x'}),i=>({b:o2,o:'y'}),i=>({b:ta,o:i%1000})];
var mkV=[i=>new P(arr,i%1000),i=>new Cell(1),i=>new FX(o1),i=>new FY(o2),i=>new P(ta,i%1000)];
var mk=mode==='bo'?mkBO:mkV;
var ps=[];for(i=0;i<1024;i++)ps.push(mk[ids[i%ids.length]](i));
function incBO(p){p.b[p.o]=(p.b[p.o]+1)|0}
function incV(p){p.v=(p.v+1)|0}
var f=mode==='bo'?incBO:incV;
function loop(n){for(var k=0;k<n;k++)f(ps[k&1023])}
for(i=0;i<20;i++)loop(1e5);var best=1e9;for(i=0;i<7;i++){var t=now();loop(5e6);var d=now()-t;if(d<best)best=d}
out(mode+' '+ids.join(',')+' '+(best/5e6*1e6).toFixed(2)+' ns');
