// node tr.mjs <n>: compiles p<n>/main.jsx with Solid's own plugin and writes jsx<n>.compiled.js
import solid from '@solidjs/vite-plugin';
import fs from 'fs';
const n = process.argv[2], file = `p${n}/main.jsx`;
const p = solid();
for (const q of (Array.isArray(p) ? p.flat() : [p])) {
  const h = q?.transform?.handler ?? q?.transform;
  if (!h) continue;
  const ctx = { environment: { config: { consumer: 'client' } }, meta: {}, warn() {}, error(e) { throw e; }, resolve: async () => null };
  try {
    const r = await h.call(ctx, fs.readFileSync(file, 'utf8'), process.cwd() + '/' + file, { ssr: false });
    if (r?.code) { fs.writeFileSync(`jsx${n}.compiled.js`, r.code); console.log(n, r.code.length); break; }
  } catch (e) { console.log('ERR', q.name, e.message); }
}
