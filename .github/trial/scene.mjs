// TRIAL, never merged: R5's scene in Eden without a browser: ten Souls who draw from eight commands, two plain readers of the stream.
// Each Soul draws from a list of its own seed, so two versions are asked the same things in the same order.
import { appendFileSync, cpSync, existsSync, mkdirSync, readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { startWorld, stopWorld } from '../../tools/playtest/arena/new-engine/world.mjs';
import { pairSeat } from '../../tools/playtest/arena/new-engine/seat.mjs';

const [out, seed, seconds] = [process.argv[2], Number(process.argv[3]), Number(process.argv[4])];
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const say = (...a) => console.log(new Date().toISOString().slice(11, 23), ...a);
mkdirSync(out, { recursive: true });
const world = await startWorld({ template: 'worlds/templates/eden-2026.json', dir: join(out, 'w'), history: true });
say('world up after', world.bootMs, 'ms');
const names = ['Ada', 'Bo', 'Cy', 'Dee', 'Eli', 'Fay', 'Gus', 'Hal', 'Ivo', 'Jo'], seats = {};
for (const n of names) {
  const s = seats[n] = await pairSeat({ world, dir: join(out, 's'), label: n.toLowerCase(), name: n });
  const j = await s.join();
  if (!j.body) throw new Error(`${n} is not in the world: ${JSON.stringify(j).slice(0, 600)}`);
  say(n, 'joined', j.body);
}
const health = () => { try { return JSON.parse(readFileSync(join(world.dir, 'world/health.json'), 'utf8')); } catch { return null; } };
const rng = (a) => () => {
  a = (a + 0x6d2b79f5) | 0;
  let t = Math.imul(a ^ (a >>> 15), 1 | a);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
};
const spots = [[0, 20], [24, -6], [53, 4], [66, 5], [92, 20], [-20, 8], [10, -20], [14, 18], [40, 0], [-30, 118]], tally = {};
let going = true;
const mind = async (n, k) => {
  const r = rng(seed * 1000 + k), pick = (a) => a[Math.floor(r() * a.length)];
  while (going) {
    const near = pick(spots).map((x) => (x + r() * 4 - 2).toFixed(1)).join(','), at = pick(spots).join(',');
    const word = pick(['Good morning.', 'What a street.', 'Shall we sit?']), rest = 500 + r() * 1500;
    const w = pick([['walk', near, '--wait'], ['walk', at, '--wait'], ['act', 'sit:bench', '--wait'], ['act', 'sit:chair', '--wait'],
      ['act', 'dance', 'for=10s', '--wait'], ['act', 'wave', '--wait'], ['say', word], ['act', 'rise', '--wait']]);
    const t = Date.now(), a = await seats[n].cli(...w).catch((e) => ({ ok: false, code: String(e).slice(0, 80) }));
    const did = a?.ok === true ? 'ok' : `${a?.code ?? a?.reason ?? a?.phase ?? 'no'}`;
    appendFileSync(join(out, 'commands.jsonl'), JSON.stringify([new Date(t).toISOString(), Date.now() - t, n, w.join(' '), did]) + '\n');
    const key = `${w.slice(0, w[0] === 'act' ? 2 : 1).join(' ')}: ${did}`;
    tally[key] = (tally[key] ?? 0) + 1;
    await sleep(rest);
  }
};
// A viewer without a picture: the stream's pointer twice a second and each new file it finds, read through the front
// door; how long nothing new came.
const stood = [];
const viewer = async (v) => {
  const got = new Set();
  let since = Date.now();
  while (going) {
    try {
      const p = await (await fetch(`${world.page}views/world.json`, { cache: 'no-store' })).json(), folder = join(world.dir, 'world', p.stream);
      let news = 0;
      for (const g of existsSync(join(folder, 'g')) ? readdirSync(join(folder, 'g')) : []) {
        for (const f of readdirSync(join(folder, 'g', g)).sort((a, b) => Number(b) - Number(a)).slice(0, 4)) {
          if (got.has(`${g}/${f}`)) continue;
          got.add(`${g}/${f}`); news++;
          await (await fetch(`${world.page}${p.stream}g/${g}/${f}`)).arrayBuffer();
        }
      }
      if (news) { const ms = Date.now() - since; if (got.size > 8 && ms > 2000) stood.push([v, new Date(since).toISOString(), ms]); since = Date.now(); }
    } catch (e) { stood.push([v, new Date().toISOString(), String(e).slice(0, 80)]); }
    await sleep(500);
  }
  say('viewer', v, 'read', got.size, 'files');
};
const h0 = health(), t0 = Date.now();
const watch = setInterval(() => { const h = health(); if (h) appendFileSync(join(out, 'health.jsonl'), JSON.stringify({ at: new Date().toISOString(), h }) + '\n'); }, 500);
say('SCENE begins');
const all = [...names.map(mind), viewer('a'), viewer('b')];
while (Date.now() - t0 < seconds * 1000) await sleep(1000);
going = false; clearInterval(watch);
const h = health(), ms = (x) => (x == null ? null : Math.round(x / 1000));
say('SCENE', JSON.stringify({ ticks: h.ticks.count - h0.ticks.count, late: h.over_budget - h0.over_budget, longestMs: ms(h.ticks.max_us), beforeLongestMs: ms(h0.ticks.max_us),
  bodiesMs: ms(h.phases?.bodies?.max_us), commitMs: ms(h.phases?.commit?.max_us), lagMs: ms(h.tick_lag?.max_us), stalls: h.stalled ?? null, stream: h.stream_named ?? null,
  commands: Object.values(tally).reduce((a, b) => a + b, 0) }));
say('TALLY', JSON.stringify(tally));
say('VIEWER STOOD', stood.length, JSON.stringify(stood.slice(0, 30)));
await Promise.race([Promise.all(all), sleep(20_000)]);
cpSync(join(world.dir, 'logs/worldd.log'), join(out, 'worldd.log'));
await stopWorld({ pid: world.pid, link: world.link });
process.exit(0);
