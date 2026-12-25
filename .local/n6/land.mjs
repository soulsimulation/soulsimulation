// trial.mjs <name> [--stay]: a mars-two world that people have lived in, then extended while Souls act; all counted.
import { join } from 'node:path'; import { readFileSync, writeFileSync, appendFileSync, existsSync, rmSync } from 'node:fs';
import { pathToFileURL } from 'node:url'; import { execFileSync } from 'node:child_process';
import { stopCreators, startWorld, stopWorld, creatorOf, health, short, env, seat, PKG, sleep, client } from './lib.mjs';
import { tilesOf, groundOf } from '../../tools/worlds/extend/extension.mjs';
import { pinnedBy, send, exported, planOf, libraryKinds, unchanged, back, undo } from '../../tools/worlds/extend/extend.mjs';
const [name, ...flags] = process.argv.slice(2), dir = join(import.meta.dirname, 'w', name), t0 = Date.now(), say = (...a) => console.log(((Date.now() - t0) / 1000).toFixed(1), ...a);
const { importOf } = await import(pathToFileURL(join(client.src, 'creator/genesis.mjs')).href), ext = JSON.parse(readFileSync(new URL(`w/${process.env.EXT ?? 'ext'}.json`, import.meta.url)));
process.on('SIGTERM', async () => { say('told to stop'); for (const q of seats) await q.stop().catch(() => {}); await stopCreators(); if (world) await stopWorld(world); say('stopped'); process.exit(1); });
let world, polling = true; const seats = [], steps = []; let phase = 'start';
const mem = () => { try { const pid = execFileSync('pgrep', ['-g', String(world.pid), 'worldd'], { encoding: 'utf8' }).trim().split('\n')[0], t = readFileSync(`/proc/${pid}/status`, 'utf8'), n = (k) => Math.round(Number(new RegExp(`${k}:\\s+(\\d+)`).exec(t)?.[1] ?? 0) / 1024); return { rss: n('VmRSS'), peak: n('VmHWM') }; } catch (e) { return String(e.message).slice(0, 80); } };
const poll = (async () => { let last = null; while (polling) { const h = world && health(world); if (h && h.written !== last) { last = h.written; steps.push({ phase, t: Date.now() - t0, count: h.ticks.count, max: h.ticks.max_us, over: h.over_budget, last: h.last_tick_us, stalled: h.stalled, check: h.edit_check }); } await sleep(200); } })();
const summary = (p) => { const s = steps.filter((x) => x.phase === p); return s.length ? { written: s.length, max_ms: Math.max(...s.map((x) => x.max)) / 1000, over: s.at(-1).over - s[0].over } : null; };
try {
  world = await startWorld({ facts: join(import.meta.dirname, '../import-eden/mars-two.facts.json'), dir, env, readyMs: 600_000 }); say('ready', world.base);
  const c = await creatorOf(world, join(dir, 'seats')), call = (r) => c.call(r); say('creator', c.id);
  const ground = (await exported(call)).nodes.find((n) => n.fields[25]).id;
  phase = 'lived in';
  const BX = Number(process.env.BX ?? -20), BZ = Number(process.env.BZ ?? -82), ops = [], put = (kind, x, z, title) => ops.push({ op: 'place', name: ops.length + 1, kind, in: ground, at: [Math.round(x * 1000), 0, Math.round(z * 1000)], on_ground: true, ...(title ? { title } : {}) });
  for (let k = 0; k < 12; k++) put(['eden:chair', 'eden:bench', 'eden:stool'][k % 3], -60 + 3 * k, -75, k ? undefined : 'First Seat');
  for (let k = 0; k < 8; k++) put('eden:bench', -598, -400 + 60 * k); for (let k = 0; k < 6; k++) put('eden:stool', 400 + 20 * k, 598.5);
  for (let k = 0; k < 5; k++) put(['eden:crate', 'eden:barrel', 'eden:chair', 'eden:bench', 'eden:stool'][k], -615 - 2 * k, 120 + 3 * k, k ? undefined : 'Edge Camp');
  put('eden:basket', BX, BZ); put('eden:basket', BX + 2, BZ);
  put('eden:cabin', 200, -300, 'Old Cabin'); put('eden:shed', -500, -300); put('eden:ground_paint', 300, -300);
  let a = await call({ op: 'edit', ops }); say('things placed', ops.length, short(a, 300));
  if (!a.ok) for (const o of ops) { const b = await call({ op: 'edit', ops: [o] }); if (!b.ok) say('  refused', o.kind, short(b, 300)); }
  for (const w of [['place', 'eden:footpath', '--path', '[[-60,-90],[-200,-140],[-400,-120],[-590,-60]]', '--width', '4'], ['land', 'hill', '--at', '-565,-250', '--height', '9', '--radius', '70'], ['land', 'hill', '--at', '80,-575', '--height', '7', '--radius', '60']]) { phase = w[0] === 'land' ? 'land edit today' : 'lived in'; const r = await c.god(...w); say('god', w.join(' ').slice(0, 60), short(r, 400)); await sleep(3000); }
  { const g = groundOf(await exported(call)), t = tilesOf(g), rows = []; for (const q of t.at.values()) { const h = [...q.h]; let hit = 0; for (let j = 0; j <= t.n; j++) for (let i = 0; i <= t.n; i++) { const x = q.tx * 64 + i, z = q.tz * 64 + j, d = Math.hypot(x + 640, z - 330); if (d < 60) { h[j * (t.n + 1) + i] += Math.round(5000 * (1 - d / 60)); hit++; } } if (hit) rows.push([q.tx, q.tz, { hex: Buffer.from(Int32Array.from(h).buffer).toString('hex') }, { hex: Buffer.from(q.c).toString('hex') }]); } phase = 'land edit today'; const r = await call({ op: 'edit', ops: [{ op: 'rows', node: g.id, field: 25, rows }] }); say('a hill 5 m high on the very edge', rows.length, 'tiles', short(r, 200)); await sleep(3000); }
  phase = 'souls';
  for (const [l, n] of [['wren', 'Wren'], ['robin', 'Robin'], ['alder', 'Alder'], ['birch', 'Birch']]) { const s = await seat.pairSeat({ world, dir: join(dir, 'seats'), label: l, name: n, pkg: PKG }); await s.join(); seats.push(s); } say('four Souls joined');
  const kinds = async (s, w, k) => (await s.cli('find', w)).found?.filter((r) => r.kind?.split('@')[0] === k) ?? [];
  const act = async (s, ...w) => { const r = await s.cli('act', ...w); say(s.label, w.join(' '), short({ ok: r.ok, phase: r.phase, code: r.code, reason: r.reason, detail: r.detail }, 260)); return r; };
  const cups = await kinds(seats[0], 'basket', 'eden:basket'), sits = await kinds(seats[2], 'bench', 'eden:bench'); say('baskets', cups.length, 'benches', sits.length);
  { const spot = (await call({ op: 'describe' })).nodes; for (const s of seats) say('  stands', s.label, short((await call({ op: 'who' })).souls?.find((q) => q.name?.toLowerCase() === s.label), 400)); void spot; }
  await Promise.all([act(seats[0], `take:${cups[0]?.id}`, '--wait'), act(seats[1], `take:${cups[1]?.id}`, '--wait'), act(seats[2], `sit:${sits[0]?.id}`, '--wait')]);
  const before = await exported(call); writeFileSync(join(dir, 'before.json'), JSON.stringify(before)); say('before', before.nodes.length, 'nodes');
  const looks = async () => Object.fromEntries(await Promise.all(seats.map(async (s) => { const l = await s.cli('look'); return [s.label, { doing: l.doing, holds: l.holding ?? l.held ?? l.hands, place: l.place?.name, at: l.at }]; })));
  say('Souls before', short(await looks(), 900));
  await act(seats[3], 'walk:-560,-60'); await act(seats[0], 'walk:-40,-90');
  const plan = planOf(ext, before, await pinnedBy(call), libraryKinds()); say('list', short({ own: plan.defines.length, tiles: plan.land.rows.length, land: plan.edits.length, changes: plan.changes.map((x) => [x.id, x.kind, x.field]), kept: plan.kept, way: plan.inTheWay }, 1500));
  phase = 'extend'; const e0 = Date.now(), marks = [], was = { us: health(world).parts.commit.count * health(world).parts.commit.mean_us };
  const skipped = [], lenient = async (r) => { // SKIP=1: only to list every thing that the overlap rule refuses, not a way to send
    let ops = r.ops, gone = []; for (;;) { const a = await call({ ...r, ops }), m = r.op === 'edit' && a.code === 'edit.overlaps-thing' && /the edit's place (\d+) would stand through/.exec(a.detail); if (!m) return a.ok && gone.length ? { ...a, names: { ...a.names, ...Object.fromEntries(gone.map((n) => [n, `gone-${n}`])) } } : a;
      const o = ops.find((q) => q.name === Number(m[1])) ?? ops[Number(m[1])]; skipped.push([o.kind, o.atUm, a.detail]); say('SKIPPED', JSON.stringify(skipped.at(-1))); gone.push(o.name); ops = ops.filter((q) => q !== o && q.node !== o.name); } };
  const out = await send(ext, { yes: 'dev', call: process.env.SKIP ? lenient : call, importOf, anyway: flags.includes('--anyway'), after: async (k, o, r, tries) => { const quiet = process.env.EVERY || k <= 3 || (k >= 15 && k <= 24) || k % 20 === 0; if (quiet) { const w = health(world).written; while (health(world).written < w + 2) await sleep(100); } const h = health(world); marks.push({ k, ops: o.length, first: o[0].op, ms: Date.now() - e0, tries, max_ms: h.ticks.max_us / 1000, over: h.over_budget, commit_ms: Math.round((h.parts.commit.count * h.parts.commit.mean_us - was.us) / 100) / 10 }); was.us = h.parts.commit.count * h.parts.commit.mean_us; const m = marks.at(-1); m.check_ms = Math.round((h.edit_check?.last_us?.plan ?? 0) / 1000); m.whole = h.edit_check?.whole?.count; m.mem = mem(); if (quiet || m.check_ms > 3000) say('edit', JSON.stringify(m)); phase = `extend ${k}`; if (o[0].op !== 'rows' && k > 5) throw Object.assign(new Error('the land is in'), { code: 'enough' }); } });
  say('SENT', short(out, 3000)); await sleep(5000); say('memory with the land in', short(mem()));
  await c.god('land', 'hill', '--at', '-100,-250', '--height', '6', '--radius', '40').then((r) => say('a hill after', short(r, 200))); await sleep(3000);
  const fieldsOf = (x) => JSON.stringify(x.nodes.find((n) => n.fields[25]).fields), idsOf = (x) => JSON.stringify(x.nodes.map((n) => [n.id, n.parent, n.kind]).sort());
  say('undo'); phase = 'undo'; for (let n = 0; n < 40; n++) { const u = await call({ op: 'undo', ...(n ? { build: ext.name } : {}) }); say('undone', n, short(u, 200), short(mem())); await sleep(1500); if (!u.ok && u.code !== 'edit.stale') break; if (u.steps === 0) break; }
  { const now = await exported(call); say('ground the same as before', JSON.stringify(now.nodes.find((n) => n.fields[25]).fields[25]) === JSON.stringify(before.nodes.find((n) => n.fields[25]).fields[25])); }
  { const out = await send(ext, { yes: 'dev', call, importOf, anyway: true, after: async (k, o) => { if (o[0].op !== 'rows' && k > 5) throw Object.assign(new Error('the land is in'), { code: 'enough' }); } }); say('laid again', short(out, 300)); await sleep(3000); say('memory with the land in again', short(mem())); }
  { phase = 'killed'; const full = await exported(call); for (const q of seats.splice(0)) await q.stop().catch(() => {}); const port = Number(new URL(world.base).port), k0 = Date.now(); process.kill(-world.pid, 'SIGKILL'); await sleep(1500);
    world = await startWorld({ dir, port, env, readyMs: 600_000 }); say('killed, up again after', Date.now() - k0, 'ms', short(mem()));
    let now; for (let k = 0; k < 60 && !now; k++) { try { now = await exported(call); } catch (e) { if (k > 58) throw e; await sleep(1000); } }
    say('read again from its log: the ground the same', fieldsOf(now) === fieldsOf(full), 'the same nodes', idsOf(now) === idsOf(full), now.nodes.length); }
  { phase = 'restarted'; const full = await exported(call), ups = () => (readFileSync(join(dir, 'logs/worldd.log'), 'utf8').match(/^listening /gm) ?? []).length, up0 = ups(); process.kill(world.pid, 'SIGUSR1'); for (let k = 0; k < 600 && ups() === up0; k++) await sleep(200); let now; for (let k = 0; k < 60 && !now; k++) { try { now = await exported(call); } catch (e) { if (k > 58) throw e; await sleep(1000); } } say('restarted: the ground the same', fieldsOf(now) === fieldsOf(full), 'the same nodes', idsOf(now) === idsOf(full), short(mem())); }
  throw new Error('the land is measured'); phase = 'after'; await sleep(4000); say('Souls after', short(await looks(), 900));
  const after = await exported(call); writeFileSync(join(dir, 'after.json'), JSON.stringify(after)); say('after', after.nodes.length, 'nodes');
  say('the old cabin holds', short(Object.entries(Object.groupBy(after.nodes.filter((n) => before.nodes.some((b) => b.id === n.parent && /cabin|shed|ground_paint/.test(b.kind))), (n) => n.kind.split('@')[0])).map(([k, v]) => [k, v.length])));
  say('unchanged', short(unchanged(before, after, plan.changes), 2500));
  say('town', short((await seats[0].cli('find', 'bus')).found?.map((r) => [r.name, r.kind?.split('@')[0]]), 500)); await act(seats[3], 'walk:-660,-60', '--wait');
  const timed = async (what, f) => { const p = () => { const h = health(world).parts.commit; return h.count * h.mean_us; }, settle = async () => { const w = health(world).written; while (health(world).written < w + 2) await sleep(100); }; await settle(); const a = p(), r = await f(); await settle(); say('timed', what, 'commit', Math.round((p() - a) / 100) / 10, 'ms', short({ ok: r.ok, code: r.code, detail: r.detail }, 300)); };
  if (out.ok) { await timed('a hill on the new land', () => c.god('land', 'hill', '--at', '-1000,-100', '--height', '6', '--radius', '40')); await timed('its undo', () => c.god('undo')); }
  const report = () => { for (const p of [...new Set(steps.map((x) => x.phase))]) say('steps', p, short(summary(p))); }; report(); writeFileSync(join(dir, 'steps.json'), JSON.stringify(steps));
  const compared = async (what, against, changes = []) => { const now = await exported(call), u = unchanged(against, now, changes); say(what, now.nodes.length, 'nodes;', short(u, 1800), 'tiles', now.nodes.find((n) => n.fields[25]).fields[25].length, 'definitions', (now.nodes.find((n) => n.fields[25]).fields[102] ?? []).length, 'the ground whole the same', ((g, h) => JSON.stringify(g) === JSON.stringify(h))(now.nodes.find((n) => n.fields[25]).fields, against.nodes.find((n) => n.fields[25]).fields), 'far land as before', JSON.stringify(now.nodes.find((n) => /far_land/.test(n.kind)).fields[19]) === JSON.stringify(before.nodes.find((n) => /far_land/.test(n.kind)).fields[19])); return now; };
  if (flags.includes('--undo')) {
    phase = 'undo'; await act(seats[3], 'walk:-600,-60', '--wait'); const u0 = Date.now(); say('UNDO', short(await undo(ext, { yes: 'dev', call, after: (n, _, a, t) => say('  undone', n, 'tries', t, short({ code: a.code, detail: a.detail }, 300)) }), 900), Date.now() - u0, 'ms');
    const un = await compared('undone', before); const left = un.nodes.filter((n) => !before.nodes.some((b) => b.id === n.id)); say('left over', left.length, short(left.slice(0, 5), 800)); say('Souls', short(await looks(), 900)); say('steps undo', short(summary('undo')));
  }
  if (flags.includes('--restart') && out.ok) {
    if (flags.includes('--undo')) { phase = 'extend again'; say('SENT again', short(await send(ext, { yes: 'dev', call, importOf, anyway: true }), 1500)); }
    const full = await exported(call), n0 = Date.now(); phase = 'restart'; const ups = () => (readFileSync(join(dir, 'logs/worldd.log'), 'utf8').match(/^listening /gm) ?? []).length, up0 = ups(); process.kill(world.pid ?? world.proc.pid, 'SIGUSR1'); for (let k = 0; k < 600 && ups() === up0; k++) await sleep(200); say('up again after', Date.now() - n0, 'ms');
    let same; for (let k = 0; k < 60; k++) { try { same = await compared('after the restart', full); break; } catch (e) { if (k > 58) throw e; await sleep(1000); } }
    say('undo now', short(await c.god('undo', '--build', ext.name), 500)); say('Souls', short(await looks(), 900));
    const mine = await call({ op: 'edit', ops: [{ op: 'place', name: 1, kind: 'eden:chair', in: ground, at: [-300000, 0, 900000], on_ground: true }] }); say('somebody\'s chair on the new land', short(mine, 200));
    say('back, listed', short(await back(ext, { call }), 900)); phase = 'back'; say('BACK', short(await back(ext, { yes: 'dev', call, send: true, anyway: flags.includes('--anyway') }), 1500));
    const now = await exported(call), extra = now.nodes.filter((n) => !before.nodes.some((b) => b.id === n.id)); say('after back', short(unchanged(before, now, plan.changes), 1200), 'extra', short(extra.map((n) => n.kind.split('@')[0]), 600)); say('steps back', short(summary('back')));
  }
  if (flags.includes('--stay')) { writeFileSync(join(dir, 'world.txt'), JSON.stringify({ base: world.base, page: world.page })); say('STAYS until', join(dir, 'end')); while (!existsSync(join(dir, 'end'))) await sleep(500); rmSync(join(dir, 'end')); }
} catch (e) { say('ENDS', String(e.stack ?? e).slice(0, 1500)); process.exitCode = 1; }
finally { polling = false; await poll; for (const s of seats) await s.stop().catch(() => {}); await stopCreators(); if (world) await stopWorld(world); say('stopped'); process.exit(process.exitCode ?? 0); }
