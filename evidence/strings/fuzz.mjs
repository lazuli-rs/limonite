import fs from 'fs'; const RStr=new Function(fs.readFileSync('rstr.js','utf8')+';return RStr')();
let seed=12345; const R=n=>{seed=(Math.imul(seed,1103515245)+12345)>>>0;return (seed>>>8)%n};
const P=['','a','hello ','é','日本','😀','x😀y','﻿','z'.repeat(70),'ñ'.repeat(40),'\0','𝒳é'];
let ops=0; const cov={};
for(let t=0;t<20000;t++){ let s=RStr.lit(P[R(P.length)]), m=Buffer.from(s.js);
 for(let k=0;k<25;k++){ ops++; const op=R(9); cov[op]=(cov[op]||0)+1;
  if(op===0){const p=RStr.lit(P[R(P.length)]);if(R(2))p.bytesMut();s.pushStr({r:p,o:0,n:p.n});m=Buffer.concat([m,Buffer.from(p.toJs())])}
  else if(op===1){const c=[97,233,26085,128512][R(4)];const rep=R(5)?1:40;for(let q=0;q<rep;q++){s.push(c);m=Buffer.concat([m,Buffer.from(String.fromCodePoint(c))])}}
  else if(op===2){let o=R(m.length+1);while(o<m.length&&(m[o]&192)===128)o--;let e=o+R(m.length-o+1);while(e<m.length&&(m[e]&192)===128)e--;const d=RStr.lit('');const r=new RStr(s.toJs(),s.n,s.ascii);d.pushStr({r:R(2)?r:s,o,n:e-o});if(!Buffer.from(d.bytes().subarray(0,d.n)).equals(m.subarray(o,e)))throw 'slice'}
  else if(op===3){let o=R(m.length+1);while(o<m.length&&(m[o]&192)===128)o--;s.truncate(o);m=m.subarray(0,o)}
  else if(op===4){const b=s.bytesMut();m=Buffer.from(m);for(let i=0;i<s.n;i++)if(b[i]>96&&b[i]<123){b[i]-=32;m[i]-=32}}
  else if(op===5){if(s.toJs()!==m.toString('utf8'))throw 'js '+JSON.stringify([s.toJs(),m.toString()])}
  else if(op===6){if(!Buffer.from(s.bytes().subarray(0,s.n)).equals(m))throw 'bytes'}
  else if(op===7){if(s.n!==m.length)throw 'len';if(m.length){const i=R(m.length);if(s.byteAt(i)!==m[i])throw 'byteAt'}}
  else {const q=RStr.lit(m.toString('utf8'));if(!s.eq(q)||s.eq(RStr.lit(m.toString()+'!')))throw 'eq'}
 }}
console.log('fuzz ok',ops,JSON.stringify(cov));
