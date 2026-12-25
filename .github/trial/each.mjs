// Trial only, never merged: many things placed by one sentence, in a local world; two windows of one creator, one Soul, fake minds.
// node each.mjs <template> <out> <work> ; fake minds, loopback only, ends after 13 minutes at most.
import { spawn } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { startWorld, stopWorld } from '../playtest/arena/new-engine/world.mjs';
const [template, out, work] = process.argv.slice(2).map((a, i) => (i ? resolve(a) : a)), S = process.env.SOULS_DIR, PKG = process.env.R7_PKG;
mkdirSync(out, { recursive: true }); mkdirSync(work, { recursive: true });
const t0 = Date.now(), sleep = (ms) => new Promise((r) => setTimeout(r, ms)), say = (...a) => console.log(((Date.now() - t0) / 1000).toFixed(1).padStart(6), ...a);
const W = { A: { src: join(S, 'p688/src') }, B: { src: join(S, 'p688/src') } };
for (const k of 'AB') { W[k].top = join(work, k); W[k].home = join(work, k, '.souls'); }
const envOf = (k) => ({ PATH: process.env.PATH, HOME: W[k].top, SOULS_HOME: W[k].home, SOULS_REPLICA_PKG: PKG, BRAIN_MODE: 'fake', TMPDIR: process.env.TMPDIR, R7_LOG: out, R7_NAME: k });
function node(k, args, { onText, ms = 180_000 } = {}) {
  return new Promise((ok) => { const p = spawn(process.execPath, args, { env: envOf(k), cwd: work, stdio: ['ignore', 'pipe', 'pipe'] }); let o = '', e = ''; const t = setTimeout(() => p.kill('SIGKILL'), ms);
    p.stdout.on('data', (d) => { o += d; onText?.(o); }); p.stderr.on('data', (d) => { e += d; }); p.on('close', (code) => { clearTimeout(t); ok({ code, o, e }); }); });
}
const god = async (k, ...w) => { const r = await node(k, [join(W[k].src, 'creator/souls-god.mjs'), ...w.map(String)]); let a = null; try { a = JSON.parse(r.o); } catch { for (const l of r.o.trim().split('\n').reverse()) { try { a = JSON.parse(l); break; } catch { /* not JSON */ } } } return { ...r, a }; };
const batches = (k) => { const f = join(out, `${k}.batches.jsonl`); return existsSync(f) ? readFileSync(f, 'utf8').trim().split('\n').filter(Boolean) : []; };
let world = null, ends = [];
async function down() { if (W.D) await node('D', [join(W.D.src, 'cli/souls.mjs'), 'quit']).catch(() => {}); for (const k of 'AB') await god(k, 'quit').catch(() => {}); await Promise.race([Promise.all(ends), sleep(8000)]); for (const k of 'AB') try { W[k].p?.kill('SIGKILL'); } catch { /* gone */ } if (world) await stopWorld(world); }
setTimeout(async () => { say('time is over'); await down(); process.exit(3); }, 25 * 60_000).unref();
async function up(k) {
  const args = ['--import', process.env.R7_PROBE, join(W[k].src, 'daemon/daemon.mjs'), '--home', W[k].home, '--soul', W.id, '--pkg', PKG];
  const p = W[k].p = spawn(process.execPath, args, { env: envOf(k), cwd: work, stdio: 'ignore' }); ends.push(new Promise((ok) => p.on('close', ok)));
  for (let i = 0; i < 60; i++) { await sleep(500); const s = (await god(k, 'status')).a; if (s?.connected && s?.ok) return s; }
  throw new Error(`${k} did not connect`);
}

