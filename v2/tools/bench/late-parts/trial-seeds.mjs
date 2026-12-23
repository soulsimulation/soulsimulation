// Trial only (#8092): what each generation's recovery seed says of it, one line each, until it is stopped.
import { createHash } from 'node:crypto';
import { appendFileSync, readFileSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
const [world, out] = process.argv.slice(2), { decode } = await import(pathToFileURL(join(process.cwd(), 'apps/web/node_modules/cborg/cborg.js')).href);
const looked = new Set(), hex = (b) => Buffer.from(b).toString('hex');
const walk = (d) => { let es; try { es = readdirSync(d, { withFileTypes: true }); } catch { return []; } return es.flatMap((e) => (e.isDirectory() ? walk(join(d, e.name)) : [join(d, e.name)])); };
setInterval(() => {
  for (const top of ['stream-backup', '.stream-recovery-store']) for (const f of walk(join(world, top))) {
    const name = f.split('/').at(-1);
    if (looked.has(name) || name.endsWith('.tmp')) continue;
    try {
      const st = statSync(f);
      if (st.size < 5e6) { if (Date.now() - st.mtimeMs > 3000) looked.add(name); continue; }
      const m = decode(readFileSync(f), { useMaps: true });
      looked.add(name);
      if (m instanceof Map && m.has(10) && m.has(4)) appendFileSync(out, `${JSON.stringify({ id: createHash('sha256').update(m.get(4)).digest('hex'), rule: Number(m.get(17) ?? 0), keeps: Number(m.get(18) ?? 0), from: m.get(14)?.length ? hex(m.get(14)[0]).slice(-64) : null })}\n`);
    } catch (e) { if (e.code !== 'ENOENT') console.log(name, String(e).slice(0, 200)); }
  }
}, 1000);
