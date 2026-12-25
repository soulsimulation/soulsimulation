// proof.mjs old|turn|one|two|three <dir>: a world made and lived in on 0.197, brought to the new engine, its ground turned
// into blocks, then given the town and rid of it again, with somebody else's edits all the while and the engine restarted.
import { join, resolve } from 'node:path'; import { createHash } from 'node:crypto'; import { execFileSync } from 'node:child_process'; import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'; import { pathToFileURL } from 'node:url';
import { startWorld, stopWorld, stopCreators, creatorOf, health, short, env, seat, PKG, sleep, client } from './lib.mjs';
const [stage, d] = process.argv.slice(2), dir = resolve(d), root = process.env.ROOT, t0 = Date.now(), R = { stage }, log = (...a) => console.log(((Date.now() - t0) / 1000).toFixed(1).padStart(7), ...a); mkdirSync(dir, { recursive: true });
const X = await import(pathToFileURL(join(root, 'tools/worlds/extend/extension.mjs')).href), T = await import(pathToFileURL(join(root, 'tools/worlds/extend/extend.mjs')).href), { onDisk } = await import(pathToFileURL(join(root, 'tools/worlds/extend/record.mjs')).href), { importOf } = await import(pathToFileURL(join(client.src, 'creator/genesis.mjs')).href);
let world, c, polling = true, phase = 'start', wrong = 0; const steps = [], timed = [], seats = [];
const poll = (async () => { let last; while (polling) { const h = world && health(world); if (h && h.written !== last) { last = h.written; steps.push({ phase, max: h.ticks.max_us, last: h.last_tick_us, over: h.over_budget, count: h.ticks.count }); } await sleep(200); } })();
const longest = (p) => { const s = steps.filter((x) => x.phase === p); return s.length ? { longest_ms: Math.max(...s.map((x) => x.max)) / 1000, steps_over_50_ms: Math.max(0, s.at(-1).over - s[0].over) } : null; };
const must = (what, ok, more = '') => { if (!ok) wrong++; log(ok ? 'OK   ' : 'WRONG', what, typeof more === 'string' ? more : short(more, 1500)); return ok; };
const call = async (r) => { const s = Date.now(), a = await c.call(r, 600_000); if (['edit', 'undo'].includes(r.op)) timed.push({ phase, op: r.op === 'undo' ? 'undo' : `${r.ops?.[0]?.op} x${r.ops?.length}${r.ops?.[0]?.rows ? ` of ${r.ops[0].rows.length} rows` : ''}`, step: r.step, ms: Date.now() - s, code: a.ok ? null : a.code }); return a; };
const look = async () => { for (let k = 0; ; k++) try { return await T.exported(call); } catch (e) { if (k > 90) throw e; await sleep(1000); } };
const keep = (name, w) => writeFileSync(join(dir, `${name}.json`), JSON.stringify(w)), kept = (name) => JSON.parse(readFileSync(join(dir, `${name}.json`), 'utf8'));
const plain = (n) => n.kind.split('@')[0], sha = (v) => createHash('sha256').update(JSON.stringify(v)).digest('hex').slice(0, 12), body = (n) => /:(body|soul|person)$/.test(plain(n)) || n.fields?.[2]?.hex === undefined && /body/.test(n.kind);
/** `now` against `was`, to the bit: every node's kind, parent, pose, links and fields; aside: the sky, Souls' bodies, and the root's mark that says the tiles are in blocks (168). */
function same(was, now) {
  const A = new Map(was.nodes.map((n) => [n.id, n])), B = new Map(now.nodes.map((n) => [n.id, n])), g = X.groundOf(was), h = X.groundOf(now), differ = [];
  for (const [id, n] of A) { const m = B.get(id); if (!m || body(n)) continue; const f = (q) => JSON.stringify([q.kind, q.parent, q.pose, q.links, Object.entries(q.fields).filter(([k]) => q.parent !== null || ((k < 70 || k > 79) && Number(k) !== 168))]); if (f(n) !== f(m)) { const w = ['kind', 'parent', 'pose', 'links'].filter((k) => JSON.stringify(n[k]) !== JSON.stringify(m[k])); for (const k of new Set([...Object.keys(n.fields), ...Object.keys(m.fields)])) if ((n.parent !== null || ((k < 70 || k > 79) && Number(k) !== 168)) && JSON.stringify(n.fields[k]) !== JSON.stringify(m.fields[k])) w.push(`field ${k}`); differ.push([plain(n), id, w.join(' ')]); } }
  const gone = was.nodes.filter((n) => !B.has(n.id) && !body(n)), more = now.nodes.filter((n) => !A.has(n.id) && !body(n));
  return { ok: !differ.length && !gone.length && !more.length, things: A.size, ground_the_same: JSON.stringify(g.fields) === JSON.stringify(h.fields), ground: [sha(g.fields[25]), sha(h.fields[25]), g.fields[25].length, h.fields[25].length], differ: differ.slice(0, 8), n: [differ.length, gone.length, more.length], gone: gone.slice(0, 6).map((n) => [plain(n), n.id]), more: Object.entries(Object.groupBy(more, plain)).map(([k, v]) => [k, v.length]).slice(0, 12) };
}
const logFile = () => join(dir, 'logs/worldd.log'), ups = () => (readFileSync(logFile(), 'utf8').match(/^listening /gm) ?? []).length;
const restart = async (why) => { const n = ups(), s = Date.now(); process.kill(world.pid, 'SIGUSR1'); for (let k = 0; k < 1500 && ups() === n; k++) await sleep(200); const ms = Date.now() - s; log('the engine started again', why, ms, 'ms', ups() > n ? '' : 'NOT UP'); return ms; };
const at = (x, z) => [Math.round(x * 1000), 0, Math.round(z * 1000)];
let edits = 0; const somebody = async (what, ops) => { const a = await call({ op: 'edit', ops, build: 'somebody', step: `own-${stage}-${++edits}` }); log('somebody', what, short({ ok: a.ok, code: a.code, detail: a.detail, names: a.names }, 300)); return a; };
const put = (kind, x, z, title) => [{ op: 'place', name: 1, kind, in: ground, at: at(x, z), on_ground: true, ...(title ? { title } : {}) }];
const keptOf = async (test) => (await T.keptBy(call)).filter(test);
let ground, ext, rec; const file = join(dir, 'ext.json');
const open = async (more = {}) => { const p = join(dir, 'port'); if (!existsSync(p)) { const { freePorts } = await import(pathToFileURL(join(root, 'tools/playtest/arena/new-engine/world.mjs')).href); writeFileSync(p, String(await freePorts())); } const s = Date.now(); world = await startWorld({ dir, port: Number(readFileSync(p, 'utf8')), env, readyMs: 900_000, ...more }); c = await creatorOf(world, join(dir, 'seats')); log('ready', Date.now() - s, 'ms, creator', c.id.slice(0, 4)); };
const more = () => ({ yes: 'dev', call, records: onDisk(file) });
const send = async (name, o = {}) => { phase = name; const s = Date.now(); let n = 0; const a = await T.send(ext, { ...more(), importOf, ...o, after: async (k, ops, r, tries) => { n = k; if (tries > 1) log('  edit', k, 'took', tries, 'tries'); await o.after?.(k, ops); } }); log(name.toUpperCase(), Date.now() - s, 'ms', short(a, 1800)); return { ...a, sent: n }; };
const undo = async (name, o = {}) => { phase = name; const s = Date.now(); const a = await T.undo(ext, { ...more(), ...o, after: async (k, _, r, tries) => { if (tries > 1) log('  undo', k, 'took', tries, 'tries'); await o.after?.(k); } }); log(name.toUpperCase(), Date.now() - s, 'ms', short({ ...a, stays: undefined }, 1500), 'stays', short(a.stays?.slice(0, 6), 900)); return a; };
const back = async (name, o = {}) => { phase = name; const s = Date.now(); const a = await T.back(ext, { ...more(), send: true, ...o, after: async (k, _, r, tries) => { if (tries > 1) log('  back', k, 'took', tries, 'tries'); await o.after?.(k); } }); log(name.toUpperCase(), Date.now() - s, 'ms', short({ ...a, stays: undefined }, 1500), 'stays', short(a.stays?.slice(0, 6), 900)); return a; };
process.on('SIGTERM', async () => { polling = false; for (const s of seats) await s.stop().catch(() => {}); await stopCreators(); if (world) await stopWorld(world); process.exit(1); });

