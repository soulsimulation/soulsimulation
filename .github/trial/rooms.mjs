// Trial, never merged (soul #688): a lamp beside 45 chairs and 45 tables that stand in rooms, in a local copy of a world's template.
// node rooms.mjs <template> <out> <work>; made-up people, fake minds, loopback only.
import { spawn } from 'node:child_process';
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { startWorld, stopWorld } from './new-engine/world.mjs';
const [template, out, work] = process.argv.slice(2).map((a, i) => (i ? resolve(a) : a)), PKG = process.env.V2_REPLICA_PKG, MOST = Number(process.env.MOST ?? 45);
mkdirSync(out, { recursive: true }); mkdirSync(work, { recursive: true });
const t0 = Date.now(), sleep = (ms) => new Promise((r) => setTimeout(r, ms)), say = (...a) => console.log(((Date.now() - t0) / 1000).toFixed(1).padStart(6), ...a);
const top = join(work, 'A'), home = join(top, '.souls'); mkdirSync(home, { recursive: true });
let profile = false;
const run = (src, args, { onText, ms = 240_000 } = {}) => new Promise((ok) => {
  const p = spawn(process.execPath, args.map((a, i) => (i ? String(a) : join(src, a))), { env: { PATH: process.env.PATH, HOME: top, SOULS_HOME: home, SOULS_REPLICA_PKG: PKG, BRAIN_MODE: 'fake', ...(profile ? { NODE_OPTIONS: `--cpu-prof --cpu-prof-interval=2000 --cpu-prof-dir=${join(out, 'prof')}` } : {}), TMPDIR: process.env.TMPDIR ?? '/tmp' }, cwd: work, stdio: ['ignore', 'pipe', 'pipe'] });
  let o = '', e = ''; const t = setTimeout(() => p.kill('SIGKILL'), ms);
  p.stdout.on('data', (d) => { o += d; onText?.(o); }); p.stderr.on('data', (d) => { e += d; }); p.on('close', (code) => { clearTimeout(t); ok({ code, o, e }); });
});
const HEAD = join(process.env.SOULS_DIR, 'src');
const god = async (...w) => { const r = await run(HEAD, ['creator/souls-god.mjs', ...w]); try { return JSON.parse(r.o); } catch { for (const l of r.o.trim().split('\n').reverse()) try { return JSON.parse(l); } catch { /* the next line */ } return { ok: false, raw: (r.o + r.e).slice(-400) }; } };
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
  const paired = await run(HEAD, ['pair/pair.mjs', '--directory', world.directory, '--world', world.world, '--gateway', world.gateway, '--device', 'n44', '--label', 'n44', '--creator', grant], { onText: async (o) => {
    const asked = o.split('\n').map((l) => { try { return JSON.parse(l); } catch { return null; } }).find((j) => j?.step === 'approve'); if (!asked || done) return; done = true;
    await fetch(new URL('/v1/pair/approve', world.directory), { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ code: asked.code, confirm: true, test_person: 'Ada' }) });
  } });
  if (paired.code !== 0) throw new Error(`pairing: ${paired.o.slice(-300)} ${paired.e.slice(-300)}`);
  await god('quit'); await sleep(3000); profile = true; await god('status'); profile = false;
  for (let i = 0; i < 60; i++) { const s = await god('status'); if (s?.connected && s?.ok) break; await sleep(1000); }
  const s0 = await snap(), all = [...s0.values()], entry = readdirSync(join(home, 'kinds'), { recursive: true }).filter((f) => String(f).endsWith('.json')).map((f) => { try { return JSON.parse(readFileSync(join(home, 'kinds', String(f)), 'utf8')); } catch { return null; } }).find((e) => String(e?.kind).split('@')[0] === 'eden:lamp_post');
  const half = (entry?.geometry?.bounds_mm ?? [500, 0, 500]).filter((_, i) => i !== 1).map((v) => v / 2);
  note('the world', { nodes: all.length, rooms: all.filter((n) => K(n) === 'eden:room').length, lampHalfMm: half });
  /** Where the lamps of an edit came to stand: in the room of the thing each was placed beside, wholly, or not. */
  const count = (s, lamps, of) => {
    const c = { lamps: lamps.length, wholly_in_its_room: 0, over_its_wall: 0, outside: 0, in_no_room: 0 }, off = [];
    for (const id of lamps) {
      const n = s.get(id), room = s.get(n.parent), ring = K(room) === 'eden:room' ? room.fields[11].map((p) => p.map(Number)) : null;
      if (!ring || !of.has(room.id)) { c.in_no_room++; continue; }
      const [x, , z] = n.pose.at.map((v) => Number(v) / 1000), a = 2 * Math.atan2(Number(n.pose.orientation[2]), Number(n.pose.orientation[0])), need = Math.max(half[0], half[1]) * (Math.abs(Math.cos(a)) + Math.abs(Math.sin(a)));
      if (!inRing(ring, x, z)) c.outside++; else if (toEdge(ring, x, z) < need - 1) { c.over_its_wall++; off.push([room.title ?? id, Math.round(toEdge(ring, x, z)), Math.round(need)]); } else c.wholly_in_its_room++;
    }
    return { ...c, ...(off.length ? { off: off.slice(0, 5) } : {}) };
  };
  for (const kind of ['eden:chair', 'eden:table']) {
    const inRooms = all.filter((n) => K(n) === kind && K(s0.get(n.parent)) === 'eden:room' && n.pose?.slot === undefined && s0.get(n.parent).fields?.[11]), step = Math.max(1, inRooms.length / MOST);
    const some = Array.from({ length: Math.min(MOST, inRooms.length) }, (_, i) => inRooms[Math.floor(i * step)]), ids = some.map((n) => n.id).join(','), rooms = new Set(some.map((n) => n.parent));
    if (!some.length) { note(kind, { in_rooms: 0 }); continue; }
    const words = ['place', 'eden:lamp_post', '--each', ids], short = (a) => ({ ok: a.ok, code: a.code, detail: a.detail, count: a.count, expect: a.expect, did: a.did, passed: a.passed, not: a.not?.split(',').length, raw: a.raw });
    note(`${kind}: picked`, { of: inRooms.length, picked: some.length, in_rooms: rooms.size });
    let a = await god(...words), not = null; note(`${kind}: the sentence`, short(a));
    if (a.not ?? (a.code === 'place.no-room' || a.code === 'place.blocks-stand' ? /--not (\S+?),? or/.exec(a.detail)?.[1] : null)) { not = a.not ?? /--not (\S+?),? or/.exec(a.detail)[1]; a = await god(...words, '--not', not); note(`${kind}: with --not for those without room`, short(a)); }
    if (a.code === 'select.how-many') { a = await god(...words, ...(not ? ['--not', not] : []), '--expect', a.expect); note(`${kind}: on the yes`, short(a)); }
    if (a.ok) {
      await sleep(1500); const s = await snap();
      note(`${kind}: where the lamps stand`, { asked: some.length, without_room: not ? not.split(',').length : 0, ...count(s, Object.values(a.names), rooms) });
      const again = await god(...words, ...(not ? ['--not', not] : [])); note(`${kind}: the same sentence again`, short(again)); if (again.ok) await god('undo');
      await god('undo'); await sleep(1500); note(`${kind}: after one undo`, { nodes: (await snap()).size, before: s0.size });
    }
    const near = { asked: 0, in_its_room: 0, outside: 0, refused: 0 };
    for (const n of some) { const r = await god('check', 'place', 'eden:lamp_post', '--near', n.id), h = r.chose, o = Array.isArray(h?.at) ? { in: h.in, at: (h.at.length === 3 ? h.at : [h.at[0], 0, h.at[1]]).map((v) => v * 1000) } : null; near.asked++; if (!r.ok || !o) { near.refused++; continue; } const ring = s0.get(n.parent).fields[11].map((p) => p.map(Number)); if (String(o.in) === n.parent && inRing(ring, o.at[0], o.at[2])) near.in_its_room++; else near.outside++; }
    note(`${kind}: the older --near, one at a time, checked only`, near);
  }
} catch (e) { facts.failed = String(e.stack ?? e).slice(0, 1200); say('FAILED', facts.failed); }
await god('quit').catch(() => {}); await sleep(6000);
try {
  const dir = join(out, 'prof'), f = readdirSync(dir).map((x) => [x, readFileSync(join(dir, x)).length]).sort((a, b) => b[1] - a[1])[0][0], p = JSON.parse(readFileSync(join(dir, f), 'utf8')), by = new Map(p.nodes.map((n) => [n.id, n])), up = new Map(p.nodes.flatMap((n) => (n.children ?? []).map((c) => [c, n.id])));
  const self = new Map(), whole = new Map(), nameOf = (n) => `${n.callFrame.functionName || '(anonymous)'} ${n.callFrame.url.split('/').slice(-2).join('/')}:${n.callFrame.lineNumber + 1}`;
  p.samples.forEach((id, i) => { const ms = p.timeDeltas[i] / 1000, seen = new Set(); self.set(nameOf(by.get(id)), (self.get(nameOf(by.get(id))) ?? 0) + ms); for (let n = id; n !== undefined; n = up.get(n)) { const k = nameOf(by.get(n)); if (!seen.has(k)) { seen.add(k); whole.set(k, (whole.get(k) ?? 0) + ms); } } });
  const top = (m, n) => [...m].filter(([k]) => !/^\((root|idle|program)/.test(k)).sort((a, b) => b[1] - a[1]).slice(0, n).map(([k, v]) => `${Math.round(v)} ${k}`);
  say('the background process, ms by itself'); for (const l of top(self, 18)) say('  ', l); say('ms with what it calls'); for (const l of top(whole, 40)) say('  ', l);
} catch (e) { say('no profile', String(e).slice(0, 200)); }
if (world) await Promise.race([stopWorld(world).catch(() => {}), sleep(15_000)]);
say('done'); process.exit(facts.failed ? 1 : 0);
