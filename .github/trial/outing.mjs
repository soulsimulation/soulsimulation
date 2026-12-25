// TRIAL, never merged (#4932): three Souls with a scripted mind go on an outing by car, ROUNDS times one after the other in one
// world: from the camp to Bombay Beach, on to the pier, out, a walk of their own there, in again, back to the camp, out. Each has a
// home of its own and the built client CLIENT, which the world serves. Nobody else drives in the next round's place: the wheel goes
// round. What happened is counted from the world's own stream, never from what a client said.
//   OUT, CLIENT, V2_BIN, V2_REPLICA_PKG, ROUNDS (3), START ("x,z")
import { copyFileSync, cpSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { spawn } from 'node:child_process';
import { join, resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { startWorld, stopWorld } from '../../tools/playtest/arena/new-engine/world.mjs';
import { closeViewers, pageKey, streamViewer } from '../../tools/playtest/observer/new-engine/stream.mjs';
import { worldOf } from '../../tools/launch-video/scene.mjs';

const dir = resolve(process.env.OUT); rmSync(dir, { recursive: true, force: true }); mkdirSync(dir, { recursive: true });
const t0 = Date.now(), r1 = (v) => +v.toFixed(1), REPO = resolve(import.meta.dirname, '../..');
const say = (what, facts = {}) => console.log(JSON.stringify({ at: r1((Date.now() - t0) / 1000), what, ...facts }));
const ROUNDS = Number(process.env.ROUNDS ?? 3), START = (process.env.START ?? '-93.5,29').split(',').map(Number), yaw = 178 * Math.PI / 180;

// The highway and the streets of the town say that they are roads, driven both ways; the dirt between them and the camp says nothing.
const town = JSON.parse(readFileSync(join(REPO, 'worlds/templates/mars-bombay-beach.json'), 'utf8')), ROADS = [];
for (const b of town.batches) for (const o of b.ops) if (o.op === 'place' && ['core/street@1', 'core/road@1'].includes(o.def) && (o.name === 'highway-111' || o.about?.kind === 'street')) {
  o.params = { ...o.params, drive: 'both' }; ROADS.push({ name: o.name, line: o.shape.path, wide: o.shape.width ?? o.params.width });
}
writeFileSync(join(dir, 'template.json'), JSON.stringify(town)); writeFileSync(join(dir, 'roads.json'), JSON.stringify(ROADS));
const world = { template: join(dir, 'template.json'), map: 'content/worlds/mars/map.json', rows: [{ def: 'core/open-car@1', entry: 'eden:open_car', forms: 'own' }],
  add: [{ op: 'place', def: 'core/open-car@1', name: 'camp-car', p: START, r: +yaw.toFixed(4) }] };

const NAMES = ['Ada', 'Bo', 'Cy'], seat = {}, wrong = [];
// Where each wants to be once it is out at the pier: on the sand at its landward end, and a few steps to both sides of it.
const WISH = { Ada: [-1240, 1801], Bo: [-1246, 1797], Cy: [-1234, 1797] };
const BESIDE = { Ada: [START[0] - 2.8, START[1]], Bo: [START[0] + 2.6, START[1] - 0.6], Cy: [START[0] - 2.6, START[1] + 1.6] };
const check = (ok, what, round) => { say(ok ? 'CHECK ok' : 'CHECK FAILED', { round, of: what }); if (!ok) wrong.push(`round ${round}: ${what}`); return ok; };
const last = (s) => { for (const l of String(s).trim().split('\n').reverse()) { try { return JSON.parse(l); } catch { /* not JSON */ } } return null; };
let w, over = false;
const cli = (k, words, onText) => new Promise((ok) => {
  const p = spawn(process.execPath, [join(seat[k].souls, 'soul.mjs'), ...words], { cwd: seat[k].home, env: seat[k].env, stdio: ['ignore', 'pipe', 'pipe'] }); let out = '';
  const t = setTimeout(() => p.kill('SIGKILL'), 130_000);
  for (const s of [p.stdout, p.stderr]) s.on('data', (d) => { out += d; onText?.(out); });
  p.on('close', (c) => { clearTimeout(t); ok({ code: c, out }); });
});
/** One command of a Soul, its words and the client's whole answer kept in <name>.jsonl. */
const run = async (k, ...words) => { const t = Date.now(), r = await cli(k, words), a = last(r.out) ?? { ok: false, raw: r.out.slice(-600) }; writeFileSync(join(dir, `${k}.jsonl`), JSON.stringify({ at: r1((t - t0) / 1000), ms: Date.now() - t, words, code: r.code, out: r.out.slice(0, 6000) }) + '\n', { flag: 'a' }); return a; };
const code = (a) => (a?.ok === true ? 'ok' : `${a?.code ?? a?.receipt?.reason ?? a?.reason ?? 'no'}: ${String(a?.detail ?? a?.message ?? a?.raw ?? JSON.stringify(a)).slice(0, 260)}`);

async function pair(k) {
  const home = join(dir, 'homes', k), souls = join(home, '.souls'); mkdirSync(souls, { recursive: true });
  copyFileSync(join(w.dir, 'client/soul.mjs'), join(souls, 'soul.mjs'));
  seat[k] = { home, souls, env: { PATH: process.env.PATH, HOME: home, LANG: 'C.UTF-8', BRAIN_MODE: 'fake' } };
  let asked = null;
  const r = await cli(k, ['pair', w.page, '--name', k, '--wait'], (s) => {
    const m = /\bcode"?\W{1,4}([A-Z0-9]{4}-[A-Z0-9]{4})\b/.exec(s); if (!m || asked) return; asked = m[1];
    fetch(new URL('/v1/pair/approve', w.directory), { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ code: asked, confirm: true, test_person: 'owner', name: k }) }).then((x) => say('approved', { name: k, status: x.status }));
  });
  if (r.code !== 0) throw Error(`${k} did not pair (${r.code}): ${r.out.slice(-600)}`);
  const s = await cli(k, ['status']); seat[k].body = /"body"\s*:\s*"([^"]+)"/.exec(s.out)?.[1] ?? null;
  say('paired', { name: k, body: seat[k].body, client: /"(?:client|version)"\s*:\s*"([^"]+)"/.exec(s.out)?.[1] ?? null });
}
const stopAll = async () => { closeViewers(); for (const k of NAMES) if (seat[k]) await cli(k, ['quit']).catch(() => {}); if (w) await stopWorld(w).catch(() => {}); };
const late = setTimeout(async () => { say('TIME IS UP'); await Promise.race([stopAll(), sleep(20_000)]); process.exit(1); }, Number(process.env.MINUTES ?? 85) * 60_000);
let bad = 0;
for (const sig of ['SIGTERM', 'SIGINT', 'SIGHUP']) process.on(sig, async () => { say('told to stop', { sig }); over = true; await Promise.race([stopAll(), sleep(20_000)]); process.exit(1); });
try {
  const { facts } = worldOf(world, dir);
  w = await startWorld({ facts, dir: join(dir, 'world'), history: true });
  cpSync(resolve(process.env.CLIENT), join(w.dir, 'client'), { recursive: true });   // the world serves it in the pinned one's place
  say('the world runs', { bootMs: w.bootMs, client: JSON.parse(readFileSync(join(w.dir, 'client/soul-client.json'), 'utf8')).version });
  for (const k of NAMES) await pair(k);
  // --- the record: the car's course, who sits in it, where each Soul is
  let car = null; const seen = [], sits = [];
  const viewer = await streamViewer({ world: w, pkg: process.env.V2_REPLICA_PKG, onPart: (v) => {
    if (!car) return; const n = v.nodes.get(car); if (!n) return;
    const course = n.course?.length > 1 ? n.course : null, key = JSON.stringify([course ? Buffer.from(course).toString('hex') : null, n.pos, n.rot]);
    if (seen.at(-1)?.key !== key) seen.push({ key, until: v.played, course, pos: n.pos, rot: n.rot });
    const inside = NAMES.filter((k) => v.nodes.get(pageKey(seat[k].body))?.parent === car).join(','); if (sits.at(-1)?.inside !== inside) sits.push({ us: v.played, inside });
  } });
  await viewer.until((v) => [...v.nodes.values()].some((n) => /open_car/.test(n.kind)), 90_000);
  car = [...viewer.nodes.values()].find((n) => /open_car/.test(n.kind)).id;
  await viewer.until(() => seen.length > 0, 60_000);
  const { courseAt } = await import('replica');
  const placed = (r, t) => { if (r.course) { try { const v = courseAt(r.course, BigInt(Math.floor(t))); return { x: Number(v[0]) / 1e6, y: Number(v[1]) / 1e6, z: Number(v[2]) / 1e6, yaw: Number(v[6]) / 180_000 * Math.PI }; } catch { /* not yet under way */ } } return { x: r.pos[0] / 1e6, y: r.pos[1] / 1e6, z: r.pos[2] / 1e6, yaw: 2 * Math.atan2(r.rot[2], r.rot[0]) }; };
  const begun = (r, t) => { try { courseAt(r.course, BigInt(Math.floor(t))); return true; } catch { return false; } };
  // before a way begins it is still on the one before it, as the page draws it
  const placedOf = (rs, k, t) => { while (k > 0 && rs[k].course && rs[k - 1].course && !begun(rs[k], t)) k--; return placed(rs[k], t); };
  const nowCar = () => placedOf(seen, seen.length - 1, Date.now() * 1000), off = (p, g) => Math.hypot(p.x - g[0], p.z - g[1]);
  const where = (k) => { const n = viewer.nodes.get(pageKey(seat[k].body)); if (!n) return null; if (n.parent === car) return 'in the car'; if (n.course?.length > 1) { try { const c = courseAt(n.course, BigInt(Date.now() * 1000)); return { x: Number(c[0]) / 1e6, z: Number(c[2]) / 1e6 }; } catch { /* stands */ } } return { x: n.pos[0] / 1e6, z: n.pos[2] / 1e6 }; };
  const aboard = () => NAMES.filter((k) => where(k) === 'in the car');
  /** The client's answer may be here before the public stream shows it: waits up to 10 s for the stream, and says how long, ms. */
  const seenAboard = async (n) => { const t = Date.now(); while (aboard().length !== n && Date.now() - t < 10_000) await sleep(50); return { ok: aboard().length === n, ms: Date.now() - t }; };
  const id = (await run('Ada', 'find', 'open car')).found?.find((r) => /open.car/.test(`${r.kind} ${r.name}`))?.id; if (!id) throw Error('no car is found');
  for (const q of [['help', 'drive'], ['can', 'drive:the camp'], ['find', 'the pier'], ['find', 'the camp']]) say('asked', { words: q.join(' '), answer: JSON.stringify(await run('Ada', ...q)).slice(0, 700) });

  // --- what each Soul's mind does, as its help page says it
  // With a listener open the client gives back at once what takes long or has no length, still running: then it waits on that.
  const settled = async (k, a) => { for (let n = 0; n < 6 && a.stillRunning && a.sequence; n++) a = { sequence: a.sequence, ...(await run(k, 'receipt', String(a.sequence), '--wait')) }; return a.stillRunning ? { ok: false, code: 'still-running' } : a.phase === 'refused' ? { ...a, ok: false } : a; };
  const act = async (k, ...words) => settled(k, await run(k, ...words, '--wait'));
  const goTo = async (k, p, near = 2.5) => { for (let n = 0; n < 5; n++) { const a = await act(k, 'walk', p.map(r1).join(',')), at = where(k); if (at && at !== 'in the car' && off(at, p) < near) return true; if (!a.ok) say('walks not', { who: k, answer: code(a) }); await sleep(1500); } return false; };
  const getsIn = async (k, how) => { for (let n = 0; n < 6; n++) { const a = await act(k, 'act', `${how}:${id}`); if (a.ok) return true; say('is not in', { who: k, how, answer: code(a) }); await act(k, 'act', `walk:${id}`); await sleep(1500); } return false; };
  /** Gets in as its help page says, and believes the answer: `ok` means it sits, by the world's own stream. */
  const getsInOnce = async (round, k, how) => {
    for (let n = 0; n < 6; n++) {
      const t = Date.now(), a = await run(k, 'act', `${how}:${id}`, '--wait'), ms = Date.now() - t;
      if (a.ok !== true) { say('is not in', { who: k, how, answer: code(a) }); await sleep(1500); continue; }
      const at = Date.now(); while (where(k) !== 'in the car' && Date.now() - at < 10_000) await sleep(50);
      check(a.phase === 'done' && where(k) === 'in the car', `${k}'s "${how} --wait" answered ok as ${a.phase} after ${r1(ms / 1000)} s, and it sits in the car (the stream ${Date.now() - at} ms later)`, round); return true;
    }
    return false;
  };
  const getsOut = async (k) => { for (let n = 0; n < 8; n++) { const a = await act(k, 'act', 'rise'); if (a.ok) return true; say('is not out', { who: k, answer: code(a) }); await sleep(1500); } return false; };
  // Everybody's listener is open the whole time, as an agent's is. What it brings is kept with the hour it came.
  const heard = Object.fromEntries(NAMES.map((k) => [k, []]));
  for (const k of NAMES) (async () => { while (!over) { const a = await cli(k, ['next', '--within', '60s']); for (const l of a.out.split('\n')) { try { const e = JSON.parse(l); if (e.kind) { heard[k].push({ at: Date.now(), kind: e.kind, what: e.what, words: l.slice(0, 400) }); writeFileSync(join(dir, 'heard.jsonl'), JSON.stringify({ at: r1((Date.now() - t0) / 1000), who: k, ...e }) + '\n', { flag: 'a' }); } } catch { /* nothing came */ } } await sleep(200); } })();
  /** The driver sets off once `look` has both others at 0 m from it, the only sign it gives of who sits in the car. */
  const seesAll = async (k) => { let words = ''; for (const end = Date.now() + 60_000; Date.now() < end; await sleep(1000)) { const a = await run(k, 'look'); words = `${a.ride} | near: ${(a.souls_near ?? []).join(', ')}`; if (NAMES.filter((n) => n !== k).every((n) => words.includes(`${n} (0 m)`))) return words; } return `NOT ALL: ${words}`; };
  const drives = async (round, driver, to, name, blind = false) => {
    const riders = NAMES.filter((k) => k !== driver), saw = blind ? `asks at once, with ${aboard().join(', ')} in it` : await seesAll(driver), from = Date.now(), inside = aboard(); say('the driver sees', { round, words: saw });
   
    if (!blind) check(inside.length === 3, `all three sit in it before it sets off for ${name}: ${inside.join(', ')}`, round);
    let end = null, again = 0;
    for (; again < 4 && !end; again++) {
      const a = await run(driver, 'act', `drive:${to}`); if (!a.sequence) { say('the drive is refused', { round, to: name, answer: code(a) }); await sleep(3000); continue; }
      let r = a; for (let n = 0; n < 12; n++) { r = await run(driver, 'receipt', String(a.sequence), '--wait'); if (r.phase !== 'running' && !/"answer":"accepted"/.test(JSON.stringify(r.receipt?.answers?.at(-1) ?? ''))) break; }
      say('the drive ended', { round, to: name, reason: r.reason ?? r.receipt?.reason, detail: String(r.detail ?? r.receipt?.detail ?? '').slice(0, 300), raw: r.reason ? undefined : JSON.stringify(r).slice(0, 500) });
      if ((r.reason ?? r.receipt?.reason) === 'completed') end = r;
    }
    const to_ = Date.now(); check(!!end, `the driver's act for ${name} ends completed (tries: ${again})`, round);
    return { name, from, to: to_, tries: again, riders };
  };

  /** What the car did between two moments, from its courses. */
  const count = (round, d) => {
    const recs = seen.map((r) => ({ ...r, since: r.until - 5e5 })), step = 50_000, rows = [], from = d.from * 1000, to = d.to * 1000;
    for (let t = from, k = 0; t <= to; t += step) { while (k + 1 < recs.length && recs[k + 1].since <= t) k++; rows.push({ t, ...placedOf(recs, k, t) }); }
    const turn = (a, b) => Math.abs(Math.atan2(Math.sin(b.yaw - a.yaw), Math.cos(b.yaw - a.yaw))) * 180 / Math.PI;
    rows.forEach((b, i) => { const a = rows[i - 1] ?? b; b.d = Math.hypot(b.x - a.x, b.z - a.z); b.w = turn(a, b); });
    const goes = rows.map((r) => r.d > 0.0025), first = goes.indexOf(true), end = goes.lastIndexOf(true), stands = [];
    for (let i = first; i <= end; i++) if (!goes[i]) { let j = i; while (!goes[j]) j++; const s = (j - i) * step / 1e6; if (s >= 0.3) stands.push({ s: r1(s), after: r1((rows[i].t - from) / 1e6), at: [r1(rows[i].x), r1(rows[i].z)] }); i = j; }
    const by = (p) => ROADS.map((r) => { let best = null; for (let i = 0; i + 1 < r.line.length; i++) { const [a, b] = [r.line[i], r.line[i + 1]], e = [b[0] - a[0], b[1] - a[1]], l = Math.hypot(...e) || 1, u = Math.max(0, Math.min(l, ((p.x - a[0]) * e[0] + (p.z - a[1]) * e[1]) / l)), o = [p.x - a[0] - e[0] / l * u, p.z - a[1] - e[1] / l * u], f = Math.hypot(...o); if (!best || f < best.off) best = { name: r.name, off: f, right: -Math.cos(p.yaw) * o[0] + Math.sin(p.yaw) * o[1], wide: r.wide }; } return best; });
    const on = { highway: [0, 0, 0], streets: [0, 0, 0] }; let open = 0, left = 0, leftAt = null;
    for (const p of rows) { const all = by(p).filter((x) => x.off <= x.wide / 2); if (!all.length) { open += p.d; left = 0; continue; } const right = all.some((x) => x.right > 0), n = all.find((x) => x.right > 0) ?? all[0], s = on[n.name === 'highway-111' ? 'highway' : 'streets'];
      s[0] += p.d; if (right) { s[1] += p.d; left = 0; } else { left += p.d; if (left > 8 && !leftAt) leftAt = [r1(p.x), r1(p.z), n.name]; } if (Math.abs(n.right - n.wide / 4) < 0.5) s[2] += p.d; }
    const during = sits.filter((s, i) => s.us <= rows[end]?.t && (sits[i + 1]?.us ?? Infinity) >= rows[Math.max(0, first)]?.t).map((s) => s.inside), share = ([m, r, l]) => ({ metres: Math.round(m), rightOfMiddle: m ? `${(100 * r / m).toFixed(1)} %` : null, inLane: m ? `${(100 * l / m).toFixed(1)} %` : null });
    const m = rows.reduce((s, r) => s + r.d, 0), t = (rows[end]?.t - rows[first]?.t) / 1e6, far = rows.reduce((a, b) => (b.d > a.d ? b : a)), bend = rows.reduce((a, b) => (b.w > a.w ? b : a));
    const out = { drive: d.name, setsOffAfterS: r1((rows[first]?.t - from) / 1e6), goesFrom: Math.round(rows[first]?.t / 1000), goesTo: Math.round(rows[end]?.t / 1000), seconds: r1(t), metres: Math.round(m), mean: r1(m / t), highway: share(on.highway), streets: share(on.streets), openGroundM: Math.round(open), left8mAt: leftAt, standsOnTheWay: stands, longestStandS: Math.max(0, ...stands.map((s) => s.s)), biggestStepMm: Math.round(far.d * 1000), biggestTurnDeg: r1(bend.w), stepAt: [r1(far.x), r1(far.z)], turnAt: [r1(bend.x), r1(bend.z)], aboard: during, startsUs: rows[first]?.t, endsUs: rows[end]?.t };
    say('COUNTED', { round, ...out }); writeFileSync(join(dir, `round-${round}-${d.name.replace(/\W+/g, '-')}.json`), JSON.stringify(rows.map((r) => [r.t, +r.x.toFixed(3), +r.z.toFixed(3), +r.yaw.toFixed(4), +r.y.toFixed(3)])));
    check(during.length === 1 && during[0] === NAMES.join(','), `all three sit in it all the way to ${d.name}: ${during.join(' | ')}`, round);
    check(out.longestStandS <= 10, `no stand over 10 s on the way to ${d.name}: ${out.longestStandS} s`, round);
    // 9 m/s are 450 mm in 50 ms; at 9 m/s in a bend of 40 m it turns 0.6 degrees, in its tightest circle at 3 m/s 1.9
    check(out.biggestStepMm <= 500 && out.biggestTurnDeg <= 5, `no jump on the way to ${d.name}: ${out.biggestStepMm} mm and ${out.biggestTurnDeg} degrees in 50 ms at most`, round);
    for (const [k, v] of Object.entries(on)) if (v[0] > 20) check(v[1] / v[0] >= 0.95, `right side on the ${k} on the way to ${d.name}: ${(100 * v[1] / v[0]).toFixed(1)} %`, round);
    return out;
  };

  await Promise.all(NAMES.map((k) => goTo(k, BESIDE[k])));
  for (let round = 1; round <= ROUNDS; round++) {
    const driver = NAMES[(round - 1) % 3], riders = NAMES.filter((k) => k !== driver), began = Date.now(), before = wrong.length, sum = [];
    say('ROUND', { round, driver, wish: 'drive to Bombay Beach, get out at the pier, come back' });
    const allIn = async (where_) => { const t = Date.now(); await getsIn(driver, 'ride'); await Promise.all(riders.map((k) => getsIn(k, 'board'))); const took = r1((Date.now() - t) / 1000), all = await seenAboard(3); check(all.ok, `all three are in at ${where_}, ${took} s after the call, the stream shows it ${all.ms} ms later`, round); };
    const allOut = async (d, where_, wish) => {
      // The driver gets out once its act has ended; a rider once its listener says that the car stands, after 40 s in any case.
      const stood = Date.now(), outs = await Promise.all(NAMES.map(async (k) => {
        if (k !== d.riders[0] && k !== d.riders[1]) return getsOut(k);
        let e = null; for (const end = Date.now() + 40_000; Date.now() < end && !e; await sleep(200)) e = heard[k].find((x) => x.what === 'ride-stands' && x.at > d.to - 3000);
        say('told that it stands', { round, who: k, afterS: e ? r1((e.at - d.to) / 1000) : null, words: e?.words.slice(0, 260) }); check(!!e, `${k} is told that the car stands at ${where_}`, round);
        return getsOut(k);
      }));
      const none = await seenAboard(0); check(outs.every(Boolean) && none.ok, `everybody gets out at ${where_}, the stream shows it ${none.ms} ms later${none.ok ? '' : `: ${aboard()}`}`, round);
      const there = await Promise.all(NAMES.map((k) => goTo(k, wish[k])));
      for (const [i, k] of NAMES.entries()) { const p = where(k); check(there[i], `${k} is where it wants to be at ${where_}: ${p && p !== 'in the car' ? `${r1(off(p, wish[k]))} m off` : p}`, round); }
      say('out', { round, place: where_, seconds: r1((Date.now() - stood) / 1000), car: [r1(nowCar().x), r1(nowCar().z)], walkedAtMost: Math.max(...NAMES.map((k) => r1(off(nowCar(), wish[k])))) });
    };
    /** The driver is in and asks to drive as soon as the others have asked to get in: they still walk to the car. */
    const blindIn = async (where_) => { await getsInOnce(round, driver, 'ride'); const t = Date.now(), all = Promise.all(riders.map((k) => getsInOnce(round, k, 'board'))); await sleep(1500); say('the driver asks', { round, place: where_, askedToGetInMsAgo: Date.now() - t, in: aboard() }); return { all }; };
    await allIn('the camp'); if (round === 1) say('inspect the full car', { answer: JSON.stringify(await run('Bo', 'inspect', id)).slice(0, 1500) });
    { const d = await drives(round, driver, 'Bombay Beach', 'Bombay Beach'); sum.push(count(round, d)); }
    { const d = await drives(round, driver, 'the pier', 'the pier'); const c = nowCar(), was = sum[0]; await allOut(d, 'the pier', WISH); sum.push(count(round, d)); { const gap = r1((sum[1].goesFrom - was.goesTo) / 1000); check(gap < 10, `it stands ${gap} s between two goals`, round); } say('the car at the pier', { round, stands: [r1(c.x), r1(c.z)], fromTheWalkers: r1(off(c, WISH.Ada)) }); }
    await sleep(12_000);
    await run(driver, 'say', `${riders.join(' and ')}, I am driving back to the camp now, please get in.`);
    const riding = await blindIn('the pier');
    { const d = await drives(round, driver, START.join(','), 'the camp', true); await riding.all; await allOut(d, 'the camp', BESIDE); sum.push(count(round, d)); const c = nowCar(); check(off(c, START) < 8, `the car is back where it set off: ${r1(off(c, START))} m off`, round); }
    say(wrong.length === before ? 'ROUND PASSED' : 'ROUND FAILED', { round, driver, minutes: r1((Date.now() - began) / 60_000), driveSeconds: sum.map((s) => s.seconds), metres: sum.map((s) => s.metres), failed: wrong.slice(before) });
  }
  // nobody is told to get out while the car goes: where it was as each line came, by its own course
  for (const k of NAMES) for (const e of heard[k].filter((x) => x.what === 'ride-stands')) {
    const at = (ms) => placedOf(seen, Math.max(0, seen.findLastIndex((r) => r.until / 1000 - 500 <= ms)), ms * 1000), a = at(e.at - 600), b = at(e.at - 300), gone = Math.hypot(a.x - b.x, a.z - b.z);
    check(gone < 0.05, `${k} was told that the car stands as it stood: it went ${Math.round(gone * 1000)} mm in the 300 ms before`, 'all');
  }
  writeFileSync(join(dir, 'record.json'), JSON.stringify({ car, bodies: Object.fromEntries(NAMES.map((k) => [k, seat[k].body])), sits }));
  await sleep(8000);   // the last records reach the history
} catch (e) { bad = 1; say('failed', { why: String(e.stack ?? e).slice(0, 1500) }); }
finally {
  over = true; clearTimeout(late); await stopAll();
  const logs = join(dir, 'world/logs'); if (existsSync(logs)) for (const f of readdirSync(logs)) for (const l of readFileSync(join(logs, f), 'utf8').split('\n')) if (/no way round|does not go|panick|overrun/i.test(l)) console.log(`LOG ${f}: ${l.slice(0, 240)}`);
}
say('END', { failed: wrong.length, of: wrong }); process.exit(bad || wrong.length ? 1 : 0);
