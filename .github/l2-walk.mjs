// A Soul over bridges and out on a pier in a served copy of pond-village (#11070): node deckwalk.mjs <repo> <new folder>
// with V2_BIN and V2_REPLICA_PKG naming the programs. With OLD_BIN it then starts the same folder with those programs.
import { spawn, spawnSync } from 'node:child_process';
import { join } from 'node:path';
import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
const [R, D] = process.argv.slice(2), PORT = process.env.PORT ?? '7810';
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let wrong = 0; const check = (what, ok, more = '') => { console.log(`${ok ? 'OK   ' : 'WRONG'} ${what} ${more}`); if (!ok) wrong++; };
rmSync(D, { recursive: true, force: true }); mkdirSync(join(D, '..'), { recursive: true });
async function up(args, env = {}) {
  const w = { out: '' }, p = w.p = spawn('bash', [join(R, 'v2/tools/dev/run.sh'), ...args], { env: { ...process.env, ...env }, stdio: ['ignore', 'pipe', 'pipe'], detached: true });
  for (const s of [p.stdout, p.stderr]) s.on('data', (d) => { w.out += d; process.stdout.write(d); });
  for (const t = Date.now(); !/^end /m.test(w.out); await sleep(200)) if (p.exitCode !== null || Date.now() - t > 6 * 60_000) { try { process.kill(-p.pid, 'SIGTERM'); } catch {} throw Error('it did not start'); }
  return w;
}
async function down(w) { w.p.kill('SIGTERM'); for (const t = Date.now(); w.p.exitCode === null && w.p.signalCode === null; await sleep(200)) if (Date.now() - t > 60_000) throw Error('it does not end'); }
const last = (out) => { for (const l of out.trim().split('\n').reverse()) try { return JSON.parse(l); } catch { /* not it */ } return {}; };
const show = (v, n = 420) => (JSON.stringify(v) ?? '').slice(0, n);
function say(who, ...words) { const r = spawnSync(join(D, who), words, { encoding: 'utf8', timeout: 120_000 }); const v = last(r.stdout ?? ''); if (!r.stdout?.trim()) v.stderr = (r.stderr ?? '').slice(-300); return v; }
let body, hedgeId, hedgeKind;
const at = () => { const t = JSON.stringify(say('god', 'describe', body)); const m = /"at":\[([-\d.]+),([-\d.]+),([-\d.]+)\]/.exec(t); return m ? m.slice(1).map(Number) : null; };
/** One walk, with where the body was all along it. */
async function walk(x, z, what) {
  const p = spawn(join(D, 'soul'), ['act', `walk:${x},${z}`, '--wait'], { stdio: ['ignore', 'pipe', 'pipe'] }); let out = ''; p.stdout.on('data', (d) => { out += d; }); p.stderr.on('data', (d) => { out += d; });
  const seen = []; while (p.exitCode === null) { const a = at(); if (a) seen.push(a); await sleep(120); }
  const v = last(out), a = at(); if (a) seen.push(a);
  console.log(`walk ${what} to ${x},${z}: ${v.phase ?? v.code} ${v.reason ?? ''} ${(v.detail ?? '').slice(0, 200)} | ends ${a} | ${seen.length} places`);
  return { v, seen, end: a, there: !!a && Math.hypot(a[0] - x, a[2] - z) < 0.6 };
}
const place = (kind, path, ...more) => { const v = say('god', 'place', kind, '--path', JSON.stringify(path), ...more); console.log(`place ${kind} ${JSON.stringify(path)}: ${show(v)}`); return v; };
const idOf = (v) => v.id ?? v.placed?.[0]?.id ?? /"([0-9a-f]{32}-\d+)"/.exec(JSON.stringify(v))?.[1];
const high = (s, test) => s.filter(test).map((p) => p[1]);
const range = (ys) => `${Math.min(...ys).toFixed(2)} to ${Math.max(...ys).toFixed(2)} m (${ys.length})`;