// N40's step as `deploy tiles` asks for it: the world's own engine is told, the next start does it.
const turned = async (into) => { const said = execFileSync(join(env.V2_BIN, 'worldd'), ['tiles', '--dir', join(dir, 'world'), into], { encoding: 'utf8' }); const ms = await restart(`to turn its ground ${into}`); let st; for (let k = 0; k < 600; k++) { st = JSON.parse(readFileSync(join(dir, 'world/tiles.step'), 'utf8')); if (['turned', 'refused'].includes(st.state)) break; await sleep(500); } log(into, said.trim(), short(st, 900)); return [st, ms]; };

const aSoul = async () => {
    const robin = await seat.pairSeat({ world, dir: join(dir, 'seats'), label: 'robin', name: 'Robin', pkg: PKG }); seats.push(robin); const named = await robin.cli('profile', 'name', 'Robin'), in_ = await robin.join(); log('robin joins', short(named, 200), short(in_ ?? null, 200)); const act = async (...w) => { const r = await robin.cli('act', ...w); log('robin', w.join(' '), short({ ok: r.ok, phase: r.phase, code: r.code, reason: r.reason, detail: r.detail }, 220)); return r; };
    const where = async () => { /* an export has no bodies: the creator's `space` has */ const { nodes = [] } = await call({ op: 'space' }), i = robin.info(), n = nodes.find((q) => q.id === i.body || (q.soul && i.soulId === q.soul) || q.name === 'Robin'); if (!n?.pos) { log('no Robin in', nodes.length, short(nodes.filter((q) => q.soul), 400)); return null; } return [0, 2].map((k) => Number(n.pos[k]) / 1e6); }, gets = async (what, test, ms = 900_000) => { const until = Date.now() + ms; let q; while (Date.now() < until) { q = await where(); if (q && test(...q)) break; await sleep(8000); } return must(`the Soul ${what}`, !!q && test(...q), short(q)); };
    return { robin, act, where, gets };
};
const S = {
  // On 0.197, with its own checkout, engine and client: people have built and changed the ground up to its very edge.
  async old() {
    await open({ facts: resolve(process.env.FACTS), checkout: process.env.CHECKOUT }); ground = X.groundOf(await look()).id; phase = 'lived in'; const ops = [], p = (kind, x, z, title) => ops.push({ op: 'place', name: ops.length + 1, kind, in: ground, at: at(x, z), on_ground: true, ...(title ? { title } : {}) });
    for (let k = 0; k < 12; k++) p(['eden:chair', 'eden:bench', 'eden:stool'][k % 3], -60 + 3 * k, -75, k ? undefined : 'First Seat'); for (let k = 0; k < 8; k++) p('eden:bench', -598, -400 + 60 * k); for (let k = 0; k < 6; k++) p('eden:stool', 400 + 20 * k, 598.5);
    for (let k = 0; k < 5; k++) p(['eden:crate', 'eden:barrel', 'eden:chair', 'eden:bench', 'eden:stool'][k], -615 - 2 * k, 120 + 3 * k, k ? undefined : 'Edge Camp'); p('eden:cabin', 200, -300, 'Old Cabin'); p('eden:shed', -500, -300);
    let a = await call({ op: 'edit', ops }); must('things placed on 0.197', a.ok, a.ok ? String(ops.length) : a);
    for (const w of [['place', 'eden:footpath', '--path', '[[-60,-90],[-200,-140],[-400,-120],[-590,-60]]', '--width', '4'], ['land', 'hill', '--at', '-565,-250', '--height', '9', '--radius', '70'], ['land', 'hill', '--at', '80,-575', '--height', '7', '--radius', '60']]) { a = await c.god(...w); must(`god ${w.slice(0, 2).join(' ')}`, a.ok, short(a, 300)); await sleep(2000); }
    await sleep(3000); const w = await look(); keep('lived-in', w); log('lived in', w.nodes.length, 'nodes', X.groundOf(w).fields[25].length, 'tiles');
  },
  // The new engine: the world's entries, the town refused, the ground turned.
  async turn() {
    const lived = kept('lived-in'), e = (() => { try { return execFileSync(join(env.V2_BIN, 'worldd'), ['entries', 'take', '--dir', join(dir, 'world'), '--kinds', join(root, 'content/kinds')], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], maxBuffer: 1 << 26 }); } catch (x) { return `EXIT ${x.status} ${x.stdout} ${x.stderr}`; } })(); writeFileSync(join(dir, 'entries.log'), e); const l = e.split('\n'); must('the new engine\'s entries are taken', !/^EXIT/.test(e), `${l.filter((q) => /: change /.test(q)).length} changed, ${l.filter((q) => /: add /.test(q)).length} added, ${l.filter((q) => /^kept/.test(q)).length} held; ${l.filter(Boolean).at(-1)?.slice(0, 200)}`);
    await open(); let w = await look(), n0 = -1; // the world itself defines the library's new kinds after its start
    for (let k = 0; k < 20 && w.nodes.length !== n0; k++) { n0 = w.nodes.length; await sleep(5000); w = await look(); }
    keep('on-new', w); const first = same(lived, w); must('the world of 0.197 on the new engine is the same, but for the library\'s new kinds', !first.n[0] && !first.n[1] && first.more.every(([k]) => k === 'souls:kind'), first);
    let a = await send('before the turn'); must('before its turn the town is refused, whole', !a.ok && a.code === 'extend.ground-in-one' && a.sent === 0, a.code); const w1 = await look(); must('nothing of it was sent', same(w, w1).ok, same(w, w1).n.join());
    phase = 'turn'; const [st, ms] = await turned('--into-blocks');
    must('its ground is in blocks', st.state === 'turned', `${st.state}: ${st.said}; away ${ms} ms`); const t = await look(); keep('turned', t); must('turned, it is the same', same(w, t).ok && same(w, t).ground_the_same, same(w, t));
  },
  // Whole in, others' edits before, during and after; out by name; what others did stays; then all.
  async one() {
    await open(); let was = await look(); ground = X.groundOf(was).id; let a = await somebody('a chair before', put('eden:chair', -30, -60, 'Mine Before')); must('somebody before', a.ok); const mineOld = Object.values(a.names)[0];
    let mid, far; const s = await send('in', { after: async (k) => { if (k === 12) { mid = await somebody('a stool on the old land meanwhile', put('eden:stool', -30, -56)); } } }); if (!must('the town is in', s.ok, s)) return; must('nothing old changed by it', !s.changed_that_should_not?.length, s.changed_that_should_not);
    const full = await look(); keep('with-town', full); log('with the town', full.nodes.length, 'nodes', X.groundOf(full).fields[25].length, 'tiles');
    far = await somebody('a bench on the new land', put('eden:bench', ...(process.env.FAR ?? '-1000,-100').split(',').map(Number), 'Far Bench')); must('somebody builds on the new land', far.ok, far);
    const hers = X.broughtBy(ext, full).find((n) => /:(bench|chair|stool|crate)$/.test(plain(n)) && n.parent === ground); if (hers) { const [x, , z] = hers.pose.at.map((v) => Number(v) / 1e6), m = await somebody(`moves a ${plain(hers)} of the town by a metre and a half`, [{ op: 'move', node: hers.id, in: ground, at: at(x + 1.5, z), on_ground: true }]); must('it is moved', m.ok, m); } else must('a loose thing of the town to move', false);
    const u = await undo('out by name'), un = await look(); keep('undone-1', un); must('the undo ends without a refusal', u.ok, u.code ?? ''); log('left', short(u.stays, 600), short(u.land_stays, 500)); must('what the others moved stays', !hers || un.nodes.some((n) => n.id === hers.id)); must('what others did stands', [mineOld, ...Object.values(mid?.names ?? {}), ...Object.values(far.names ?? {})].every((id) => un.nodes.some((n) => n.id === id)));
    must('the land under the far bench stays', !!u.land_stays); 
    // somebody takes their own things from the town's land; then the same command takes the rest
    a = await call({ op: 'edit', build: 'somebody', step: 'clears', ops: [Object.values(far.names)[0], ...(un.nodes.some((n) => n.id === hers?.id) ? [hers.id] : [])].map((id) => ({ op: 'remove', node: id })) }); must('somebody takes their own away', a.ok, short(a, 300));
    const u2 = await undo('the rest by name'), z = await look(); keep('undone-2', z); must('all of it is gone', u2.ok && !X.broughtBy(ext, z).length && !u2.land_stays, u2); compare('after the undo', was, z, mid?.ok ? 2 : 1);
  },
  // In again with the engine restarted in the middle, out by name with a restart in the middle, the rest by `back`, restarted in it too.
  async two() {
    await open(); const was = await look(); ground = X.groundOf(was).id; let r; const s = await send('in, restarted', { after: async (k) => { if (k === (Number(process.env.CUT) || 60)) r = restart('while the town goes in'); } }); await r; let e = s;
    for (let k = 0; !e.ok && k < 3; k++) { log('it ended with', e.code, '; the same command again'); e = await send(`in, on ${k + 1}`); } if (!must('the town is in, over the restart', e.ok, e)) return; const full = await look(); must('as planned', !e.changed_that_should_not?.length && !e.new?.differ?.length && e.new?.brought === e.new?.to_bring, short(e.new, 500));
    const f = kept('with-town'), h = (w) => sha(X.groundOf(w).fields[25]); must('the same land as the first time', h(f) === h(full), `${h(f)} ${h(full)}`);
    const u = await undo('out, restarted', { after: async (k) => { if (k === (Number(process.env.CUT_UNDO) || 40)) r = restart('while the undo runs'); } }); await r; must('the undo says that the rest needs back', !u.ok && u.code === 'undo.before-start', u.code);
    let b = await back('back, restarted', { after: async (k) => { if (k === (Number(process.env.CUT_BACK) || 6)) r = restart('while back runs'); } }); await r; for (let k = 0; !b.ok && k < 3; k++) { log('it ended with', b.code, b.detail?.slice(0, 300), '; the same command again'); b = await back(`back, on ${k + 1}`); }
    const z = await look(); keep('back-2', z); must('back took all of it', b.ok && !X.broughtBy(ext, z).length && !b.land_stays && !b.not_as_it_was, b); compare('after back', was, z, 0);
  },
  // Whole in, the engine restarted, a Soul, a bench and a hill on the new land: they stay, with their land; then all of it goes.
  async three() {
    await open(); const was = await look(); ground = X.groundOf(was).id;
    const { act, where, gets } = await aSoul();
    await act('walk:-560,-60'); const s = await send('in a third time'); if (!must('the town is in', s.ok, s)) return; await restart('after the town came'); await act('walk:-700,-60'); await gets('is on the new land', (x) => x < -650);
    const [fx, fz] = (process.env.FAR ?? '-1000,-100').split(',').map(Number); const bench = await somebody('a bench on the new land', put('eden:bench', fx, fz, 'Far Bench')); must('a bench', bench.ok, bench);
    const before = new Set((await keptOf(() => true)).map((e) => e.first)), hill = await c.god('land', 'hill', '--at', `${fx + 150},${fz + 130}`, '--height', '5', '--radius', '30'), hills = new Set((await keptOf((e) => !before.has(e.first))).map((e) => e.first)); log('the hill is', hills.size, 'edit'); must('a hill on the new land', hill.ok, hill);
    const u = await undo('out by name after a restart'); must('undo names back', !u.ok && u.code === 'undo.before-start', u.code);
    const b = await back('back, others there'), w1 = await look(); keep('back-3a', w1); must('back ends well', b.ok, b.code ?? ''); must('the bench stands, and the hill\'s land', w1.nodes.some((n) => n.id === Object.values(bench.names ?? {})[0]) && !!b.land_stays, b.land_stays); log('the Soul stands at', short(await where())); must('no thing of the town but what is named', b.things_left === (b.stays?.length ?? 0), `${b.things_left}`);
    const own = (await keptOf((e) => (e.build === 'somebody' || hills.has(e.first)) && e.state !== 'undone')); log('somebody\'s edits kept', short(own.map((e) => [e.first, e.step]), 400)); for (const e of own) { const a = await call({ op: 'undo', of: e.first }); must(`somebody takes ${e.step} back by name`, a.ok && !a.stays?.length, short(a, 300)); }
    await act('walk:-560,-60'); await gets('is on the old land again', (x) => x > -600); const b2 = await back('back, the rest'), z = await look(); keep('back-3b', z); must('all of it is gone', b2.ok && !X.broughtBy(ext, z).length && !b2.land_stays && !b2.not_as_it_was, b2); compare('after back', was, z, 0);
    await restart('at the end'); const y = await look(); must('and after one more start', same(z, y).ok && same(z, y).ground_the_same, same(z, y).n.join());
  },
  // A Soul alone on the new land, nothing of anybody's beside it: neither command takes the land from under it, both say who; it walks home, and the rest goes.
  async five() {
    await open(); const was = await look(); ground = X.groundOf(was).id; const { act, where, gets } = await aSoul();
    await act('walk:-560,-60'); const s = await send('in, a Soul near'); if (!must('the town is in', s.ok, s)) return; await act('walk:-700,-60'); await gets('is on the new land', (x) => x < -699); await sleep(5000); const p0 = await where();
    const alone = async (what, a) => { const w = await look(), p = await where(); log(what, short({ ok: a.ok, code: a.code, detail: a.detail, land: a.land_stays, stays: a.stays }, 900)); must(`${what}: it does not say that all is well`, !a.ok, a.code); must(`${what}: it names the Soul`, /Robin/.test(JSON.stringify([a.detail, a.land_stays, a.stays])), a.detail); must(`${what}: the things are gone, the land under the Soul is there`, !X.broughtBy(ext, w).length && X.groundOf(w).fields[25].length > X.groundOf(was).fields[25].length, X.groundOf(w).fields[25].length); must(`${what}: the Soul stands where it stood`, !!p && Math.hypot(p[0] - p0[0], p[1] - p0[1]) < 3, short([p0, p])); };
    await alone('undo, a Soul alone out there', await undo('out by name, a Soul there')); await restart('with a Soul out there'); await gets('is there after the restart', (x) => x < -690); await alone('back, a Soul alone out there', await back('back, a Soul there'));
    await act('walk:-560,-60'); await gets('is on the old land again', (x) => x > -600); const b = await back('back, the Soul at home'), z = await look(); must('all of it is gone', b.ok && !X.broughtBy(ext, z).length && !b.land_stays && !b.not_as_it_was, b); compare('after back', was, z, 0);
  },
  // Others at it while it comes and goes: a thing of the town moved while it still comes, the creator's own copy of one, and a thing put into a house in the moment before the house goes.
  async four() {
    await open(); const was = await look(); ground = X.groundOf(was).id; let moved = null, during = null;
    const LOOSE = ['eden:sign', 'eden:log', 'eden:tire', 'eden:debris_pile', 'eden:palm', 'eden:bench', 'eden:chair', 'eden:crate'], town = (w, is) => X.broughtBy(ext, w).filter((n) => is(plain(n), n)), has = (w, id) => w.nodes.some((n) => n.id === id);
    const carry = async (k) => { if (moved || k < 60 || k % 10) return; for (const n of town(await look(), (q, n) => LOOSE.includes(q) && n.parent === ground).slice(0, 6)) { const [x, , z] = n.pose.at.map((v) => Number(v) / 1e6), a = await somebody(`moves a ${plain(n)} of the town while it still comes (after edit ${k})`, [{ op: 'move', node: n.id, in: ground, at: at(x + 2, z + 1), on_ground: true }]); if (a.ok) { moved = n.id; return; } } };
    const s = await send('in, others at it', { after: carry }); if (!must('the town is in', s.ok, s)) return; must('a thing of it was moved while it came', !!moved); const full = await look(), shed = town(full, (q, n) => ['eden:shed', 'eden:tram_stop', 'eden:cabin'].includes(q) && n.id !== moved).at(-1);
    let copy = null; for (const spot of ['-60,-75', '-90,-110', '60,120', '-150,60', '120,-150', '200,200', '-300,-300']) { const a = await c.god('clone', shed.id, '--at', spot); log('the creator copies', plain(shed), spot, short(a, 300)); if (a.ok) { copy = a.copies?.[0] ?? null; break; } } must('the creator has a copy in the old camp', !!copy && has(await look(), copy));
    const under = (id) => full.nodes.filter((n) => n.parent === id), rooms = (id) => under(id).filter((n) => plain(n) === 'eden:floor').flatMap((f) => under(f.id)).filter((n) => plain(n) === 'eden:room'), homes = new Set(town(full, (q, n) => n.parent === ground && n.id !== moved && rooms(n.id).length > 0).map((n) => n.id)); log('houses with rooms', homes.size); let asked = 0, stale = null;
    const slip = async (r) => { // the tool has looked and made its edit; before the world has it, somebody puts something down in there
      const h = !during && asked < 6 && r.op === 'edit' && r.ops[0]?.op === 'remove' ? r.ops.map((o) => o.node).find((id) => homes.has(id)) : null; if (!h) return call(r); asked++;
      let last; for (const room of rooms(h)) for (const [x, z] of [[0, 0], [0.6, 0.6], [-0.6, 0.6], [0.6, -0.6], [-0.6, -0.6]]) { if (during) break; const a = await call({ op: 'edit', build: 'somebody', step: `slip-${++edits}`, ops: [{ op: 'place', name: 1, kind: 'eden:basket', in: room.id, at: at(x, z), title: 'Put In Meanwhile' }] }); last = a; if (a.ok) during = { id: Object.values(a.names)[0], home: h }; }
      if (!during) log('nothing could be put into', h, short(last, 400));
      const a = await call(r); if (during) { stale = a.code ?? 'ok'; log('somebody put a basket into a house just before its removal; the world says to the removal', short(a, 400)); } return a;
    };
    await restart('so that no undo reaches it'); const b = await back('back, others at it', { call: slip }), w = await look(); keep('back-4a', w); must('back ends well', b.ok, b.code ?? ''); must('a basket was put in just before a house went', !!during); must('that removal was refused, whole', stale === 'edit.stale', String(stale));
    must('the basket stands in its house', !!during && has(w, during.id) && has(w, during.home)); must('the moved thing stands', has(w, moved)); must('the creator\'s copy stands', has(w, copy)); const named = new Set((b.stays ?? []).map((x) => x.id)); must('what stays is named, the copy is not the town\'s', named.has(moved) && named.has(during?.home) && !named.has(copy), short(b.stays, 900));
    const a = await call({ op: 'edit', build: 'somebody', step: 'clears-4', ops: [during?.id, moved, copy].filter(Boolean).map((node) => ({ op: 'remove', node })) }); must('somebody takes their own away', a.ok, short(a, 300));
    const b2 = await back('back, the rest of it'), z = await look(); keep('back-4b', z); must('all of it is gone', b2.ok && !X.broughtBy(ext, z).length && !b2.land_stays && !b2.not_as_it_was, b2); compare('after back', was, z, 0);
  },
  // The town out, the ground back into one piece: nothing is lost by it, and the town is refused whole again.
  async whole() {
    await open(); const was = await look(); ground = X.groundOf(was).id; phase = 'into one piece'; const [st, ms] = await turned('--into-one-piece'); must('its ground is in one piece again', st.state === 'turned', `${st.state}: ${st.said}; away ${ms} ms`);
    const z = await look(), q = same(was, z); keep('one-piece', z); must('nothing is lost by it', q.ok && q.ground_the_same, q); const t = same(kept('turned'), z); must('the ground is what it was before the town, to the bit', t.ground_the_same && !t.n[0] && !t.n[1], t);
    const a = await somebody('a chair after it', put('eden:chair', -20, -90)); must('somebody builds on', a.ok, a); const s = await send('refused again'); must('the town is refused, whole', !s.ok && s.code === 'extend.ground-in-one' && s.sent === 0, s.code);
  },
};
function compare(what, was, z, own) { const q = same(was, z); must(`${what}: the ground is as before, to the bit`, q.ground_the_same, q.ground); must(`${what}: no old thing is gone or changed`, !q.n[0] && !q.n[1], q); must(`${what}: nothing more but what somebody put there (${own})`, q.n[2] === own, q.more); }
try { if (existsSync(process.env.EXT ?? '') ) { ext = JSON.parse(readFileSync(process.env.EXT, 'utf8')); if (!existsSync(file)) writeFileSync(file, JSON.stringify(ext)); } await S[stage](); }
catch (e) { wrong++; log('ENDS', String(e.stack ?? e).slice(0, 1800)); }
finally {
  polling = false; await poll; for (const p of new Set(steps.map((x) => x.phase))) log('steps', p, short(longest(p)));
  for (const p of new Set(timed.map((x) => x.phase))) { const t = timed.filter((x) => x.phase === p), m = t.map((x) => x.ms).toSorted((a, b) => a - b); log('edits', p, t.length, 'half within', m[m.length >> 1], 'ms, slowest', short(t.toSorted((a, b) => b.ms - a.ms).slice(0, 4).map((x) => [x.op, x.step, x.ms, x.code]), 600)); }
  for (const s of seats) await s.stop().catch(() => {}); await stopCreators(); if (world) { const h = health(world); log('health', short({ written: h?.written, refused: h?.refused, faults: h?.faults, stalled: h?.stalled, tiles: h?.tiles }, 600)); await stopWorld(world); } log(`${stage}: ${wrong} wrong`); process.exit(wrong ? 1 : 0);
}
