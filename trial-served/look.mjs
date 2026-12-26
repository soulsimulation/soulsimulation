// look.mjs <name>: a world served with four walking Souls; one thing taken away, then the look at its own ground
// (WORLDD_TOWN_COMPARE_S): how long it took, and the ticks before, during and after it.
import { join } from 'node:path'; import { readFileSync } from 'node:fs';
import { stopCreators, startWorld, stopWorld, creatorOf, health, short, env, seat, PKG, sleep } from './lib.mjs';
const name = process.argv[2], dir = join(import.meta.dirname, 'w', name), t0 = Date.now(), say = (...a) => console.log(((Date.now() - t0) / 1000).toFixed(1), ...a);
let world; const seats = [];
const sum = (h) => { const t = h.ticks; return { n: t.count, us: t.count * t.mean_us, max: t.max_us, over: h.over_budget }; };
const last = (h) => Object.values(h.last_tick_us).reduce((a, b) => a + b, 0);
/** One a second, from the start: when, the ticks' counts and the last tick's time. */
const seen = []; let sampling = true;
const sampler = (async () => { while (sampling) { const h = world && health(world); if (h?.ticks && h.written !== seen.at(-1)?.w) seen.push({ w: h.written, t: h.at_unix_ms, last: last(h), worst: h.worst_since_us ?? 0, use: h.memory?.in_use_bytes ?? 0, held: h.memory?.held_bytes ?? 0, ...sum(h) }); await sleep(200); } })();
const spell = (what, from, to) => {
  const in_ = seen.filter((x) => x.t >= from && x.t <= to); if (in_.length < 2) return say(what, 'too short');
  const a = in_[0], b = in_.at(-1), w = in_.slice(1).map((x) => x.worst).sort((x, y) => x - y), ms = (us) => (us / 1000).toFixed(1), mb = (n) => (n / 1048576).toFixed(0);
  const q = (p) => w[Math.min(w.length - 1, Math.floor(p * w.length))], top = (k) => Math.max(...in_.map((x) => x[k])), low = (k) => Math.min(...in_.map((x) => x[k]));
  say(what.padEnd(10), ((b.t - a.t) / 1000).toFixed(0).padStart(4), 's, ticks', b.n - a.n, 'mean', ((b.us - a.us) / (b.n - a.n) / 1000).toFixed(3), 'ms; longest of each second: half under', ms(q(0.5)), '95 of 100 under', ms(q(0.95)), 'LONGEST', ms(q(1)), 'ms; over 50 ms:', b.over - a.over, '; memory in use', mb(low('use')) + '..' + mb(top('use')), 'held', mb(low('held')) + '..' + mb(top('held')), 'MB, at its end', mb(b.use), mb(b.held));
};
const log = () => readFileSync(join(world.dir, 'logs/worldd.log'), 'utf8').split('\n').filter((l) => /edit-check\.town-|compar/.test(l));
try {
  world = await startWorld({ facts: process.env.FACTS, dir, env: { ...env, WORLDD_TOWN_COMPARE_S: process.env.EVERY ?? '150' }, readyMs: 900_000 }); say('ready', process.env.FACTS.split('/').pop());
  const c = await creatorOf(world, join(dir, 'seats')), call = (r) => c.call(r);
  let nodes; for (let k = 0; !nodes; k++) { const file = join(dir, `world${Date.now()}.json`), a = await call({ op: 'export', file }); if (a.ok) nodes = JSON.parse(readFileSync(file, 'utf8')).nodes; else if (a.code !== 'edit.no-copy' || k > 20) throw new Error(short(a, 400)); else await sleep(1500); }
  const ground = Object.entries(nodes.reduce((m, n) => (m[n.parent] = (m[n.parent] ?? 0) + 1, m), {})).sort((a, b) => b[1] - a[1])[0][0];
  for (const [l, n] of [['wren', 'Wren'], ['robin', 'Robin'], ['alder', 'Alder'], ['birch', 'Birch']]) { const s = await seat.pairSeat({ world, dir: join(dir, 'seats'), label: l, name: n, pkg: PKG }); await s.join(); seats.push(s); }
  say(seats.length, 'Souls joined,', nodes.length, 'nodes');
  let going = true; const about = Promise.all(seats.map(async (s, k) => { for (let i = 0; going; i++) { await s.cli('act', `walk:${[[-40, -90], [30, 20], [-20, 40], [60, -30]][(i + k) % 4].join(',')}`, '--wait').catch(() => null); await sleep(500); } }));
  const kids = new Set(nodes.map((n) => n.parent)), loose = nodes.filter((n) => n.parent === ground && !kids.has(n.id) && /:(bench|barrel|crate|bollard|planter|boulder|rock|table|street_lamp|dry.bush|desert.tree|yard.heap|old.car|fan.palm|lot.fence)/.test(n.kind));
  say(loose.length, 'loose things'); if (!loose.length) throw new Error('no loose thing in this world: ' + [...new Set(nodes.map((n) => n.kind))].slice(0, 60).join(' '));
  await sleep(5000);
  const off = process.env.EVERY === '0', most = (from, to, not = []) => { const w = seen.filter((x) => x.t >= from && x.t <= to && !not.some(([a, b]) => x.t >= a && x.t <= b)).map((x) => x.worst); return w.length ? (Math.max(...w) / 1000).toFixed(1) + ' ms of ' + w.length + ' s' : 'none'; };
  if (process.env.PAIRS) for (let round = 1; round <= Number(process.env.ROUNDS); round++) {
    const done = health(world).edit_check.compared.count, take = async (k) => { const at = Date.now(), a = await call({ op: 'edit', ops: [{ op: 'remove', node: loose[Math.floor(k * loose.length)].id }] }); return [at - 500, Date.now() + 2500, a.ok ? 'ok' : short(a, 200)]; };
    const one = await take(0.03 + round * 0.09); await sleep(25_000 - (Date.now() - one[0])); const two = await take(0.07 + round * 0.09);
    if (off) await sleep(55_000); else while (health(world).edit_check.compared.count === done && Date.now() - one[0] < 600_000) await sleep(300);
    const c = health(world).edit_check.compared, end = Date.now(), begun = off ? one[0] + 20_500 : end - c.last_ms; await sleep(4000);
    say(off ? 'NO LOOK' : 'LOOK', 'round', round, '; edits', one[2], two[2], '; longest tick about the first edit', most(one[0], one[1]), '; about the second', most(two[0], two[1]), '; in the look apart from it', most(begun, end, [two]), '; between the first edit and the look', most(one[1], begun), '; look', off ? '-' : c.last_ms + ' ms, differ ' + c.differ);
    await sleep(off ? 5000 : 42_000);
  } else
  for (let round = 1; round <= Number(process.env.ROUNDS ?? 2); round++) {
    const done = health(world).edit_check.compared.count, a = await call({ op: 'edit', ops: [{ op: 'remove', node: loose[Math.floor((round / 5) * loose.length)].id }] });
    say('edit', a.ok ? 'ok' : short(a, 300), JSON.stringify(health(world).edit_check.last_ground));
    const edited = Date.now(); let again = 0;
    if (round % 2 === 0) setTimeout(async () => { const b = await call({ op: 'edit', ops: [{ op: 'remove', node: loose[Math.floor((round / 5 + 0.1) * loose.length)].id }] }).catch((e) => ({ e })); again = Date.now(); say('another edit', b.ok ? 'ok' : short(b, 300)); }, Number(process.env.AGAIN_MS ?? 25_000));
    while (health(world).edit_check.compared.count === done && Date.now() - edited < 1_800_000) await sleep(500);
    const end = Date.now(), of = health(world).edit_check.compared; await sleep(90_000);
    say(JSON.stringify(of), log().slice(-1)[0]);
    const begun = end - of.last_ms; spell('before', Math.max(edited + 3000, begun - 60_000), begun); spell('the look', begun, end); spell('after', end + 1000, end + 30_000); spell('a minute on', end + 60_000, end + 90_000); if (again) say('the other edit came', ((again - begun) / 1000).toFixed(0), 's after the look began,', ((end - again) / 1000).toFixed(0), 's before its end; looks since:', health(world).edit_check.compared.count - done);
  }
  going = false; await about;
} catch (e) { say('ENDS', String(e.stack ?? e).slice(0, 1500)); process.exitCode = 1; }
finally { sampling = false; for (const s of seats) await s.stop().catch(() => {}); await stopCreators(); if (world) await stopWorld(world); say('stopped'); process.exit(process.exitCode ?? 0); }