let w = await up(['--copy', 'pond-village', '--dir', D, '--port', PORT, ...(process.env.CLIENT ? ['--client', process.env.CLIENT] : [])]);
try {
  for (const t = Date.now(); !say('soul', 'status').connected && Date.now() - t < 60_000; await sleep(1000));
  console.log('join', show(say('soul', 'act', 'life:join', '--wait'), 300));
  const st = say('soul', 'status'); body = st.body ?? st.body_id; console.log('body', body, 'at', at());
  // 1. the pond, 15 m of water: a bent, humped bridge from bank to bank
  const before = await walk(-66, 0, 'round the pond, no bridge');
  const over = (p) => p[0] > -60 && p[0] < -47 && Math.abs(p[2]) < 6;
  check('without a bridge nobody crosses the water', before.seen.filter(over).length === 0, before.v.phase);
  const b = place('eden:bridge', [[-64, -3], [-54, 1], [-43, -1]], '--width', '3'); const bridge = idOf(b);
  check('the bridge is placed', !!bridge && b.ok !== false, bridge); await sleep(1500);
  if (process.env.CLIENT) check('the answer says how it is walked', /a Soul walks its [\d.]+ m with no step higher than 1[25] cm/.test(b.walked?.[0]?.say ?? ''), JSON.stringify(b.walked));
  console.log('   ', show(say('god', 'describe', bridge), 900));
  for (const [x, z, way] of [[-41, -1, 'east over the bridge'], [-66, -3, 'west over it']]) {
    const s = await walk(x, z, way), ys = high(s.seen, over);
    check(way, s.there && ys.length > 3 && Math.min(...ys) > 0.1 && Math.max(...ys) > 0.5, ys.length ? range(ys) : 'never over the water');
  }
  // 2. the pier, out over the pond from the east bank further south
  const pier = place('eden:pier', [[-44, 6], [-50, 4.5]], '--width', '2'); await sleep(1500);
  check('the pier is placed', !!idOf(pier) && pier.ok !== false);
  await walk(-42, 6, 'to the pier'); const out = await walk(-52.6, 4, 'out on its platform');
  check('it stands on the platform, 0.7 m over the water at -0.2 m', out.there && Math.abs(out.end[1] - 0.5) < 0.03, `${out.end}`);
  const home = await walk(-41, 6, 'back'); check('and comes back to the bank', home.there);
  // 3. a valley 3 m deep, a bridge over it, one walks over it and one along its bottom
  console.log('valley', show(say('god', 'land', 'valley', '--path', '[[0,-100],[0,-50]]', '--depth', '3', '--width', '4', '--edge', '9')));
  await sleep(2500);
  const v = place('eden:bridge', [[-14, -76], [0, -74], [14, -75]], '--width', '3'); await sleep(1500);
  check('the bridge over the valley is placed', !!idOf(v) && v.ok !== false);
  await walk(-16, -76, 'to the valley bridge');
  const top = await walk(16, -75, 'over the valley'), tops = high(top.seen, (p) => Math.abs(p[0]) < 5);
  check('over the valley, never down in it', top.there && tops.length > 2 && Math.min(...tops) > 0.4, tops.length ? range(tops) : 'none');
  await walk(0, -60, 'down into the valley');
  const under = await walk(0, -90, 'along its bottom, under the bridge'), low = high(under.seen, (p) => p[2] < -70 && p[2] > -80);
  check('nobody under the bridge is lifted', under.there && low.length > 0 && Math.max(...low) < -2.5, low.length ? range(low) : 'not seen under it');
  const back = await walk(0, -60, 'back under it'); check('and back', back.there && Math.max(...high(back.seen, () => true)) < -2.5, range(high(back.seen, () => true)));
  // 4. the bank raised under an end; undone; the bridge taken away while nobody is on it, and back
  console.log('raise', show(say('god', 'land', 'raise', '--at', '16,-75', '--amount', '0.6', '--radius', '8'))); await sleep(2000);
  await walk(-16, -76, 'to the west end'); const raised = await walk(17, -75, 'over it to the raised bank'); check('over it onto the raised bank', raised.there, `${raised.end}`);
  console.log('undo', show(say('god', 'undo'))); await sleep(1500);
  const again = await walk(-16, -76, 'back west after the undo'); check('walked after the undo', again.there);
  // 5. a creator's own kind with the word
  const file = join(D, 'plankway.json'); writeFileSync(file, JSON.stringify({ format: 'souls-entry/1', kind: 'way:plankway', owner: 'thing', geometry: { bounds_mm: [10000, 1500, 2000], deck: { width_mm: 2000, rise_mm: 600 } } }));
  const made = say('god', 'define', file); console.log('define', show(made, 700));
  const own = place(made.kind ?? made.defined ?? 'way:plankway', [[-20, -30], [-8, -32]], '--width', '2'); await sleep(1500);
  await walk(-22, -30, 'to the raised path'); const p = await walk(-6, -32, 'over the raised path'), pys = high(p.seen, (q) => q[0] > -17 && q[0] < -11);
  check('a creator\'s own raised path is walked', p.there && pys.length > 0 && Math.max(...pys) > 0.3, pys.length ? range(pys) : '-');
  await walk(-52.6, 4, 'onto the pier before the world ends');
} catch (e) { check('the walk', false, String(e?.stack ?? e).slice(0, 600)); }
await down(w);
if (process.env.OLD_BIN) for (const [name, env] of [['older', { V2_BIN: process.env.OLD_BIN, V2_REPLICA_PKG: process.env.OLD_PKG }], ['newer again', {}]]) {
  console.log(`---- the same world, ${name} programs`);
  try {
    w = await up(['--dir', D], env); for (const t = Date.now(); !say('soul', 'status').connected && Date.now() - t < 60_000; await sleep(1000));
    console.log('join', show(say('soul', 'act', 'life:join', '--wait'), 300)); const st = say('soul', 'status'); body = st.body ?? st.body_id;
    const here = at(); check(`${name}: the Soul stands where it stood`, !!here && Math.abs(here[1] - 0.5) < 0.05, `${here}`);
    await walk(-41, 6, 'off the pier'); await walk(-41, -1, 'to the bridge'); const s = await walk(-66, -3, 'west over the bridge'); const ys = high(s.seen, (q) => q[0] > -60 && q[0] < -47 && Math.abs(q[2]) < 6);
    check(`${name}: the bridge laid before is walked`, s.there && ys.length > 0, ys.length ? range(ys) : 'not over it');
    const n = place('eden:bridge', [[-64, 13], [-54, 15], [-43, 13]], '--width', '3'); check(`${name}: a bridge is placed`, !!idOf(n) && n.ok !== false);
    // #11116: a hedge of an own kind along a line: what stands at the middle of the ground
    const middle = async (free, what) => { await walk(-6, 3, 'near the middle'); const m = await walk(0, 0, 'to the middle'); check(`${name}: ${what}`, m.there === free, `${m.v.phase ?? m.v.code} ${m.v.reason ?? ''} ends ${m.end}`); };
    const hedge = () => idOf(place(hedgeKind, [[-20, -40], [-8, -42]], '--width', '1'));
    if (name === 'older') {
      const f = join(D, 'hedge.json'); writeFileSync(f, JSON.stringify({ format: 'souls-entry/1', kind: 'way:hedge', owner: 'thing', geometry: { bounds_mm: [3000, 1200, 800] } }));
      const made = say('god', 'define', f); console.log('define', show(made)); hedgeKind = made.kind ?? made.defined ?? 'way:hedge';
      await middle(true, 'the middle is free before'); hedgeId = hedge(); check(`${name}: a hedge is laid`, !!hedgeId, hedgeId); await sleep(1500); await middle(false, 'then nobody stands there');
    } else {
      await middle(false, 'one laid before keeps its box'); console.log('remove', show(say('god', 'remove', hedgeId))); await sleep(1500);
      hedgeId = hedge(); await sleep(1500); await middle(true, 'taken away and laid again it leaves the middle free');
      const two = place(hedgeKind, [[-20, -46], [-8, -46]], '--width', '1'); check(`${name}: a second one goes in`, !!idOf(two) && two.ok !== false);
    }
    await down(w);
  } catch (e) { check(`${name} programs`, false, String(e?.stack ?? e).slice(0, 600)); }
}
console.log(wrong ? `${wrong} WRONG` : 'all of it right'); process.exit(wrong ? 1 : 0);
