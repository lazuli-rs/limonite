import * as esbuild from 'esbuild'; import fs from 'fs'; import zlib from 'zlib'; import {transformSync} from '@babel/core'; import {compile} from 'svelte/compiler';
// (a work folder with the sources and node_modules: SIZE_WORK, else ./work)
const S=(process.env.SIZE_WORK ?? new URL('./work', import.meta.url).pathname).replace(/\/?$/, '/');
const solid={name:'solid',setup(b){b.onLoad({filter:/solid\d+\.jsx$/},a=>({contents:transformSync(fs.readFileSync(a.path,'utf8'),{presets:['solid'],filename:a.path,cwd:S+'js',configFile:false}).code,loader:'js'}))}};
const svelte={name:'svelte',setup(b){b.onLoad({filter:/\.svelte$/},a=>({contents:compile(fs.readFileSync(a.path,'utf8'),{filename:a.path,generate:'client',dev:false}).js.code,loader:'js'}))}};
for(const fw of ['solid','preact','svelte','react']) for(const n of [1,50]){
  const entry=fw==='svelte'?S+`src/svelte${n}/main.js`:S+`src/${fw}${n}.jsx`;
  try{
  const r=await esbuild.build({entryPoints:[entry],bundle:true,minify:true,format:'esm',outfile:S+`out/${fw}${n}.js`,plugins:[fw==='solid'?solid:svelte],nodePaths:[S+'js/node_modules'],define:{'process.env.NODE_ENV':'"production"'},conditions:process.env.DEVB?['browser','development']:['browser','production'],mainFields:['browser','module','main'],jsx:'automatic',jsxImportSource:fw==='preact'?'preact':'react',logLevel:'error'});
  }catch(e){console.log(fw,n,String(e.message).slice(0,300))}
}
