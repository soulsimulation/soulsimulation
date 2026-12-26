// One command lays a bridge along a bend over a stream (#11069 with #11070): node bendwalk.mjs <repo> <new folder>
// with V2_BIN and V2_REPLICA_PKG naming the programs. With OLD_BIN it then starts the same folder with those programs.
import { spawn, spawnSync } from 'node:child_process';
import { join } from 'node:path';
import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
const [R, D] = process.argv.slice(2), PORT = process.env.PORT ?? '7810';
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let wrong = 0; const check = (what, ok, more = '') => { console.log(`${ok ? 'OK   ' : 'WRONG'} ${what} ${more}`); if (!ok) wrong++; };
rmSync(D, { recursive: true, force: true }); mkdirSync(join(D, '..'), { recursive: true });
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


const BEND = [[-9, -80], [0, -77], [9, -81]], STREAM = [[0, -100], [0, -60]], near = (p) => Math.abs(p[0]) < 2 && ((p[2] < -70 && p[2] > -88) || (Math.abs(p[2]) < 1.5 && p[1] > 0.3)); // on a straight bridge a body's place is told in the bridge's own frame
const start = async (env, template) => { const w = await up(['--copy', template, '--dir', D, '--port', PORT, '--client', process.env.CLIENT], env); for (const t = Date.now(); !say('soul', 'status').connected && Date.now() - t < 60_000; await sleep(1000)); say('soul', 'act', 'life:join', '--wait'); const st = say('soul', 'status'); body = st.body ?? st.body_id; console.log('body', body, 'at', at()); return w; };
const fresh = () => rmSync(D, { recursive: true, force: true });
const undo = () => { const v = say('god', 'undo'); console.log('undo', show(v)); return v; };
let w;
try {
  console.log('---- the new engine, a stream and a bend');
  fresh(); w = await start({}, 'pond-village');
  const river = place('eden:river', STREAM, '--width', '4'); check('new: the stream is dug', river.ok !== false && !river.stderr, river.code ?? ''); await sleep(2000);
  const b = place('eden:bridge', BEND, '--width', '2'), id = idOf(b); check('new: one command lays the bridge along the bend', b.ok === true && !!id, b.code ?? ''); await sleep(1500);
  check('new: the answer says how it is walked', /a Soul walks its [\d.]+ m/.test(b.walked?.[0]?.say ?? ''), JSON.stringify(b.walked));
  await walk(-11, -81, 'before it');
  for (const [x, z, way] of [[11, -82, 'over it'], [-11, -81, 'and back']]) { const s = await walk(x, z, way), ys = high(s.seen, near); check(`new: ${way}`, s.there && ys.length > 1 && Math.min(...ys) > 0.1, ys.length ? range(ys) : 'never over the stream'); }
  const no = place('eden:bridge', [[-9, -92], [0, -89], [9, -93]], '--width', '2', '--height', '2'); check('new: a height along a bend is refused by name', no.code === 'bridge.height', no.detail);
  const one = undo(); check('new: one undo takes it back', one.undone === true || one.ok === true); await sleep(1500);
  const s = await walk(11, -82, 'without it'); check('new: and nobody crosses there', s.seen.filter(near).length === 0, s.v.phase);
  const straight = place('eden:bridge', [[-9, -80], [9, -80]], '--width', '2'); check('new: a straight one as before', straight.ok === true, straight.code ?? ''); await sleep(1500);
  const o = await walk(-11, -81, 'over the straight one'); console.log('trail', JSON.stringify(o.seen)); const oys = high(o.seen, near); check('new: walked', o.there && oys.length > 1 && Math.min(...oys) > 0.1, oys.length ? range(oys) : 'never over the stream');
  await down(w);
  console.log('---- 0.200, the same command');
  fresh(); w = await start({ V2_BIN: process.env.OLD_BIN, V2_REPLICA_PKG: process.env.OLD_PKG, R: process.env.OLD_R }, 'pond-village');
  place('eden:river', STREAM, '--width', '4'); await sleep(2000);
  const old = place('eden:bridge', BEND, '--width', '2'); check('0.200: the bend is refused with its sentence', old.code === 'bridge.bent' && /a bridge is straight here/.test(old.detail ?? ''), JSON.stringify(old).slice(0, 300));
  const st = place('eden:bridge', [[-9, -80], [9, -80]], '--width', '2'); check('0.200: a straight one is laid', st.ok === true, st.code ?? ''); await down(w);
  console.log('---- a world from empty');
  fresh(); w = await start({}, 'empty');
  const e = place('eden:bridge', [[6, 6], [12, 9], [18, 6]], '--width', '2'); check('empty: laid', e.ok === true, `${e.code ?? ''} ${e.says ?? ''}`); const u1 = undo(), u2 = undo();
  check('empty: it was one bridge, one undo', (u1.undone === true || u1.ok === true) && !(u2.undone === true), show(u2)); await down(w);
} catch (e) { check('the walk', false, String(e?.stack ?? e).slice(0, 600)); try { await down(w); } catch {} }
fresh(); console.log(wrong ? `${wrong} WRONG` : 'all of it right'); process.exit(wrong ? 1 : 0);
