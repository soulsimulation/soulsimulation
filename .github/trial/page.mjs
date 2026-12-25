// Trial, never merged. page.mjs <replica package> <tree> <minutes>: the page's own way through the minutes, in Node.
import { readFileSync, readdirSync } from 'node:fs';
const [, , pkg, tree, keep, want] = process.argv, src = `${tree}/apps/web/src/v2-engine`;
const replica = await import(`${pkg}/replica.js`), wasm = await replica.default({ module_or_path: readFileSync(`${pkg}/replica_bg.wasm`) });
const { decode } = await import(`${src}/source/profile.ts`), v = await import(`${src}/ground-versions.ts`), { heightsOf } = await import(`${src}/ground-time.ts`);
const { createHash } = await import('node:crypto'), MB = 1048576, mb = (n) => Math.round(n / MB);
const header = new Uint8Array(readFileSync(`${keep}/header`)), minutes = readdirSync(`${keep}/minutes`).sort().map((f) => ({ start: Number(f), bytes: new Uint8Array(readFileSync(`${keep}/minutes/${f}`)) }));
const own = readdirSync(`${keep}/own`).sort().map((f) => ({ at: Number(f.split('-')[1]), file: `${keep}/own/${f}` }));
const sender = new v.GroundSender(), past = new v.GroundPast(), spans = [], num = Number;
const before = process.memoryUsage(), wasmBefore = wasm.memory.buffer.byteLength; let most = 0;
for (const m of minutes) {
  const t0 = performance.now(), sha = new Uint8Array(createHash('sha256').update(m.bytes).digest());
  const bytes = replica.historyTimeline(header, m.bytes, sha, BigInt(m.start), BigInt(m.start + 60e6)), out = decode(bytes);
  // the page knows the open ground by its kind's name; the test's ground has another kind, so it is given that name here
  for (const n of [out.get(2), ...out.get(3).map((t) => t.get(2))].flat()) if (Array.isArray(n.get(6)?.get(25))) n.set(2, 'world:ground@1');
  // the tree's own words for it: this change's, or those it had
  const said = v.groundsOf ? v.groundsOf(out) : [...v.groundIn(out.get(2), num(out.get(1))), ...out.get(3).flatMap((t) => v.groundIn(t.get(2), num(t.get(1))))];
  const news = sender.news(said); spans.push({ at: m.start, span: past.told(structuredClone(news)) }); most = Math.max(most, process.memoryUsage().rss);
  console.log(`PAGE the minute at ${m.start}: ${out.get(3).length} moments, the ground said ${said.length} times, ${mb(bytes.length)} MB handed over, ${Math.round(performance.now() - t0)} ms`);
}
past.window(minutes[0].start, minutes.at(-1).start + 60e6, spans.filter((s) => s.span));
let same = 0; const other = [], order = [...own.keys()], jumps = [120, 3, 199, 40, 200, 0];
for (const n of [...order, ...jumps, ...order.reverse()]) {
  // a picture is of a step of half a second: the last dig of its step
  const step = Math.floor(own[n].at / v.STEP_US); let k = n; while (k + 1 < own.length && Math.floor(own[k + 1].at / v.STEP_US) === step) k++;
  const now = past.at(own[k].at + 1000), tiles = decode(new Uint8Array(readFileSync(own[k].file)));
  let bad = !now || now.size !== tiles.length;
  if (!bad) for (const [x, z, h] of tiles) { const a = now.get(`${Number(x)},${Number(z)}`), b = heightsOf(h); if (!a || a.some((y, i) => y !== b[i])) { bad = true; break; } }
  if (bad) other.push(n); else same++;
}
const after = process.memoryUsage();
console.log(`PAGE ${same} moments show the ground as it stood, ${other.length} do not (${other.slice(0, 12)}); replica memory ${mb(wasmBefore)} to ${mb(wasm.memory.buffer.byteLength)} MB, process ${mb(before.rss)} to at most ${mb(Math.max(most, after.rss))} MB, tiles kept ${past.tilesKept()}`);
if ((other.length === 0) !== (want === 'all')) { console.log(`PAGE not as expected (${want})`); process.exit(1); }