const SIZE = process.env.R7_SIZE ?? '44x44'; const facts = { rows: [] }, save = () => writeFileSync(join(out, 'each.json'), JSON.stringify(facts, null, 1));
const note = (name, v) => { facts.rows.push({ name, ...v }); save(); say(name, JSON.stringify(v).slice(0, 900)); };
const short = (r) => { const a = r.a ?? { raw: (r.o + r.e).slice(0, 300) }; return Object.fromEntries(['ok', 'code', 'count', 'in_them', 'expect', 'passed', 'fits', 'choices', 'nearest', 'selected', 'spot', 'thing', 'did', 'would', 'undone', 'what', 'closed', 'stays', 'left', 'note', 'detail', 'raw'].filter((k) => a[k] !== undefined).map((k) => [k, typeof a[k] === 'string' ? a[k].slice(0, 420) : a[k]])); };
let nth = 0; const snap = async (k = 'A') => { await god(k, 'describe'); const f = join(work, `snap-${nth++}.json`); await god(k, 'export', f); const x = JSON.parse(readFileSync(f, 'utf8')); return { nodes: new Map(x.nodes.map((n) => [n.id, n])), words: x.words }; };
/** What differs between two exports: the ids gone, new, and changed with which parts; a tint list left empty is none, the root (weather) aside. */
const parts = (n) => ({ kind: n.kind, parent: n.parent, pose: n.pose, links: n.links, ...Object.fromEntries(Object.entries(n.fields).filter(([k, v]) => !(Array.isArray(v) && !v.length && k !== '25')).map(([k, v]) => [`f${k}`, v])) });
const diff = (a, b) => { const o = { gone: [], fresh: [], changed: {} }; for (const id of a.nodes.keys()) if (!b.nodes.has(id)) o.gone.push(id); for (const [id, n] of b.nodes) { const m = a.nodes.get(id); if (!m) { o.fresh.push(id); continue; } if (n.parent === null) continue; const p = parts(m), q = parts(n), d = [...new Set([...Object.keys(p), ...Object.keys(q)])].filter((k) => JSON.stringify(p[k]) !== JSON.stringify(q[k])); if (d.length) o.changed[id] = d; } return o; };
const none = (d) => !d.gone.length && !d.fresh.length && !Object.keys(d.changed).length;
const said = (d) => (none(d) ? 'exactly as before' : { gone: d.gone.length, fresh: d.fresh.length, changed: Object.fromEntries(Object.entries(d.changed).slice(0, 5)), changedCount: Object.keys(d.changed).length });
const cut = async (k, how) => { if (how === 'killed') { W[k].p.kill('SIGKILL'); await sleep(1500); await god(k, 'quit').catch(() => {}); await sleep(1000); await up(k); } else { process.kill(W[k].p.pid, 'SIGSTOP'); await sleep(50_000); process.kill(W[k].p.pid, 'SIGCONT'); await sleep(4000); for (let i = 0; i < 40 && !(await god(k, 'status')).a?.connected; i++) await sleep(500); } await sleep(1500); };
const only = process.env.R7_PARTS?.split(','), part = async (name, f) => { if (only && !only.includes(name.replace(/\W+/g, '-'))) return; try { await f(); } catch (e) { note(`${name}: THE TEST FAILED`, { why: String(e.stack ?? e).slice(0, 500) }); } };
try {
  world = await startWorld({ template, dir: join(work, 'world'), env: { V2_BIN: process.env.V2_BIN, V2_REPLICA_PKG: process.env.V2_REPLICA_PKG, V2_WEB: process.env.R7_WEB }, readyMs: 300_000 });
  say('world stands'); mkdirSync(W.A.home, { recursive: true });
  const grant = `creator-${JSON.parse(readFileSync(join(world.dir, 'world/world.json'), 'utf8')).creator}`; let done = false;
  const paired = await node('A', [join(W.A.src, 'pair/pair.mjs'), '--directory', world.directory, '--world', world.world, '--gateway', world.gateway, '--device', 'r7', '--label', 'r7', '--creator', grant], { onText: async (o) => {
    const asked = o.split('\n').map((l) => { try { return JSON.parse(l); } catch { return null; } }).find((j) => j?.step === 'approve'); if (!asked || done) return; done = true;
    const r = await fetch(new URL('/v1/pair/approve', world.directory), { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ code: asked.code, confirm: true, test_person: 'Ada' }) }); if (r.status !== 200) say('approval', r.status); } });
  if (paired.code !== 0) throw new Error(`pairing: ${paired.o.slice(-300)} ${paired.e.slice(-300)}`);
  await god('A', 'status'); await sleep(1500); await god('A', 'quit'); await sleep(2500);
  W.id = readdirSync(join(W.A.home, 'souls'))[0];
  for (const k of 'B') cpSync(W.A.top, W[k].top, { recursive: true, filter: (f) => !/\.sock$|\.lock$|\.pid$/.test(f) });
  for (const k of 'AB') await up(k); say('two homes connected'); await sleep(3000);

  const s0 = await snap(), all = [...s0.nodes.values()], K = (n) => n.kind.split('@')[0], ground = all.find((n) => /:ground$/.test(K(n))).id;
  const { framesOf, spotsOf } = await import(join(W.A.src, 'creator/things.mjs')), spotOf = (s, id) => spotsOf([...s.nodes.values()]).get(id);
  const g0 = all.find((n) => n.parent === ground && n.pose), near0 = g0.pose.at.map((v) => Number(v) / 1e6); let free = null; for (const [z, n] of [[SIZE, `${near0[0].toFixed(1)},${near0[2].toFixed(1)}`], [SIZE, '-30,-80'], [SIZE, '60,60'], ['36x36', `${near0[0].toFixed(1)},${near0[2].toFixed(1)}`]]) { free = (await god('A', 'free', z, '--near', n)).a; note(`free ${z} near ${n}`, free ?? {}); if (free?.at) break; } const [cx, cz] = free.at, at = (dx, dz) => `${(cx + dx).toFixed(2)},${(cz + dz).toFixed(2)}`, box = (a, b, c, d) => `${at(a, b)},${at(c, d)}`, Y = box(-13, -13, 13, 13);
  const put = async (kind, dx, dz, ...more) => { const r = await god('A', 'place', kind, '--in', ground, '--at', at(dx, dz), ...more); if (r.a?.ok !== true) note(`place ${kind}`, short(r)); return Object.values(r.a?.names ?? {})[0]; };

  const T = async (k, ...w) => { const b = Date.now(), r = await god(k, ...w); r.ms = Date.now() - b; return r; }, sh = (r) => ({ ...short(r), ms: r.ms }), ids1 = (r) => Object.values(r.a?.names ?? {}), wait = (ms = 900) => sleep(ms);
  const pos = (s, id) => { const p = spotOf(s, id); return p ? [p.x, p.z] : null; }, D2 = (a, b) => Math.hypot(a[0] - b[0], a[1] - b[1]), rel = (p) => p && [+(p[0] - cx).toFixed(2), +(p[1] - cz).toFixed(2)];
  const undo = async (n = 1, k = 'A') => { for (let i = 0; i < n; i++) await god(k, 'undo'); await wait(1000); };
  const Bob = {}; const bob = async (...w) => { const r = await node('D', [join(W.D.src, 'cli/souls.mjs'), ...w]); let j = null; try { j = JSON.parse(r.o); } catch { j = { raw: (r.o + r.e).slice(-300) }; } return j; };
  await part('bob', async () => {
    W.D = { src: W.A.src, top: join(work, 'D'), home: join(work, 'D', '.souls') }; mkdirSync(W.D.home, { recursive: true }); let ok = false;
    const pr = await node('D', [join(W.D.src, 'pair/pair.mjs'), '--directory', world.directory, '--world', world.world, '--gateway', world.gateway, '--device', 'r7d', '--label', 'r7d', '--name', 'Bob'], { onText: async (o) => { const asked = o.split('\n').map((l) => { try { return JSON.parse(l); } catch { return null; } }).find((j) => j?.step === 'approve'); if (!asked || ok) return; ok = true; await fetch(new URL('/v1/pair/approve', world.directory), { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ code: asked.code, confirm: true, test_person: 'Bob' }) }); } });
    let st = null; for (let i = 0; i < 20 && !st?.body; i++) { st = await bob('status'); if (!st?.body) { if (i === 2) await bob('act', 'life:join'); await sleep(1000); } } Bob.body = st?.body && (st.body.id ?? st.body); note('Bob is here', { code: pr.code, body: st?.body ?? st });
  });
  const bobAt = async () => { const s = await snap(), b = [...s.nodes.values()].find((n) => K(n) === 'souls:body'); const l = await bob('status'); return l?.at ?? l?.place ?? (b && pos(s, b.id)); };
  const walk = async (dx, dz) => { const b = Date.now(), r = await bob('walk', at(dx, dz), '--wait'); return { to: [dx, dz], ms: Date.now() - b, ...Object.fromEntries(['ok', 'code', 'why', 'result', 'end', 'arrived', 'reason', 'walked', 'detail', 'raw', 'refused'].filter((k) => r?.[k] !== undefined).map((k) => [k, r[k]])) }; };

  await part('numbers', async () => {
    note('at none', sh(await T('A', 'place', 'eden:lamp_post', '--each', 'eden:zzz'))); const before0 = await snap();
    const mk = async (dz) => { const id = await put('eden:stool', -20, dz); const r = await god('A', 'clone', id, '--count', '34', '--step', '1.15,0'); if (r.a?.ok !== true) note('clone', short(r)); };
    await mk(-14); await mk(-4); await wait(); const Y = box(-21, -16, 21, 0), R = box(-21, -16, 21, -10), before = await snap();
    note('at 70', sh(await T('A', 'place', 'eden:lamp_post', '--each', 'eden:stool', '--area', Y))); note('  nothing changed', { is: said(diff(before, await snap())) });
    const c = await T('A', 'check', 'place', 'eden:lamp_post', '--each', 'eden:stool', '--area', R); note('check at 35', { ...sh(c), ops: c.a?.ops?.length, expect: c.a?.expect, keys: Object.keys(c.a ?? {}) });
    const a = await T('A', 'place', 'eden:lamp_post', '--each', 'eden:stool', '--area', R); await wait(); let d = diff(before, await snap()); note('at 35, no question asked?', { ...sh(a), fresh: d.fresh.length, sample: JSON.stringify(a.a).slice(0, 500) });
    const b = await T('A', 'place', 'eden:lamp_post', '--each', 'eden:stool', '--area', R); await wait(); d = diff(before, await snap()); note('the same again', { ...sh(b), fresh: d.fresh.length });
    if (b.a?.ok) await undo(); if (a.a?.ok) await undo(); note('  one undo each', { is: said(diff(before, await snap())) });
    const [x, y] = await Promise.all([T('A', 'place', 'eden:lamp_post', '--each', 'eden:stool', '--area', R), T('B', 'place', 'eden:lamp_post', '--each', 'eden:stool', '--area', R)]); await wait(); note('two windows at once', { A: sh(x), B: sh(y), fresh: diff(before, await snap()).fresh.length }); if (x.a?.ok) await undo(); if (y.a?.ok) await undo(); note('  undone', { is: said(diff(before, await snap())) });
    await undo(4); note('  all undone', { is: said(diff(before0, await snap())) });
  });
  await part('scatter', async () => {
    const before0 = await snap(); let n = 0; const mk = async (...w) => { const r = await god('A', ...w); if (r.a?.ok) n++; else note(w.slice(0, 3).join(' '), short(r)); return ids1(r)[0]; };
    await mk('place', 'eden:pond', '--circle', `${at(-10, -10)},7`, '--in', ground); await mk('place', 'eden:footpath', '--path', `[[${at(-20, 6)}],[${at(20, 6)}]]`, '--width', '3', '--in', ground);
    const bench = await mk('place', 'eden:bench', '--in', ground, '--at', at(0, 9)); await mk('name-place', 'Birch Hill', '--rect', `${at(0, 0)},40,40`); await wait(); const before = await snap();
    const c = await T('A', 'check', 'place', 'eden:pine', '--scatter', '20', '--in', 'Birch Hill'), a = await T('A', 'place', 'eden:pine', '--scatter', '20', '--in', 'Birch Hill'); await wait(); const s = await snap(), d = diff(before, s), P = d.fresh.map((i) => pos(s, i)), rp = P.map(rel);
    const G = c.a?.ops?.map((o) => o.at) ?? []; note('20 pines', { check: sh(c), done: sh(a), fresh: d.fresh.length, others: said({ ...d, fresh: [] }) });
    const near = (q) => Math.min(...P.map((p) => D2(p, q))).toFixed(2); let pair = 99; P.forEach((p, i) => P.slice(i + 1).forEach((q) => { pair = Math.min(pair, D2(p, q)); }));
    note('  where', { pondClear: (Math.min(...rp.map((p) => Math.hypot(p[0] + 10, p[1] + 10))) - 7).toFixed(2), pathClear: (Math.min(...rp.map((p) => Math.abs(p[1] - 6))) - 1.5).toFixed(2), nearestTwo: pair.toFixed(2), bench: near(pos(s, bench)), inArea: rp.every((p) => Math.abs(p[0]) <= 20 && Math.abs(p[1]) <= 20), firstChecked: JSON.stringify(G.slice(0, 2)), firstDone: JSON.stringify(rp.slice(0, 2)), spots: rp });
    for (const [x, z] of [[-19, 0], [19, 2], [2, -19], [2, 19]]) note('  Bob walks through', await walk(x, z));
    const again = await T('A', 'place', 'eden:pine', '--scatter', '20', '--in', 'Birch Hill'); await wait(); note('the same words again', { ...sh(again), fresh: diff(before, await snap()).fresh.length }); if (again.a?.ok) await undo(); await undo(); note('  one undo each', { is: said(diff(before, await snap())) });
    note('too small, r 0.4', sh(await T('A', 'place', 'eden:pine', '--scatter', '1', '--circle', `${at(12, -10)},0.4`))); note('in the pond', sh(await T('A', 'place', 'eden:pine', '--scatter', '3', '--circle', `${at(-10, -10)},4`)));
    let want = 64; for (let i = 0; i < 6; i++) { const r = await T('A', 'place', 'eden:pine', '--scatter', String(want), '--circle', `${at(-3, -10)},7`); note(`${want} in a circle half in the pond`, sh(r)); if (r.a?.ok) { await wait(); const s2 = await snap(); note('  where', { pondClear: (Math.min(...diff(before, s2).fresh.map((i) => rel(pos(s2, i))).map((p) => Math.hypot(p[0] + 10, p[1] + 10))) - 7).toFixed(2) }); await undo(); break; } if (!r.a?.fits) break; want = r.a.fits; }
    for (const g of ['0', '3']) { const r = await T('A', 'place', 'eden:pine,eden:oak', '--scatter', '12', '--circle', `${at(10, -8)},9`, '--gap', g); note(`two kinds, gap ${g}`, sh(r)); if (r.a?.ok) await undo(); }
    const [x, y] = await Promise.all([T('A', 'place', 'eden:pine', '--scatter', '10', '--in', 'Birch Hill'), T('B', 'place', 'eden:pine', '--scatter', '10', '--in', 'Birch Hill')]); await wait(); { const s3 = await snap(), P3 = diff(before, s3).fresh.map((i) => pos(s3, i)); let m = 99; P3.forEach((p, i) => P3.slice(i + 1).forEach((q) => { m = Math.min(m, D2(p, q)); })); note('two windows at once', { A: sh(x), B: sh(y), fresh: P3.length, nearestTwo: m.toFixed(2) }); } if (x.a?.ok) await undo(); if (y.a?.ok) await undo(); note('  undone', { is: said(diff(before, await snap())) });
    const h = await god('A', 'land', 'hill', '--at', at(10, -9), '--height', '9', '--radius', '20'); note('a hill', short(h)); if (h.a?.ok) { await wait(1500); const b2 = await snap(), r = await T('A', 'place', 'eden:pine', '--scatter', '8', '--circle', `${at(10, -9)},9`); await wait(); note('8 on its slope', { ...sh(r), fresh: diff(b2, await snap()).fresh.length }); if (r.a?.ok) { note('  Bob climbs', await walk(10, -9)); await undo(); } await undo(); }
    // a helper's area
    const cl = await god('A', 'build', 'claim', 'corner', '--area', box(2, -18, 12, -8), '--helper'), hid = `c_${String(cl.a?.claim?.helper).replace(/^c_/, '')}`; note('claimed', { ok: cl.a?.ok, claim: cl.a?.claim?.id }); for (let i = 0; i < 20 && !(await god('A', 'status', '--creator', hid)).a?.connected; i++) await sleep(500);
    const b3 = await snap(), inC = (p) => p[0] >= 2 && p[0] <= 12 && p[1] >= -18 && p[1] <= -8; let r = await T('A', 'place', 'eden:pine', '--scatter', '12', '--area', box(-1, -19, 16, -4)); await wait(); let s4 = await snap(); note("the lead's 12 round a helper's area", { ...sh(r), inside: diff(b3, s4).fresh.filter((i) => inC(rel(pos(s4, i)))).length, fresh: diff(b3, s4).fresh.length }); if (r.a?.ok) await undo();
    r = await T('A', 'place', 'eden:pine', '--scatter', '4', '--area', box(-1, -19, 16, -4), '--creator', hid); await wait(); s4 = await snap(); note("the helper's 4 over the same", { ...sh(r), inside: diff(b3, s4).fresh.filter((i) => inC(rel(pos(s4, i)))).length, fresh: diff(b3, s4).fresh.length }); if (r.a?.ok) { await god('A', 'undo', '--creator', hid); await wait(); if (!none(diff(b3, await snap()))) await undo(); }
    const eb = ids1(await god('A', 'place', 'eden:bench', '--in', ground, '--at', at(1.0, -13)))[0]; r = await T('A', 'place', 'eden:lamp_post', '--each', eb); await wait(); s4 = await snap(); note("the lead's lamp at a bench beside the helper's area", { ...sh(r), at: r.a?.ok ? ids1(r).map((i) => rel(pos(s4, i))) : null }); if (r.a?.ok) await undo(); await undo();
    const hb = await god('A', 'place', 'eden:bench', '--in', ground, '--at', at(11, -9), '--creator', hid); r = await T('A', 'place', 'eden:lamp_post', '--each', ids1(hb)[0] ?? 'x', '--creator', hid); await wait(); s4 = await snap(); note("the helper's lamp at its bench in its corner", { bench: short(hb), ...sh(r), at: r.a?.ok ? ids1(r).map((i) => rel(pos(s4, i))) : null, inside: r.a?.ok ? inC(rel(pos(s4, ids1(r)[0]))) : null });
    r = await T('A', 'place', 'eden:lamp_post', '--each', bench, '--creator', hid); note("the helper's lamp at a bench outside", sh(r)); await god('A', 'build', 'release', cl.a?.claim?.id); await wait();
    note('left over', { is: said(diff(before, await snap())) });
  });
  await part('hard', async () => {
    const before = await snap(), mk = async (...w) => { const r = await god('A', ...w); if (!r.a?.ok) note(w.slice(0, 5).join(' '), short(r)); return ids1(r)[0]; };
    const each = async (name, ids, kind = 'eden:lamp_post', ...more) => { const r = await T('A', 'place', kind, '--each', ids, ...more); await wait(); const s = await snap(), made = r.a?.ok ? ids1(r) : []; const v = made.map((i) => ({ at: rel(pos(s, i)), parent: K(s.nodes.get(s.nodes.get(i).parent)), sameParent: ids.split(',').some((q) => s.nodes.get(q)?.parent === s.nodes.get(i).parent), y: s.nodes.get(i).pose?.at?.[1] })); note(name, { ...sh(r), by: ids.split(',').slice(0, 3).map((q) => rel(pos(s, q))), made: v }); return r; };
    // a road, and a bench squeezed between two roads
    await mk('place', 'eden:footpath', '--path', `[[${at(-20, 16)}],[${at(20, 16)}]]`, '--width', '3', '--in', ground); const rb = await mk('place', 'eden:bench', '--in', ground, '--at', at(-15, 13.9)); let r = await each('a bench at the edge of a path (path z 14.5 to 17.5)', rb); if (r.a?.ok) await undo();
    // a Soul beside a bench
    if (Bob.body) { note('Bob goes', await walk(-10, 10)); const sb = await mk('place', 'eden:bench', '--in', ground, '--at', at(-10, 8.8)); await wait(); const s = await snap(), bb = [...s.nodes.values()].find((n) => K(n) === 'souls:body'); note('  Bob stands', { hidden: !bb, at: bb && rel(pos(s, bb.id)) }); for (const d of [undefined, '0.5']) { r = await each(`a lamp at the bench beside Bob${d ? ', --dist 0.5' : ''}`, sb, 'eden:lamp_post', ...(d ? ['--dist', d] : [])); if (r.a?.ok) await undo(); } note('  Bob walks on', await walk(0, 12)); }
    // a door: a new cottage, a bench 1 m before its door; and things in its rooms
    const cot = await mk('place', 'eden:cottage', '--in', ground, '--at', at(4, -8)); await wait(1500); let s = await snap(); const kidsOf2 = (id) => [...s.nodes.values()].filter((n) => { for (let p = s.nodes.get(n.parent); p; p = s.nodes.get(p.parent)) if (p.id === id) return true; return false; }), inC = cot ? kidsOf2(cot) : []; note('the cottage', { id: cot, kinds: inC.map((n) => `${K(n).slice(5)}${n.fields[5] !== undefined ? `@${n.fields[5]}` : ''}`), doorFields: inC.concat([s.nodes.get(cot)]).filter((n) => n?.fields?.[22]).map((n) => [K(n), JSON.stringify(n.fields[22]).slice(0, 200)]) });
    const door = inC.find((n) => /door/.test(K(n))); if (door) { const dp = pos(s, door.id), c = pos(s, cot), u = [(dp[0] - c[0]) / D2(dp, c), (dp[1] - c[1]) / D2(dp, c)]; note('its door', { at: rel(dp) }); for (const off of [1.3, 2.2]) { const q = [dp[0] + u[0] * off, dp[1] + u[1] * off], db = ids1(await god('A', 'place', 'eden:stool', '--in', ground, '--at', `${q[0].toFixed(2)},${q[1].toFixed(2)}`))[0]; if (!db) { note(`  no stool ${off} m before it`, {}); continue; } r = await each(`a stool ${off} m before the door`, db); if (r.a?.ok) { s = await snap(); note('  the lamp from the door', { m: D2(pos(s, ids1(r)[0]), dp).toFixed(2) }); await undo(); } await undo(); } }
    const rooms = inC.filter((n) => /:room$/.test(K(n))); for (const room of rooms.slice(0, 3)) { const f = await god('A', 'place', 'eden:stool', '--in', room.id, '--at', '0,0'); const st = ids1(f)[0]; if (!st) { note('no stool in that room', short(f)); continue; } r = await each(`a stool in a room (${room.id.split('-')[1]})`, st, 'eden:crate'); if (r.a?.ok) await undo(); const nr = await T('A', 'place', 'eden:crate', '--near', st); note('  the older `place --near` it', sh(nr)); if (nr.a?.ok) await undo(); await undo(); }
    // on a table: left out, said
    const tb = await mk('place', 'eden:table', '--in', ground, '--at', at(-6, 2)), cup = await mk('place', 'eden:cup', '--on', tb ?? 'x'); if (cup) { r = await each('a cup on a table and the table', `${cup},${tb}`); if (r.a?.ok) await undo(); r = await each('only the cup', cup); if (r.a?.ok) await undo(); }
    // names: --not with a name, a shared name, a gone thing, a room; ids gone
    const n1 = await mk('place', 'eden:chair', '--in', ground, '--at', at(-16, -2)), n2 = await mk('place', 'eden:chair', '--in', ground, '--at', at(-13, -2)), n3 = await mk('place', 'eden:chair', '--in', ground, '--at', at(-10, -2)); await god('A', 'about', n1, '--title', 'Red chair'); await god('A', 'about', n2, '--title', 'Red chair'); await wait(); const C = ['--kind', 'eden:chair', '--area', box(-18, -4, -8, 0)];
    note('--not a name two share', sh(await T('A', 'select', ...C, '--not', 'Red chair', '--remove'))); note('--not a name none has', sh(await T('A', 'select', ...C, '--not', 'Blue chair', '--remove'))); if (rooms[0]) note('--not a room', sh(await T('A', 'select', ...C, '--not', rooms[0].id, '--remove'))); note('--ids a name', sh(await T('A', 'select', '--ids', 'Red chair', '--remove'))); note('--each a name', sh(await T('A', 'place', 'eden:lamp_post', '--each', 'Red chair'))); note('--each a word in many kinds', sh(await T('A', 'check', 'place', 'eden:lamp_post', '--each', 'chair', '--not', 'Red chair')));
    await god('B', 'remove', n3); await wait(); note('--ids one gone', sh(await T('A', 'select', '--ids', `${n1},${n3}`, '--remove'))); note('--not one gone', sh(await T('A', 'select', ...C, '--not', n3, '--remove'))); note('--each one gone', sh(await T('A', 'place', 'eden:lamp_post', '--each', `${n1},${n3}`))); note('all but one, check', sh(await T('A', 'check', 'select', ...C, '--not', n1, '--remove'))); note('  the two still stand', { yes: [n1, n2].every((i) => i) && (await snap()).nodes.has(n1) });
    for (let i = 0; i < 24; i++) { const s5 = await snap(); if (none(diff(before, s5))) break; await undo(); } note('left over', { is: said(diff(before, await snap())) });
  });
  await part('wet scenes', async () => {
    const before = await snap(); await god('A', 'place', 'eden:pond', '--circle', `${at(-8, -8)},8`, '--in', ground); await god('A', 'place', 'eden:river', '--path', `[[${at(-20, 12)}],[${at(20, 12)}]]`, '--width', '6', '--in', ground).then((r) => note('a river', short(r))); await wait();
    for (const [sc, x, z] of [['cottage', -8, -8], ['camp-fire', -8, -1], ['camp-fire', 4, 12], ['market-stall', 4, 8], ['picnic-lawn', -8, -8]]) { const r = await T('A', 'scene', 'place', sc, '--at', at(x, z)); note(`${sc} at ${x},${z}`, sh(r)); if (r.a?.ok) await undo(); else if (r.a?.nearest?.at) { const q = await T('A', 'scene', 'place', sc, '--at', r.a.nearest.at.join(',')); note('  at the nearest spot given', { from: rel(r.a.nearest.at), ...sh(q) }); if (q.a?.ok) await undo(); } }
    for (let i = 0; i < 6; i++) { if (none(diff(before, await snap()))) break; await undo(); } note('left over', { is: said(diff(before, await snap())) });
  });
  await part('areas', async () => {
    const seen = new Map(); for (const n of all) if (Array.isArray(n.fields[11]) && !/:(room|floor)$/.test(K(n))) { const nm = (n.fields[4] && n.id) || n.id; seen.set(n.id, K(n)); void nm; }
    const by = {}; let c = 0; for (const [id, k] of seen) { if ((by[k] ??= []).length >= 2 || c >= 45) continue; c++; const r = await T('A', 'check', 'place', 'eden:pine', '--scatter', '3', '--in', id); by[k].push(r.a?.ok ? `ok ${r.ms}` : `${r.a?.code}: ${String(r.a?.detail).slice(0, 110)} ${r.ms}`); } note('3 pines in each kind of area', by);
    const names = (await god('A', 'names')).a; note('names', { keys: Object.keys(names ?? {}).slice(0, 8) });
  });
  await part('big', async () => {
    const before = await snap(); for (const k of ['eden:bench', 'eden:lamp_post', 'bench']) { const l = (await god('A', 'select', '--kind', k)).a; note(`${k} here`, { n: l?.selected }); const r = await T('A', 'check', 'place', 'eden:lamp_post', '--each', k); note(`  check at each ${k}`, sh(r)); }
    const l = (await god('A', 'select', '--kind', 'eden:bench')).a?.things ?? []; if (l.length) { const r = await T('A', 'place', 'eden:lamp_post', '--each', l.slice(0, 40).map((t) => t.id).join(',')); await wait(1500); const d = diff(before, await snap()); note('a lamp at 40 benches', { ...sh(r), fresh: d.fresh.length, others: said({ ...d, fresh: [] }) }); if (r.a?.ok) { await undo(); note('  one undo', { is: said(diff(before, await snap())) }); } }
    for (const n of ['30', '64']) for (const w of [['--near', at(0, 0), '--radius', '60'], ['--near', at(0, 0), '--radius', '150']]) { const r = await T('A', 'place', 'eden:pine', '--scatter', n, ...w); await wait(1500); note(`${n} pines within ${w[3]} m`, { ...sh(r), fresh: diff(before, await snap()).fresh.length }); if (r.a?.ok) await undo(); } note('left over', { is: said(diff(before, await snap())) });
  });
} catch (e) { facts.failed = String(e.stack ?? e).slice(0, 1200); say('FAILED', facts.failed); }
save(); await down(); say('all down'); process.exit(facts.failed ? 1 : 0);
