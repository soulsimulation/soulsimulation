// Trial, never merged (soul #695): a lamp beside, against and between things in rooms, chosen by the client before and by the new one, in a local copy of a world's template.
// node indoors.mjs <template> <out> <work>; made-up people, fake minds, loopback only.
import { spawn } from 'node:child_process';
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { startWorld, stopWorld } from './new-engine/world.mjs';
const [template, out, work] = process.argv.slice(2).map((a, i) => (i ? resolve(a) : a)), PKG = process.env.V2_REPLICA_PKG, MOST = Number(process.env.MOST ?? 45);
mkdirSync(out, { recursive: true }); mkdirSync(work, { recursive: true });
const t0 = Date.now(), sleep = (ms) => new Promise((r) => setTimeout(r, ms)), say = (...a) => console.log(((Date.now() - t0) / 1000).toFixed(1).padStart(6), ...a);
const top = join(work, 'A'), home = join(top, '.souls'); mkdirSync(home, { recursive: true });
const run = (src, args, { onText, ms = 240_000 } = {}) => new Promise((ok) => {
  const p = spawn(process.execPath, args.map((a, i) => (i ? String(a) : join(src, a))), { env: { PATH: process.env.PATH, HOME: top, SOULS_HOME: home, SOULS_REPLICA_PKG: PKG, BRAIN_MODE: 'fake', TMPDIR: process.env.TMPDIR ?? '/tmp' }, cwd: work, stdio: ['ignore', 'pipe', 'pipe'] });
  let o = '', e = ''; const t = setTimeout(() => p.kill('SIGKILL'), ms);
  p.stdout.on('data', (d) => { o += d; onText?.(o); }); p.stderr.on('data', (d) => { e += d; }); p.on('close', (code) => { clearTimeout(t); ok({ code, o, e }); });
});
const HEAD = join(process.env.SOULS_DIR, 'src'), OLD = join(process.env.OLD_DIR, 'src'); let which = OLD;
const god = async (...w) => { const r = await run(which, ['creator/souls-god.mjs', ...w]); try { return JSON.parse(r.o); } catch { for (const l of r.o.trim().split('\n').reverse()) try { return JSON.parse(l); } catch { /* the next line */ } return { ok: false, raw: (r.o + r.e).slice(-400) }; } };
const facts = {}, note = (name, v) => { facts[name] = v; writeFileSync(join(out, 'rooms.json'), JSON.stringify(facts, null, 1)); say(name, JSON.stringify(v).slice(0, 1500)); };
const K = (n) => String(n?.kind ?? '').split('@')[0];
let nth = 0; const snap = async () => { await god('describe'); const f = join(work, `s${nth++}.json`); await god('export', f); return new Map(JSON.parse(readFileSync(f, 'utf8')).nodes.map((n) => [n.id, n])); };
const inRing = (r, x, z) => { let c = false; for (let i = 0, j = r.length - 1; i < r.length; j = i++) if ((r[i][1] > z) !== (r[j][1] > z) && x < ((r[j][0] - r[i][0]) * (z - r[i][1])) / (r[j][1] - r[i][1]) + r[i][0]) c = !c; return c; };
const toEdge = (r, x, z) => Math.min(...r.map((a, i) => { const b = r[(i + 1) % r.length], v = [b[0] - a[0], b[1] - a[1]], L = v[0] ** 2 + v[1] ** 2, s = L ? Math.max(0, Math.min(1, ((x - a[0]) * v[0] + (z - a[1]) * v[1]) / L)) : 0; return Math.hypot(x - a[0] - s * v[0], z - a[1] - s * v[1]); }));
let world = null;
try {
  world = await startWorld({ template, dir: join(work, 'world'), env: { V2_BIN: process.env.V2_BIN, V2_REPLICA_PKG: PKG, V2_WEB: process.env.V2_WEB }, readyMs: 300_000 });
  say('world stands');
  const grant = `creator-${JSON.parse(readFileSync(join(world.dir, 'world/world.json'), 'utf8')).creator}`; let done = false;
  const paired = await run(OLD, ['pair/pair.mjs', '--directory', world.directory, '--world', world.world, '--gateway', world.gateway, '--device', 'n44', '--label', 'n44', '--creator', grant], { onText: async (o) => {
    const asked = o.split('\n').map((l) => { try { return JSON.parse(l); } catch { return null; } }).find((j) => j?.step === 'approve'); if (!asked || done) return; done = true;
    await fetch(new URL('/v1/pair/approve', world.directory), { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ code: asked.code, confirm: true, test_person: 'Ada' }) });
  } });
  if (paired.code !== 0) throw new Error(`pairing: ${paired.o.slice(-300)} ${paired.e.slice(-300)}`);
  for (let i = 0; i < 60; i++) { const s = await god('status'); if (s?.connected && s?.ok) break; await sleep(1000); }
  const s0 = await snap(), all = [...s0.values()], ringOf = (n) => (K(n) === 'eden:room' && Array.isArray(n.fields?.[11]) && n.fields[11].length > 2 ? n.fields[11].map((p) => p.map(Number)) : null);
  const inRooms = (test) => all.filter((n) => test(K(n)) && n.pose && n.pose.slot === undefined && ringOf(s0.get(n.parent))), some = (l) => Array.from({ length: Math.min(MOST, l.length) }, (_, i) => l[Math.floor((i * l.length) / Math.min(MOST, l.length))]);
  const chairs = some(inRooms((k) => k === 'eden:chair')), rooms = some(all.filter((n) => ringOf(n))), at2 = (n) => [Number(n.pose.at[0]), Number(n.pose.at[2])].map((v) => v / 1000);
  // two beds of one room, 1.6 m apart at least; then two chairs, where there are not enough beds
  const pairs = [], paired2 = new Set(), pairUp = (l) => { for (const a of l) for (const b of l) if (pairs.length < MOST && a.id < b.id && a.parent === b.parent && !paired2.has(a.parent) && Math.hypot(at2(a)[0] - at2(b)[0], at2(a)[1] - at2(b)[1]) > 1600) { paired2.add(a.parent); pairs.push([a, b]); } };
  pairUp(inRooms((k) => /(bed|bunk)$/.test(k))); const beds = pairs.length; pairUp(inRooms((k) => /(chair|stool)$/.test(k)));
  const entry = readdirSync(join(home, 'kinds'), { recursive: true }).filter((f) => String(f).endsWith('.json')).map((f) => { try { return JSON.parse(readFileSync(join(home, 'kinds', String(f)), 'utf8')); } catch { return null; } }).find((e) => String(e?.kind).split('@')[0] === 'eden:lamp_post');
  const half = Math.max(...(entry?.geometry?.bounds_mm ?? [500, 0, 500]).filter((_, i) => i !== 1)) / 2;
  note('the world', { nodes: all.length, rooms: all.filter((n) => ringOf(n)).length, chairs_in_rooms: inRooms((k) => k === 'eden:chair').length, picked: { chairs: chairs.length, rooms: rooms.length, pairs: pairs.length, of_beds: beds }, lampHalfMm: half });
  const turn = ([x, z], a) => [x * Math.cos(a) + z * Math.sin(a), -x * Math.sin(a) + z * Math.cos(a)], yawOf = (q) => 2 * Math.atan2(Number(q?.[2] ?? 0), Number(q?.[0] ?? 1));
  const doors = new Map(); for (const n of all) if (K(n) === 'eden:room' && Array.isArray(n.fields?.[22])) doors.set(n.parent, [...(doors.get(n.parent) ?? []), ...n.fields[22].map((r) => ({ c: [Number(r[2]), Number(r[3])], a: (Number(r[4]) / 1000) * (Math.PI / 180), w: Number(r[5]) }))]);
  /** Where a lamp at `p` (mm, its parent's frame) stands to `room`: 'in', 'over its wall', 'outside'; and whether in a doorway of that storey. */
  const judge = (parent, p, a, room) => {
    const ring = ringOf(room); if (parent !== room.id) return { where: 'another parent' };
    if (!inRing(ring, ...p)) return { where: 'outside' };
    const need = half * (Math.abs(Math.cos(a)) + Math.abs(Math.sin(a))), q = turn(p, yawOf(room.pose?.orientation)).map((v, i) => v + at2(room)[i]);
    const door = (doors.get(room.parent) ?? []).some((d) => { const [u, k] = turn([q[0] - d.c[0], q[1] - d.c[1]], -d.a); return Math.abs(u) < d.w / 2 && Math.abs(k) < 800; });
    return { where: toEdge(ring, ...p) < need - 1 ? 'over its wall' : 'in', door };
  };
  const SORTS = { near: chairs.map((n) => [['--near', n.id], s0.get(n.parent)]), against: chairs.map((n) => [['--against', n.id], s0.get(n.parent)]), 'against the room itself': rooms.map((n) => [['--against', n.id], n]), 'between two': pairs.map(([a, b]) => [['--between', a.id, b.id], s0.get(a.parent)]) };
  const live = [];
  for (const [name, src] of [['0.6.37', OLD], ['this head', HEAD]]) {
    if (src !== which) { await god('quit'); await sleep(3000); which = src; for (let i = 0; i < 60; i++) { const s = await god('status'); if (s?.connected && s?.ok) break; await sleep(1000); } await god('describe'); }
    for (const [sort, l] of Object.entries(SORTS)) {
      const c = { asked: 0, in: 0, in_a_doorway: 0 }, eg = {}; let ms = 0;
      for (const [words, room] of l) {
        const b = Date.now(), r = await god('check', 'place', 'eden:lamp_post', ...words), h = r.chose, o = Array.isArray(h?.at) ? { in: h.in, at: (h.at.length === 3 ? h.at : [h.at[0], 0, h.at[1]]).map((v) => v * 1000), yaw: (h.yaw ?? 0) * 1000 } : null; ms += Date.now() - b; c.asked++;
        if (o && Array.isArray(o.at)) { const j = judge(String(o.in), [o.at[0], o.at[2]], ((o.yaw ?? 0) / 1000) * (Math.PI / 180), room); c[j.where] = (c[j.where] ?? 0) + 1; if (j.door) c.in_a_doorway++; if (!r.ok) { const k = `then refused: ${r.code}`; c[k] = (c[k] ?? 0) + 1; } else if (src === HEAD && j.where === 'in' && live.filter((x) => x.sort === sort).length < 10) live.push({ sort, words, room: room.id }); }
        else { const k = `refused: ${r.code ?? 'no answer'}`; c[k] = (c[k] ?? 0) + 1; eg[k] ??= String(r.detail ?? r.raw).slice(0, 160); }
      }
      note(`${name}, ${sort}`, { ...c, msEach: Math.round(ms / Math.max(1, l.length)), ...(Object.keys(eg).length ? { eg } : {}) });
    }
  }
  const made = [], refusedLive = {};
  for (const x of live) { const r = await god('place', 'eden:lamp_post', ...x.words); if (!r.ok) { refusedLive[`${x.sort}: ${r.code}`] = (refusedLive[`${x.sort}: ${r.code}`] ?? 0) + 1; say('  refused by the world', x.words.join(' '), r.code, String(r.detail).slice(0, 200)); continue; } made.push({ ...x, id: Object.values(r.names)[0] }); }
  await sleep(1500); const s1 = await snap(); const c = {};
  for (const m of made) { const n = s1.get(m.id), j = n ? judge(n.parent, at2(n), yawOf(n.pose.orientation), s0.get(m.room)) : { where: 'gone' }; const k = `${m.sort}: ${j.where}${j.door ? ', in a doorway' : ''}`; c[k] = (c[k] ?? 0) + 1; }
  note('really placed, as the world has them', { placed: made.length, of: live.length, ...c, refused: refusedLive });
  for (const _ of made) await god('undo'); await sleep(1500); note('after undoing each', { nodes: (await snap()).size, before: s0.size });
} catch (e) { facts.failed = String(e.stack ?? e).slice(0, 1200); say('FAILED', facts.failed); }
await god('quit').catch(() => {}); if (world) await Promise.race([stopWorld(world).catch(() => {}), sleep(15_000)]);
say('done'); process.exit(facts.failed ? 1 : 0);
