// Trial, never merged (#11033): how many rows a public world's recorded minutes hold, and what reading them costs beside the minute itself.
import { inflateRawSync } from 'node:zlib';
import { resolve } from 'node:path';
const at = (p) => import(resolve('after/apps/web/src/v2-engine', p)), { decode } = await at('source/profile.ts'), { happenedIn } = await at('source/sound-record.ts'), { DAY_US, dayIndexKey, dayIndexOf } = await at('history-keys.ts');
const page = await (await fetch('https://soul.game/w/eden/')).text(), base = new URL(/"v2History":"([^"]+)"/.exec(page)[1], 'https://soul.game'), get = async (k) => new Uint8Array(await (await fetch(new URL(k, base))).arrayBuffer());
const index = dayIndexOf(decode(await get(dayIndexKey(Math.floor(Date.now() * 1000 / DAY_US) - 1)))), middle = (x) => x.sort((a, b) => a - b)[x.length >> 1];
for (const i of [0.2, 0.5, 0.7, 0.9].map((x) => Math.floor(index.length * x))) {
  const body = new Uint8Array(inflateRawSync(await get(index[i][1]))), read = [], rows = [], copy = []; let out;
  for (let k = 0; k < 15; k++) { let t = performance.now(); const m = decode(body); read.push(performance.now() - t); t = performance.now(); out = happenedIn(m.get(6)?.get(8) ?? []).filter((h) => h.field !== undefined); rows.push(performance.now() - t); t = performance.now(); structuredClone(out); copy.push(performance.now() - t); }
  console.log(`minute ${i}: ${(body.length / 1e6).toFixed(1)} MB open, ${out.length} rows; reading the minute ${middle(read).toFixed(1)} ms, its rows ${middle(rows).toFixed(2)} ms, handing them on ${middle(copy).toFixed(2)} ms`);
}
