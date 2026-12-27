// What is laid along a line stands in the way (#11141), in a served copy of pond-village: node linewalk.mjs <repo>, with
// V2_BIN and V2_REPLICA_PKG naming the programs and OLD_BIN, OLD_PKG those of the release before, which lays the first ones.
import { spawn, spawnSync } from 'node:child_process';
import { join } from 'node:path';
import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
const R = process.argv[2], D = '/dev/shm/l2-line/world', PORT = process.env.PORT ?? '7810';
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let wrong = 0; const check = (what, ok, more = '') => { console.log(`${ok ? 'OK   ' : 'WRONG'} ${what} ${more}`); if (!ok) wrong++; };
mkdirSync(join(D, '..'), { recursive: true });
async function up(args, env = {}) {
  const w = { out: '' }, p = w.p = spawn('bash', [join(env.R ?? R, 'v2/tools/dev/run.sh'), ...args], { env: { ...process.env, ...env }, stdio: ['ignore', 'pipe', 'pipe'], detached: true });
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

const start = async (env, ...more) => { const w = await up([...more, '--dir', D, ...(process.env.CLIENT ? ['--client', process.env.CLIENT] : [])], env); for (const t = Date.now(); !say('soul', 'status').connected && Date.now() - t < 60_000; await sleep(1000)); say('soul', 'act', 'life:join', '--wait'); const st = say('soul', 'status'); body = st.body ?? st.body_id; console.log('body', body, 'at', at()); return w; };
/** How near a walk came to the line from a to b, m. */
const near = (seen, a, b) => Math.min(...seen.map(([x, , z]) => { const d = [b[0] - a[0], b[1] - a[1]], t = Math.max(0, Math.min(1, ((x - a[0]) * d[0] + (z - a[1]) * d[1]) / (d[0] ** 2 + d[1] ** 2))); return Math.hypot(x - a[0] - t * d[0], z - a[1] - t * d[1]); }));
const GATED = [[-34, -64], [-26, -64], [-26, -72], [-34, -72], [-34, -64]], YARD = [-30, -68]; let gatedId;
const HOMED = [[-34, -48], [-26, -48], [-26, -56], [-34, -56], [-34, -48]], HOME = [-30, -50]; let homedId;
const ROW = [[-20, -30], [-8, -30]], RING = [[-34, -44], [-26, -44], [-26, -36], [-34, -36], [-34, -44]], IN = [-30, -40], OUT = [-30, -33];
const set = (id, field, v) => { const r = say('god', 'batch', JSON.stringify([{ op: 'set', node: id, field, value: v }])); console.log(`set ${id} ${field} ${JSON.stringify(v)}: ${show(r)}`); return r; };
const said = () => readFileSync(join(D, 'logs/worldd.log'), 'utf8').split('\n').filter((l) => /was laid before its kind|gets no boxes|stay open until|somebody/.test(l));
/** Whether a walk went round the end of the line from a to b, and never through it. */
const round = (seen, a, b) => { const k = Math.abs(b[0] - a[0]) > Math.abs(b[1] - a[1]) ? 0 : 1, lo = Math.min(a[k], b[k]), hi = Math.max(a[k], b[k]); return near(seen, a, b) > 0.45 && seen.some((p) => p[2 * k] < lo || p[2 * k] > hi); };
rmSync('/dev/shm/l2-line', { recursive: true, force: true }); mkdirSync('/dev/shm/l2-line', { recursive: true }); let row, ring; const OLD = { V2_BIN: process.env.OLD_BIN, V2_REPLICA_PKG: process.env.OLD_PKG, R: process.env.OLD_R };
/** The open ground: the first node of the world's own. */
const ground = () => row.replace(/-\d+$/, '-1');
/** What a release does before a world's start: its kinds go to the world, tried on a copy first (`worldd entries`). */
function kinds() { const r = spawnSync(join(process.env.V2_BIN, 'worldd'), ['entries', 'take', '--dir', join(D, 'world'), '--kinds', join(R, 'content/kinds')], { encoding: 'utf8', timeout: 600_000 }); const out = `${r.stdout}${r.stderr}`.split('\n'); for (const l of out.filter((l) => /hedge|fence|garden_wall|kept|refused|rehears|taken|not taken/.test(l)).slice(0, 14)) console.log('INFO', l.slice(0, 300)); check('the world takes this release\'s hedge, fence and garden wall', r.status === 0 && ['hedge', 'fence', 'garden_wall'].every((k) => out.some((l) => new RegExp(`: change eden:${k} `).test(l))), `exit ${r.status}`); }
/** Whether a walk came by the point [x, z]. */
const by = (seen, [x, z]) => seen.some((p) => Math.hypot(p[0] - x, p[2] - z) < 0.8);
try {
  console.log('---- 0.200 lays them');
  let w = await start(OLD, '--copy', 'pond-village');
  row = idOf(place('eden:hedge', ROW, '--width', '1')); ring = idOf(place('eden:hedge', RING, '--width', '1')); check('0.200: a row and a ring are laid', !!row && !!ring, `${row} ${ring}`);
  const gated = gatedId = idOf(place('eden:fence', GATED, '--width', '1')), gate = say('god', 'place', 'eden:garden_gate', '--in', ground(), '--at', '-30,-64'); console.log('place gate', show(gate)); check('0.200: a fenced yard with a gate in it', !!gated && gate.ok !== false);
  const homed = homedId = idOf(place('eden:hedge', HOMED, '--width', '1')), bench = say('god', 'place', 'eden:bench', '--in', ground(), '--at', '-30,-53'); console.log('place bench', show(bench)); check('0.200: a ring with a bench in it', !!homed && bench.ok !== false); await sleep(1500);
  await walk(-14, -26, 'before the row'); let s = await walk(-14, -34, 'through the row'); check('0.200: it walks straight through the row', s.there && near(s.seen, ...ROW) < 0.3, near(s.seen, ...ROW).toFixed(2));
  s = await walk(...IN, 'into the ring'); check('0.200: and into the ring', s.there); await down(w); kinds();
  console.log('---- the new programs, the Soul stands in the ring');
  w = await start({}); console.log(said(w).join('\n')); check('new: the ring stays open and the log says so, without the Soul', said(w).length === 3 && !said(w).join().includes(body), said(w).join(' | '));
  const st = say('god', 'status'); console.log('status', JSON.stringify(st.left_open)); check('new: the creator is told which one stays open, and why', st.left_open?.length === 3 && /it would shut in a house, or something to sit or lie on/.test(st.left_open.find((l) => l.id === homedId)?.say) && /somebody was in it/.test(st.left_open.find((l) => l.id === ring)?.say) && /a gate stands in it/.test(st.left_open.find((l) => l.id === gatedId)?.say), JSON.stringify(st.left_open));
  let here = at(); check('new: the Soul stands where it stood', !!here && Math.hypot(here[0] - IN[0], here[2] - IN[1]) < 0.6, `${here}`);
  s = await walk(...OUT, 'out of the ring'); check('new: it gets out', s.there);
  await walk(-14, -34, 'behind the row'); s = await walk(-14, -26, 'to the other side of the row'); check('new: round the row laid before', s.there && round(s.seen, ...ROW), near(s.seen, ...ROW).toFixed(2));
  s = await walk(...YARD, 'into the yard with the gate'); check('new: the yard with the gate is open as before', s.there, `${s.end}`); await walk(-30, -60, 'out of it');
  const go = set(gatedId, 172, [[20000, 2000]]); check('new: an opening is made in its far side', go.ok !== false, go.code);
  s = await walk(...HOME, 'to the bench in its ring'); check('new: the Soul that was out comes home', s.there, `${s.end}`); await walk(-30, -46, 'out of it'); const told = /: (batch) '([^']*)'\. /.exec(st.left_open?.find((l) => l.id === homedId)?.say ?? '') ?? [], ho = say('god', told[1] ?? 'status', ...(told[2] ? [told[2]] : [])); check('new: the command the status gives makes an opening in the ring with the bench', !!told[2] && ho.ok !== false, show(ho));
  await walk(...OUT, 'beside the ring'); await down(w);
  console.log('---- the new programs again, nobody in the ring');
  w = await start({}); check('again: nothing stays open', said(w).length === 0 && say('god', 'status').left_open === undefined);
  s = await walk(...IN, 'into the ring'); check('again: nobody comes into the ring', !s.there && near(s.seen, [-34, -36], [-26, -36]) > 0.55, `${s.v.phase ?? s.v.code} ${s.v.reason ?? ''} ${s.v.detail ?? ''} ends ${s.end}`); await walk(...OUT, 'beside the ring');
  const o = set(ring, 172, [[20000, 2000]]); check('again: an opening is made', o.ok !== false, o.code); await sleep(1500);
  s = await walk(...IN, 'in by the opening'); check('again: in by the opening', s.there && by(s.seen, [-30, -36]), `${s.end}`);
  const shut = set(ring, 172, []); check('again: shut while it stands inside: refused by name', shut.ok === false && shut.code === 'edit.would-cut-off', JSON.stringify(shut).slice(0, 500));
  s = await walk(...OUT, 'out by the opening'); check('again: out by the opening', s.there && by(s.seen, [-30, -36])); const shuts = set(ring, 172, []); check('again: shut once nobody is inside', shuts.ok !== false, shuts.code); await sleep(1500);
  s = await walk(...IN, 'into the shut ring'); check('again: shut', !s.there, `ends ${s.end}`); console.log('undo', show(say('god', 'undo'))); await sleep(1500); s = await walk(...IN, 'in after the undo'); check('again: an undo opens it', s.there); await walk(-14, -26, 'out and away');
  const over = place('eden:hedge', [[-14, -28], [-14, -24]], '--width', '1'); check('again: laid over the standing Soul it is refused', over.ok === false && over.code === 'edit.would-bury', JSON.stringify(over).slice(0, 500));
  const ringed = place('eden:hedge', [[-17, -29], [-11, -29], [-11, -23], [-17, -23], [-17, -29]], '--width', '1'); check('again: laid round it, it is refused', ringed.ok === false && ringed.code === 'edit.would-cut-off', JSON.stringify(ringed).slice(0, 500));
  const f = join(D, 'box-hedge.json'); writeFileSync(f, JSON.stringify({ format: 'souls-entry/1', kind: 'way:box_hedge', owner: 'thing', geometry: { bounds_mm: [2000, 900, 600], border: { thick_mm: 600, high_mm: 900 } } }));
  const made = say('god', 'define', f); console.log('define', show(made)); const own = place(made.defines?.[0] ?? made.kind ?? 'way:box_hedge', [[-20, -20], [-8, -20]], '--width', '1'); check('again: a creator\'s own hedge is laid', own.ok !== false, own.code ?? ''); await sleep(1500);
  s = await walk(-14, -17, 'to the other side of the own hedge'); check('again: round the own hedge', s.there && round(s.seen, [-20, -20], [-8, -20]), near(s.seen, [-20, -20], [-8, -20]).toFixed(2));
  await walk(-14, -6, 'away from the hill'); console.log('raise', show(say('god', 'land', 'raise', '--at', '-14,-20', '--amount', '1.2', '--radius', '6'))); await sleep(2000); s = await walk(-14, -24, 'back round it on the hill'); check('again: round it on raised ground', s.there && round(s.seen, [-20, -20], [-8, -20]), `${near(s.seen, [-20, -20], [-8, -20]).toFixed(2)} ${s.end}`);
  await walk(-14, -26, 'before the row'); await down(w);
  console.log('---- 0.200 on that world, and back');
  w = await start(OLD); s = await walk(-14, -34, 'behind the row'); check('0.200: opens it, and the row stands in the way there too', s.there && round(s.seen, ...ROW), near(s.seen, ...ROW).toFixed(2)); const n = place('eden:hedge', [[-20, -52], [-8, -52]], '--width', '1'); check('0.200: lays another', n.ok !== false, n.code); await down(w);
  w = await start({}); await walk(-14, -49, 'before the last one'); s = await walk(-14, -55, 'behind it'); check('new again: that one stands in the way now', s.there && round(s.seen, [-20, -52], [-8, -52]), near(s.seen, [-20, -52], [-8, -52]).toFixed(2)); 
  console.log('---- the yard with the gate has its opening');
  await walk(-30, -60, 'before the yard'); s = await walk(...YARD, 'into the yard'); check('again: into the yard by its opening alone', s.there && by(s.seen, [-30, -72]) && !by(s.seen, [-30, -64]), `${s.end}`); await walk(-30, -76, 'out of it');
  await walk(-30, -59, 'behind the ring with the bench'); s = await walk(...HOME, 'to the bench'); check('again: to the bench by the opening alone', s.there && by(s.seen, [-30, -48]) && near(s.seen, [-26, -56], [-34, -56]) > 0.55, `${s.end}`); await walk(-30, -46, 'out of it');
  console.log('---- a fence and a garden wall');
  const FENCE = [[-18, -64], [-10, -64], [-10, -72], [-18, -72], [-18, -64]], fence = idOf(place('eden:fence', FENCE, '--width', '1')); check('fence: a ring is laid', !!fence); await sleep(1500);
  s = await walk(-14, -68, 'into the fenced ring'); check('fence: nobody comes in', !s.there, `${s.end}`); await walk(-14, -61, 'before it');
  const fo = set(fence, 172, [[4000, 1500]]); check('fence: an opening is made', fo.ok !== false, fo.code); await sleep(1500);
  s = await walk(-14, -68, 'in by its opening'); check('fence: in by its opening', s.there && by(s.seen, [-14, -64]), `${s.end}`);
  s = await walk(-14, -61, 'out again'); check('fence: and out', s.there && by(s.seen, [-14, -64]), `${s.end}`);
  const g2 = say('god', 'place', 'eden:garden_gate', '--in', ground(), '--at', '-14,-64'); console.log('place a gate in the opening', show(g2)); console.log('open it', show(say('soul', 'act', `open:${idOf(g2)}`, '--wait'))); s = await walk(-14, -68, 'in by the open gate'); console.log(`INFO  through an open garden gate: ${s.there}, ends ${s.end}`); console.log('undo', show(say('god', 'undo'))); if (s.there) await walk(-14, -61, 'out');
  const small = set(fence, 172, [[4000, 500]]); check('fence: an opening nobody fits through is refused by name', small.ok === false && small.code === 'border.opening', show(small));
  const wall = place('eden:garden_wall', [[-20, -58], [-8, -58]], '--width', '1'); check('wall: laid', wall.ok !== false, wall.code); await sleep(1500);
  s = await walk(-14, -55, 'to the other side of the wall'); check('wall: round it', s.there && round(s.seen, [-20, -58], [-8, -58]), near(s.seen, [-20, -58], [-8, -58]).toFixed(2));
  await down(w);
} catch (e) { check('the walk', false, String(e?.stack ?? e).slice(0, 600)); }
rmSync('/dev/shm/l2-line', { recursive: true, force: true });
console.log(wrong ? `${wrong} WRONG` : 'all of it right'); process.exit(wrong ? 1 : 0);
