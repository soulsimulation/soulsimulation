// What those messages make of the camera's map: node .trial/measure.mjs <messages> <arm>. Trial only.
import { readFileSync } from 'node:fs';
import { deserialize } from 'node:v8';
import { MessageChannel } from 'node:worker_threads';
import { forMap } from '../apps/web/src/camera/space-map/client.ts';
import { drawTile } from '../apps/web/src/camera/space-map/build.ts';
import { SpaceMap } from '../apps/web/src/camera/space-map/space-map.ts';
import { SpaceWorkerState, transferables } from '../apps/web/src/camera/space-map/space-map.worker.ts';
const [file, arm] = process.argv.slice(2), told = deserialize(readFileSync(file)), st = new SpaceWorkerState(), map = new SpaceMap(), { port1, port2 } = new MessageChannel();
let draw = 0, sent = 0, buffers = 0, first = null;
for (const m of told) {
  const msg = forMap(m); if (!msg) continue;
  let t0 = performance.now(); const u = st.receive(msg); const d = performance.now() - t0; draw += d; if (!u) continue;
  const list = transferables(u), got = new Promise((ok) => port2.once('message', ok)); buffers += list.length;
  t0 = performance.now(); port1.postMessage(u, list); const v = await got, s = performance.now() - t0; sent += s;
  first ??= { drawMs: Math.round(d), sentMs: Math.round(s), own: v.tiles.length, open: (v.water ?? []).map((w) => [w.level, w.keys.length]) };
  map.apply(v);
}
const m = process.memoryUsage();
console.log(`MAP ${arm} ${file.split('/').at(-1)}: ${map.tiles.size} tiles, ${(map.bytes() / 1e6).toFixed(1)} MB held, first message ${JSON.stringify(first)}, all ${told.length} messages drawn ${draw.toFixed(0)} ms sent ${sent.toFixed(0)} ms, ${buffers} buffers; process ${(m.rss / 1e6).toFixed(0)} MB, arrays ${(m.arrayBuffers / 1e6).toFixed(0)} MB`);
// each tile against the same one drawn cell by cell
const b = st.builder; let off = 0, n = 0;
for (const [k, t] of map.tiles) {
  const items = []; for (const o of b.byTile.get(k) ?? []) items.push(...b.owners.get(o).items);
  const w = drawTile(t.tx, t.tz, items, b.terrain, (id) => b.roomIx.get(id) ?? 0, b.rooms); n++;
  const bad = Object.keys(w).filter((f) => f !== 'base' && f !== 'ground' && (typeof w[f] === 'number' ? w[f] !== t[f] : !Buffer.from(w[f].buffer).equals(Buffer.from(t[f].buffer))));
  if (w.ground.some((g, i) => Math.abs(w.base * 100 + g - t.base * 100 - t.ground[i]) > 1e-6)) bad.push('ground');
  if (bad.length && off++ < 5) console.log(`OTHER tile ${t.tx},${t.tz}: ${bad}`);
}
console.log(`SAME ${arm}: ${n - off} of ${n} tiles as drawn cell by cell`);
port1.close(); process.exit(off ? 1 : 0);
