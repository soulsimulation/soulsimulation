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
  const entry = readdirSync(join(home, 'kinds'), { recursive: true }).filter((f) => String(f).endsWith('.json')).map((f) => { try { return JSON.parse(readFileSync(join(home, 'kinds', String(f)), 'utf8')); } catch { return null; } }).find((e) => String(e?.kind).split('@')[0] === 'eden:floor_lamp');
  const half = Math.max(...(entry?.geometry?.bounds_mm ?? [500, 0, 500]).filter((_, i) => i !== 1)) / 2;
  note('the world', { nodes: all.length, rooms: all.filter((n) => ringOf(n)).length, chairs_in_rooms: inRooms((k) => k === 'eden:chair').length, picked: { chairs: chairs.length, rooms: rooms.length, pairs: pairs.length, of_beds: beds }, lampHalfMm: half });
  const turn = ([x, z], a) => [x * Math.cos(a) + z * Math.sin(a), -x * Math.sin(a) + z * Math.cos(a)], yawOf = (q) => 2 * Math.atan2(Number(q?.[2] ?? 0), Number(q?.[0] ?? 1));
  const doors = new Map(); for (const n of all) if (K(n) === 'eden:room' && Array.isArray(n.fields?.[22])) doors.set(n.parent, [...(doors.get(n.parent) ?? []), ...n.fields[22].map((r) => ({ c: [Number(r[2]), Number(r[3])], a: (Number(r[4]) / 1000) * (Math.PI / 180), w: Number(r[5]) }))]);
  // stairs of each storey, in the building's frame (as doorways are): 0.9 m round foot or head, and the flight
  const stairsOf = (nodes, floor) => { const f = nodes.get(floor), level = Number(f?.fields?.[5] ?? 0), out = []; for (const n of nodes.values()) if (K(n) === 'eden:floor' && n.parent === f?.parent) for (const r of n.fields?.[21] ?? []) { const path = r[6].map((q) => q.map(Number)), own = n.id === floor; if (!own && Number(r[2]) !== level) continue; out.push({ ends: path.at(own ? 0 : -1), path, w: Number(r[3]) }); } return out; };
  const segFar = ([a, b], [x, z]) => { const v = [b[0] - a[0], b[1] - a[1]], L = v[0] ** 2 + v[1] ** 2, t = L ? ((x - a[0]) * v[0] + (z - a[1]) * v[1]) / L : -1; return t < 0 || t > 1 ? Infinity : Math.hypot(x - a[0] - t * v[0], z - a[1] - t * v[1]); };
  /** Where a lamp at `p` (mm, its parent's frame) stands to `room`: 'in', 'over its wall', 'outside'; and whether in a doorway of that storey. */
  const judge = (parent, p, a, room, nodes = s0, hw = half) => {
    const ring = ringOf(room); if (parent !== room.id) return { where: 'another parent' };
    if (!inRing(ring, ...p)) return { where: 'outside' };
    const need = hw * (Math.abs(Math.cos(a)) + Math.abs(Math.sin(a))), q = turn(p, yawOf(room.pose?.orientation)).map((v, i) => v + at2(room)[i]);
    const door = (doors.get(room.parent) ?? []).some((d) => { const [u, k] = turn([q[0] - d.c[0], q[1] - d.c[1]], -d.a); return Math.abs(u) < d.w / 2 && Math.abs(k) < 800; });
    const f = nodes.get(room.parent), b = f?.pose ? q.map((v, i) => v + at2(f)[i]) : q, stairs = stairsOf(nodes, room.parent).some((k) => (Math.abs(k.ends[0] - b[0]) < 900 && Math.abs(k.ends[1] - b[1]) < 900) || k.path.slice(1).some((c, i) => segFar([k.path[i], c], b) < k.w / 2));
    return { where: toEdge(ring, ...p) < need - 1 ? 'over its wall' : 'in', door, stairs };
  };
  const SORTS = { near: chairs.map((n) => [['--near', n.id], s0.get(n.parent)]), against: chairs.map((n) => [['--against', n.id], s0.get(n.parent)]), 'against the room itself': rooms.map((n) => [['--against', n.id], n]), 'between two': pairs.map(([a, b]) => [['--between', a.id, b.id], s0.get(a.parent)]) };
  if (process.env.SHORT) for (const k of Object.keys(SORTS)) delete SORTS[k];
  const live = [];
  for (const [name, src] of [['0.6.37', OLD], ['this head', HEAD]]) {
    if (src !== which) { await god('quit'); await sleep(3000); which = src; for (let i = 0; i < 60; i++) { const s = await god('status'); if (s?.connected && s?.ok) break; await sleep(1000); } await god('describe'); }
    for (const [sort, l] of Object.entries(SORTS)) {
      const c = { asked: 0, in: 0, in_a_doorway: 0, on_the_stairs: 0 }, eg = {}; let ms = 0;
      for (const [words, room] of l) {
        const b = Date.now(), r = await god('check', 'place', 'eden:floor_lamp', ...words), h = r.chose, o = Array.isArray(h?.at) ? { in: h.in, at: (h.at.length === 3 ? h.at : [h.at[0], 0, h.at[1]]).map((v) => v * 1000), yaw: (h.yaw ?? 0) * 1000 } : null; ms += Date.now() - b; c.asked++;
        if (o && Array.isArray(o.at)) { const j = judge(String(o.in), [o.at[0], o.at[2]], ((o.yaw ?? 0) / 1000) * (Math.PI / 180), room); c[j.where] = (c[j.where] ?? 0) + 1; if (j.door) c.in_a_doorway++; if (j.stairs) c.on_the_stairs++; if (!r.ok) { const k = `then refused: ${r.code}`; c[k] = (c[k] ?? 0) + 1; } else if (src === HEAD && j.where === 'in' && live.filter((x) => x.sort === sort).length < 10) live.push({ sort, words, room: room.id }); }
        else { const k = `refused: ${r.code ?? 'no answer'}`; c[k] = (c[k] ?? 0) + 1; eg[k] ??= String(r.detail ?? r.raw).slice(0, 160); }
      }
      note(`${name}, ${sort}`, { ...c, msEach: Math.round(ms / Math.max(1, l.length)), ...(Object.keys(eg).length ? { eg } : {}) });
    }
  }
  const made = [], refusedLive = {};
  for (const x of live) { const r = await god('place', 'eden:floor_lamp', ...x.words); if (!r.ok) { refusedLive[`${x.sort}: ${r.code}`] = (refusedLive[`${x.sort}: ${r.code}`] ?? 0) + 1; const h = (await god('check', 'place', 'eden:floor_lamp', ...x.words)).chose; say('  refused', x.words.join(' '), r.code, String(r.detail).slice(0, 330), 'chose', JSON.stringify(h)); continue; } made.push({ ...x, id: Object.values(r.names)[0] }); }
  await sleep(1500); const s1 = await snap(); const c = {};
  for (const m of made) { const n = s1.get(m.id), j = n ? judge(n.parent, at2(n), yawOf(n.pose.orientation), s0.get(m.room)) : { where: 'gone' }; const k = `${m.sort}: ${j.where}${j.door ? ', in a doorway' : ''}${j.stairs ? ', on the stairs' : ''}`; c[k] = (c[k] ?? 0) + 1; }
  note('really placed, as the world has them', { placed: made.length, of: live.length, ...c, refused: refusedLive });
  for (const _ of made) await god('undo'); await sleep(1500); note('after undoing each', { nodes: (await snap()).size, before: s0.size });
  // A house of two storeys and several rooms, copied and turned by 30 degrees on open ground
  const kidsOf = new Map(); for (const n of all) kidsOf.set(n.parent, [...(kidsOf.get(n.parent) ?? []), n]);
  const under = (id, kids = kidsOf) => { const o = []; for (const todo = [id]; todo.length;) for (const c of kids.get(todo.pop()) ?? []) { o.push(c); todo.push(c.id); } return o; };
  const houses = all.filter((n) => (kidsOf.get(n.id) ?? []).filter((c) => K(c) === 'eden:floor' && (kidsOf.get(c.id) ?? []).some(ringOf)).length >= 2).map((n) => {
    const u = under(n.id), floors = u.filter((c) => K(c) === 'eden:floor' && (kidsOf.get(c.id) ?? []).some(ringOf)), things = u.filter((c) => c.pose && c.pose.slot === undefined && ringOf(s0.get(c.parent) ?? {}) && !/(window|door)/.test(K(c))), chairs = things.filter((c) => /(chair|stool)$/.test(K(c)));
    const roomsOf = (f) => new Set(things.filter((c) => s0.get(c.parent).parent === f.id).map((c) => c.parent)).size;
    return { n, u, floors, chairs, things, rooms: u.filter(ringOf), good: chairs.some((c) => { const f = s0.get(s0.get(c.parent).parent); return roomsOf(f) >= 2 && floors.some((g) => g.id !== f.id && roomsOf(g) >= 1); }) };
  }).filter((h) => h.good && h.u.length < 400).sort((a, b) => b.chairs.length - a.chairs.length || a.u.length - b.u.length);
  note('houses to turn', { of: houses.length, kinds: [...new Set(houses.map((h) => K(h.n)))].slice(0, 6), picked: houses[0] ? { kind: K(houses[0].n), nodes: houses[0].u.length, floors: houses[0].floors.length, rooms: houses[0].rooms.length, chairs: houses[0].chairs.length } : null });
  if (houses[0]) {
    const free = await god('free', '34x34', '--near', '0,-160'), spot = free.at ?? free.free?.at; say('free ground', JSON.stringify(free).slice(0, 300));
    const cl = await god('clone', houses[0].n.id, '--at', spot.join(','), '--yaw', String(Math.PI / 6)); say('clone', JSON.stringify(cl).slice(0, 500)); await sleep(3000);
    const s2 = await snap(), fresh = [...s2.values()].filter((n) => !s0.has(n.id)), kids2 = new Map(); for (const n of s2.values()) kids2.set(n.parent, [...(kids2.get(n.parent) ?? []), n]);
    const b = fresh.find((n) => K(s2.get(n.parent)) === 'eden:ground'); if (!b) throw new Error('no copied house');
    for (const n of fresh) if (K(n) === 'eden:room' && Array.isArray(n.fields?.[22])) doors.set(n.parent, [...(doors.get(n.parent) ?? []), ...n.fields[22].map((r) => ({ c: [Number(r[2]), Number(r[3])], a: (Number(r[4]) / 1000) * (Math.PI / 180), w: Number(r[5]) }))]);
    const rooms2 = fresh.filter(ringOf), stands = fresh.filter((n) => n.pose && n.pose.slot === undefined && ringOf(s2.get(n.parent) ?? {}) && !/(window|door|picture|painting|clock|curtain|rug)/.test(K(n))), seats = stands.filter((n) => /(chair|stool)$/.test(K(n)));
    if (process.env.SHORT) for (const n of [b, ...fresh]) say('NODE', JSON.stringify({ id: n.id, kind: K(n), parent: n.parent, pose: n.pose, fields: Object.fromEntries([5, 11, 12, 21, 22, 23].filter((k) => n.fields?.[k] !== undefined).map((k) => [k, n.fields[k]])) }, (k, v) => (typeof v === 'bigint' ? Number(v) : v)));
    note('the turned house', { degrees: Math.round((yawOf(b.pose.orientation) * 180) / Math.PI), nodes: fresh.length, rooms: rooms2.length, chairs: seats.length, things: stands.length });
    for (const [name, src] of [['0.6.37', OLD], ['this head', HEAD]]) {
      if (src !== which) { await god('quit'); await sleep(3000); which = src; for (let i = 0; i < 60; i++) { const s = await god('status'); if (s?.connected && s?.ok) break; await sleep(1000); } await god('describe'); }
      const put = [];
      for (const [sort, l] of Object.entries({ near: some(seats).map((n) => [['--near', n.id], s2.get(n.parent)]), against: some(stands).map((n) => [['--against', n.id], s2.get(n.parent)]), 'against the room itself': rooms2.map((n) => [['--against', n.id], n]), inside: rooms2.map((n) => [['--inside', n.id], n]) })) {
        const c = {}; for (const [words, room] of l) { const r = await god('check', 'place', 'eden:floor_lamp', ...words), h = r.chose; const k = Array.isArray(h?.at) ? (() => { const p = (h.at.length === 3 ? [h.at[0], h.at[2]] : h.at).map((v) => v * 1000), j = judge(String(h.in), p, (h.yaw ?? 0) * (Math.PI / 180), room, s2); if (process.env.SHORT && src === HEAD) say('CHOSE', words.join(' '), JSON.stringify(h), JSON.stringify(j)); if (r.ok) put.push([sort, words, room]); return `${j.where}${j.door ? ', in a doorway' : ''}${j.stairs ? ', on the stairs' : ''}${r.ok ? '' : `, refused by the world: ${r.code}`}`; })() : `refused: ${r.code}`; c[k] = (c[k] ?? 0) + 1; }
        note(`turned, ${name}, ${sort}`, { asked: l.length, ...c });
      }
      if (src !== HEAD) continue;
      const stood = {}; for (const [sort, words, room] of put.filter((x, i) => i % Math.max(1, Math.floor(put.length / 16)) === 0)) { const r = await god('place', 'eden:floor_lamp', ...words); if (!r.ok) { stood[`${sort}: ${r.code}`] = (stood[`${sort}: ${r.code}`] ?? 0) + 1; continue; } await sleep(300); const n = (await snap()).get(Object.values(r.names)[0]), j = n ? judge(n.parent, at2(n), yawOf(n.pose.orientation), room, s2) : { where: 'gone' }; const k = `${sort}: ${j.where}`; stood[k] = (stood[k] ?? 0) + 1; await god('undo'); }
      note('turned, really placed, one at a time', stood);
    }
    // Moves, really made: from its room to another of the storey, to one upstairs or down, and out of doors; then undone
    const floorOf = (n) => s2.get(n.parent).parent, moves = { 'within its own room': [], 'to another room of the storey': [], 'to another storey': [], 'out of doors': [] }, outside = all.find((n) => K(n) === 'eden:bench' && K(s0.get(n.parent)) === 'eden:ground');
    for (const n of [...seats].sort((a, b) => Number(/armchair/.test(K(b))) - Number(/armchair/.test(K(a))))) { const mine = stands.filter((o) => o.parent === n.parent && o.id !== n.id).sort((a, b) => Number(/table/.test(K(b))) - Number(/table/.test(K(a)))); moves['within its own room'].push([n, s2.get(n.parent), '--against'], ...(mine[0] ? [[n, mine[0], '--near'], [n, mine[0], '--against']] : [])); }
    const halves = new Map(); for (const n of seats) if (!halves.has(K(n))) { const e = readdirSync(join(home, 'kinds'), { recursive: true }).map(String).filter((f) => f.endsWith('.json')).map((f) => { try { return JSON.parse(readFileSync(join(home, 'kinds', f), 'utf8')); } catch { return null; } }).find((e) => e?.kind?.split('@')[0] === K(n)); halves.set(K(n), (e?.geometry?.bounds_mm ?? [500, 0, 500]).filter((_, i) => i !== 1).map((v) => v / 2)); }
    say('chairs as drawn, half mm', JSON.stringify([...halves]));
    /** How far the thing as drawn stands through its room's walls, cm (0: wholly in it). */
    const through = (x, room) => { const [hx, hz] = halves.get(K(x)), a = yawOf(x.pose.orientation), p = at2(x), ring = ringOf(room); let far = 0; for (const [u, k] of [[-1, -1], [1, -1], [1, 1], [-1, 1]]) { const c = [p[0] + u * hx * Math.cos(a) + k * hz * Math.sin(a), p[1] - u * hx * Math.sin(a) + k * hz * Math.cos(a)]; if (!inRing(ring, ...c)) far = Math.max(far, toEdge(ring, ...c)); } return Math.round(far / 10); };
    for (const n of seats) { const same = stands.filter((o) => o.parent !== n.parent && floorOf(o) === floorOf(n)), other = stands.filter((o) => floorOf(o) !== floorOf(n)); for (let i = 0; i < 4; i++) { if (same.length) moves['to another room of the storey'].push([n, same[(i * 7 + moves['to another room of the storey'].length) % same.length], ['--near', '--against'][i % 2]]); if (other.length) moves['to another storey'].push([n, other[(i * 5 + moves['to another storey'].length) % other.length], ['--near', '--against'][i % 2]]); } if (outside) moves['out of doors'].push([n, outside, '--near']); }
    for (const [sort, l] of Object.entries(moves)) { const c = {}, eg = {}; for (const [n, o, how] of l.slice(0, sort === 'within its own room' ? 27 : 14)) {
      const r = await god('move', n.id, how, o.id); let k;
      if (!r.ok) { k = `refused: ${r.code}`; eg[k] ??= String(r.detail).slice(0, 260); say('  move refused', K(n), JSON.stringify(n.fields?.[12] ?? null, (q, v) => (typeof v === 'bigint' ? Number(v) : v)), how, o.id, String(r.detail).slice(0, 200)); }
      else { await sleep(500); const now = await snap(), got = [...now.values()].filter((x) => !s2.has(x.id) && K(x) === K(n)), x = got[0] ?? now.get(n.id), room = ringOf(o) ? o : ringOf(s2.get(o.parent) ?? {}) ? s2.get(o.parent) : null; const j = room ? judge(x.parent, at2(x), yawOf(x.pose.orientation), room, s2, 200) : { where: K(now.get(x.parent)) === 'eden:ground' ? 'on the open ground' : `in ${K(now.get(x.parent))}` }; k = `${j.where}${j.door ? ', in a doorway' : ''}${j.stairs ? ', on the stairs' : ''}, ${Math.round(Number(x.pose.at[1]) / 10000)} cm up`; if (room && through(x, room) > 0) k += `, ${K(x)} THROUGH A WALL by ${through(x, room)} cm`; if (now.size !== s2.size) k += `, ${now.size - s2.size} nodes more`; if (String(r.chose?.in ?? '') !== x.parent) k += ', the answer says another parent'; await god('undo'); await sleep(300); }
      c[k] = (c[k] ?? 0) + 1; } note(`moved, ${sort}`, { ...c, ...(Object.keys(eg).length ? { eg } : {}) }); }
    const end = await snap(); note('after the moves were undone', { nodes: end.size, before: s2.size, chairs_back: seats.filter((n) => end.has(n.id) && end.get(n.id).parent === n.parent).length, of: seats.length });
  }
} catch (e) { facts.failed = String(e.stack ?? e).slice(0, 1200); say('FAILED', facts.failed); }
await god('quit').catch(() => {}); if (world) await Promise.race([stopWorld(world).catch(() => {}), sleep(15_000)]);
say('done'); process.exit(facts.failed ? 1 : 0);
