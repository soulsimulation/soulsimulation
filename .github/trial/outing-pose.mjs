// TRIAL, never merged (#4932): where the car was, from the recorded world's own history (its times are the world's, however late a watcher was
// told), as car.jsonl's rows: [world time µs, x, z, yaw, y], ten a second.
//   V2_REPLICA_PKG=<replica> node .github/trial/outing-pose.mjs <run folder> <from µs> <to µs> <out.jsonl>
import { writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { hookOnce } from '../../tools/playtest/observer/new-engine/stream.mjs';
import { frames, seekMessage } from '../../tools/launch-video/v2-history.mjs';
const [run, a, b, out] = process.argv.slice(2), from = +a, to = +b, base = pathToFileURL(resolve(run, 'world/world/history') + '/').href;
hookOnce(process.env.V2_REPLICA_PKG); let waiting = null; const self = { onmessage: null, postMessage: (m) => waiting?.(m) }; globalThis.self = self;
await import(`${pathToFileURL(join(process.cwd(), 'apps/web/src/v2-engine/history-worker.ts')).href}?pose=1`); const { courseAt } = await import('replica');
let seq = 0; const seek = (at) => new Promise((ok, no) => { waiting = (m) => (m.t === 'seeked' ? ok(m.s) : no(Error(m.message))); self.onmessage({ data: seekMessage({ base, seq: ++seq, at, toUs: to }) }); });
// every state of the car the history holds in [from, to]: the opening's at each seek, then each change of it
const states = [], Q = 2 ** 30;
for (let at = from, i = 0; i < 2000; i++) {
  const s = await seek(at), nodes = new Map(s.nodes.map((n) => [n.id, n]));
  const keep = (t) => { const car = [...nodes.values()].find((n) => /open_car/.test(n.kind)); if (car) { const f = frames([...nodes.values()])(car.id); states.push({ t, course: car.course, still: [f.pos[0] / 1e6, f.pos[2] / 1e6, 2 * Math.atan2(f.rot[2] / Q, f.rot[0] / Q), f.pos[1] / 1e6] }); } };
  keep(at); for (const c of s.timeline?.transitions ?? []) { for (const id of c.removed) nodes.delete(id); for (const n of c.nodes) nodes.set(n.id, n); if (c.at > at && c.nodes.some((n) => /open_car/.test(n.kind))) keep(c.at); }
  if (s.next === null || s.next > to || s.next <= at) break; at = s.next;
}
const rows = []; let k = 0;
for (let u = from; u < to; u += 1e5) { while (k + 1 < states.length && states[k + 1].t <= u) k++; const { course, still } = states[k]; let p = still; if (course?.length > 1) try { const c = courseAt(course, BigInt(u)); p = [Number(c[0]) / 1e6, Number(c[2]) / 1e6, Number(c[6]) / 180_000 * Math.PI, Number(c[1]) / 1e6]; } catch { /* not under way */ } rows.push([u, ...p.map((q) => +q.toFixed(4))]); }
writeFileSync(out, rows.map((r) => JSON.stringify(r)).join('\n') + '\n'); console.log(rows.length, JSON.stringify(rows[0]), JSON.stringify(rows.at(-1))); process.exit(0);
