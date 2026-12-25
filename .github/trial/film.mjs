// TRIAL, never merged (#4932): one trip in Bombay Beach by car, filmed from above from the world's own history, uncut and at
// real speed. MARK=1: the highway and the streets say that they are driven both ways; without it they say nothing, as today.
// Every goal is one steer, as an agent gives it: from the market to the drive-in.
import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { startOldPage } from '../../tools/playtest/arena/new-engine/old-page.mjs';
import { pairSeat } from '../../tools/playtest/arena/new-engine/seat.mjs';
import { closeViewers, pageKey, streamViewer } from '../../tools/playtest/observer/new-engine/stream.mjs';
import { capture } from '../../tools/launch-video/capture.mjs';
import { historyCovering, rangeShot, worldOf } from '../../tools/launch-video/scene.mjs';

const dir = resolve(process.env.OUT), FILMS = resolve(process.env.LOOKS_OUT ?? process.env.OUT); rmSync(dir, { recursive: true, force: true }); for (const d of [dir, FILMS]) mkdirSync(d, { recursive: true });
const t0 = Date.now(), say = (what, facts = {}) => console.log(JSON.stringify({ at: +((Date.now() - t0) / 1000).toFixed(1), what, ...facts }));
const code = (a) => (a?.ok === true ? 'ok' : `${a?.code ?? a?.receipt?.reason ?? a?.reason ?? 'no'}: ${String(a?.detail ?? a?.message ?? a?.raw ?? '').slice(0, 220)}`);
const r1 = (v) => +v.toFixed(1), REPO = resolve(import.meta.dirname, '../..'), NAME = process.env.MARK === '1' ? 'with-the-rule' : 'today';
const nums = (s, d) => (s ?? d).split(',').map(Number), START = nums(process.env.START, '-1843,1027'), YAW = Number(process.env.YAW ?? 90) * Math.PI / 180, GOAL = nums(process.env.GOAL, '-1471.75,1113');
const FPS = Number(process.env.FPS ?? 60), LAST = Number(process.env.SECONDS ?? 40), UP = Number(process.env.UP ?? 62);
const town = JSON.parse(readFileSync(join(REPO, 'worlds/templates/mars-bombay-beach.json'), 'utf8')); let marked = 0;
for (const b of town.batches) for (const o of b.ops) if (o.op === 'place' && ['core/street@1', 'core/road@1'].includes(o.def) && (o.name === 'highway-111' || o.about?.kind === 'street') && process.env.MARK === '1') { o.params = { ...o.params, drive: 'both' }; marked++; }
writeFileSync(join(dir, 'template.json'), JSON.stringify(town));
process.env.N8_AT = `${START[0]},${START[1] + 6}`;
const world = { template: join(dir, 'template.json'), map: 'content/worlds/mars/map.json', rows: [{ def: 'core/open-car@1', entry: 'eden:open_car', forms: 'own' }], add: [{ op: 'place', def: 'core/open-car@1', name: 'town-car', p: START, r: +YAW.toFixed(4) }] };
let page, seat, bad = 0; const over = setTimeout(async () => { say('TIME IS UP'); closeViewers(); await Promise.race([Promise.allSettled([seat?.stop(), page?.stop()]), sleep(15_000)]); process.exit(1); }, 460_000);
try {
  const { add, facts } = worldOf(world, dir);
  page = await startOldPage({ template: world.template, add, facts, dir: join(dir, 'world'), pkg: process.env.V2_REPLICA_PKG, bin: process.env.V2_BIN, timeoutMs: 400_000, log: () => {} });
  say('the world and its page run', { marked });
  seat = await pairSeat({ world: page.world, dir: join(dir, 'seats'), label: 'ada', pkg: process.env.V2_REPLICA_PKG }); await seat.join();
  let a; for (let n = 0; n < 4; n++) { a = code(await seat.cli('walk', `${r1(START[0])},${r1(START[1] + 2.8)}`, '--wait')); if (a === 'ok') break; } say('ada walks to the car', { answer: a });
  const found = ((await seat.cli('find', 'car')).found ?? []).filter((r) => !String(r.kind).startsWith('souls:body')), car = found.find((r) => /open.car/.test(`${r.kind} ${r.name}`))?.id;
  if (!car) throw Error(`no car is found: ${JSON.stringify(found).slice(0, 300)}`);
  const seen = [];
  const viewer = await streamViewer({ world: page.world, onPart: (v) => { const n = v.nodes.get(pageKey(car)); if (!n) return; const course = n.course?.length > 1 ? n.course : null, key = JSON.stringify([course ? Buffer.from(course).toString('hex') : null, n.pos, n.rot]); if (seen.at(-1)?.key !== key) seen.push({ key, until: v.played, course, pos: n.pos, rot: n.rot }); } });
  await viewer.until(() => seen.length > 0, 60_000);
  const { courseAt } = await import('replica');
  const placed = (r, t) => { if (r.course) { try { const v = courseAt(r.course, BigInt(Math.floor(t))); return [0, 1, 2].map((i) => Number(v[i]) / 1e6); } catch { /* not yet under way */ } } return r.pos.map((x) => x / 1e6); };
  const now = () => placed(seen.at(-1), Date.now() * 1000), off = (p, g) => Math.hypot(p[0] - g[0], p[2] - g[1]);
  say('ada takes the wheel', { answer: code(await seat.cli('act', `ride:${car}`, '--wait')) });
  const sent = Date.now(), answer = code(await seat.cli('act', `carrier:steer:${car}`, `x=${GOAL[0].toFixed(2)}`, `z=${GOAL[1].toFixed(2)}`)); say('steered', { answer, answeredMs: Date.now() - sent });
  if (answer !== 'ok') throw Error('the steer is refused');
  // It has arrived once it stands within 3 m: in its lane it stands beside the point.
  let there = false; for (const end = Date.now() + 140_000; Date.now() < end; await sleep(50)) if (off(now(), GOAL) < 3 && !seen.at(-1).course) { there = true; break; }
  const arrived = Date.now(); say('there', { there, seconds: r1((arrived - sent) / 1000), standsOffM: r1(off(now(), GOAL)) }); if (!there) throw Error('it does not arrive');
  await sleep(4000);
  const recs = seen.map((r) => ({ ...r, since: r.until - 5e5 })), where = (t) => placed(recs.findLast((r) => r.since <= t) ?? recs[0], t);
  const to = arrived * 1000 + 15e5, from = Math.max(sent * 1000 + 5e5, to - LAST * 1e6);
  const even = (t) => { const o = [0, 0, 0]; let n = 0; for (let d = -12e5; d <= 12e5; d += 1e5) { where(t + d).forEach((v, i) => { o[i] += v; }); n++; } return o.map((v) => v / n); };
  const path = []; for (let at = 0; at <= (to - from) / 1e6; at += 0.25) { const p = even(from + at * 1e6); path.push({ at, position: [p[0], p[1] + UP, p[2] + UP * 0.16], target: p, fov: 46 }); }
  const line = []; for (let t = sent * 1000; t <= to; t += 1e5) line.push(where(t).map(r1)); writeFileSync(join(FILMS, `${NAME}.line.json`), JSON.stringify(line));
  await historyCovering({ history: join(dir, 'world/world/world/history'), fromUs: from, toUs: to });
  const shot = rangeShot({ path, smooth: true }, { fromUs: from, toUs: to, aspect: 1 });
  const clip = await capture({ url: page.page, out: join(FILMS, `${NAME}.mp4`), size: process.env.SIZE ?? '900x900', fps: FPS, hour: '15:00', preset: 'veryfast', step: true, shot, log: (s) => say('film', { note: String(s).replace(/https?:\S+/g, '<page>').slice(0, 300) }) });
  say('filmed', { name: NAME, seconds: clip.seconds, frames: clip.pacing?.frames, black: clip.blackFrames?.black ?? null, pageErrors: clip.pageErrors?.length });
} catch (e) { bad = 1; say('failed', { why: String(e.stack ?? e).replaceAll(process.cwd(), '').replace(/https?:\S+/g, '<page>').slice(0, 1200) }); }
finally { clearTimeout(over); closeViewers(); await seat?.stop().catch(() => {}); await page?.stop().catch(() => {}); }
process.exit(bad);
