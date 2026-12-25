// The release's walk (tools/world-launcher/deploy/ship/walk.mjs) over a local world whose model files come and go. Fake minds, a local test world.
//   node walknew.mjs <out folder> <work folder>
import { execFileSync, spawn } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, renameSync, statSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { startOldPage } from '../playtest/arena/new-engine/old-page.mjs';
import { keepNodes, namesOf } from '../world-launcher/deploy/ship/walk.mjs';
const out = resolve(process.argv[2]), work = resolve(process.argv[3]), SHIP = resolve('tools/world-launcher/deploy/ship');
const t0 = Date.now(), sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const say = (...a) => console.log('      ' + ((Date.now() - t0) / 1000).toFixed(1).padStart(6), ...a);
const facts = { visits: [] }, save = () => writeFileSync(join(out, 'walknew.json'), JSON.stringify(facts, null, 1));
const SRC = resolve(process.env.SOUL_CLIENT_SRC), GOD = join(SRC, 'creator/souls-god.mjs'), PKG = process.env.V2_REPLICA_PKG;
const { boxesGlb } = await import(pathToFileURL(join(SRC, '../test/boxes-glb.mjs')).href);
const home = join(work, 'home/.souls');
const env = { PATH: process.env.PATH, HOME: join(work, 'home'), SOULS_HOME: home, SOULS_REPLICA_PKG: PKG, BRAIN_MODE: 'fake', TMPDIR: process.env.TMPDIR };
const lastJson = (t) => { for (const l of String(t).trim().split('\n').reverse()) { try { return JSON.parse(l); } catch { /* not JSON */ } } return null; };
function node(args, { timeoutMs = 120_000, onText } = {}) {
  return new Promise((ok) => {
    const start = Date.now(), p = spawn(process.execPath, args, { env, cwd: work, stdio: ['ignore', 'pipe', 'pipe'] });
    let o = '', e = ''; const t = setTimeout(() => p.kill('SIGKILL'), timeoutMs);
    p.stdout.on('data', (d) => { o += d; onText?.(o); }); p.stderr.on('data', (d) => { e += d; });
    p.on('close', (code) => { clearTimeout(t); ok({ code, ms: Date.now() - start, out: o, err: e, answer: lastJson(o) }); });
  });
}
const god = async (...w) => { const r = await node([GOD, ...w.map(String)]); r.ok = r.code === 0 && r.answer?.ok !== false; if (!r.ok) say('god', w.join(' ').slice(0, 80), 'NOT OK', (r.out + r.err).trim().slice(0, 300)); return r; };


let world = null, code = 0;
async function down() { await node([GOD, 'quit'], { timeoutMs: 10_000 }).catch(() => {}); const w = world; world = null; if (w) await Promise.race([w.stop().catch((e) => say('stop', String(e))), sleep(30_000)]); }
for (const s of ['SIGTERM', 'SIGINT', 'SIGHUP']) process.on(s, async () => { await down(); process.exit(143); });
setTimeout(async () => { say('its time is over: ended'); facts.failed = 'time'; save(); await down(); process.exit(3); }, Number(process.env.MINUTES ?? 45) * 60_000).unref();

async function pairHome() {
  const grant = `creator-${JSON.parse(readFileSync(join(world.world.dir, 'world/world.json'), 'utf8')).creator}`; let approved = false;
  const paired = await node([join(SRC, 'pair/pair.mjs'), '--directory', world.world.directory, '--world', world.slug, '--gateway', world.world.gateway, '--device', 'gap', '--label', 'gap', '--creator', grant], { onText: async (o) => {
    const asked = o.split('\n').map((l) => { try { return JSON.parse(l); } catch { return null; } }).find((j) => j?.step === 'approve');
    if (!asked || approved) return; approved = true;
    const r = await fetch(new URL('/v1/pair/approve', world.world.directory), { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ code: asked.code, confirm: true, test_person: 'Ada' }) });
    if (r.status !== 200) say('approval', r.status, (await r.text()).slice(0, 200));
  } });
  if (paired.code !== 0) throw new Error(`pairing: ${paired.out.slice(-400)} ${paired.err.slice(-300)}`);
}
const must = async (...w) => { const r = await god(...w); if (!r.ok) throw new Error(`god ${w.join(' ').slice(0, 80)}: ${r.out.slice(-300)} ${r.err.slice(-200)}`); return r.answer; };
/** A model's file taken out of the world's folder, as it is once a file is removed: the world itself removes one only an hour after the last edit that names it. */
const takeAway = (hash) => { const disk = under(join(world.world.dir, 'world/uploads')).filter((f) => f.includes(hash) && statSync(f).isFile()); disk.forEach((f, n) => renameSync(f, join(work, `${hash}-${n}`))); return disk.length; };
const under = (dir) => readdirSync(dir, { recursive: true }).map((f) => join(dir, String(f)));
/** The newest base the world's public stream opens from: which it is, how many parts stand after it, and which of the files it names. */
function base(files) {
  const all = under(join(world.world.dir, 'world/views')).filter((f) => /\/g\/[0-9a-f]{64}\/baseline$/.test(f)).map((f) => ({ f, at: statSync(f).mtimeMs })).sort((a, b) => b.at - a.at);
  if (!all.length) return null;
  const dir = all[0].f.replace(/\/baseline$/, ''), bytes = readFileSync(all[0].f);
  return { id: dir.split('/').pop().slice(0, 10), bases: all.length, bytes: bytes.length, parts: readdirSync(dir).filter((n) => /^\d+$/.test(n)).length, names: files.map((h) => bytes.includes(h.slice(4))) };
}
/** One run of the release's walk and of its check, as the release calls them. */
async function visit(name, { look, phone, late = 0, dpr = '1' }) {
  const dir = join(out, name), seen = join(out, `${name}.seen`); writeFileSync(seen, '');
  const e = { ...process.env, SHIP_PLAYWRIGHT_FROM: process.env.WALK_SHIM, WALK_CHECKOUT: resolve('.'), WALK_SEEN: seen, WALK_LATE_MS: String(late), WALK_LOOK: look, DPRS: dpr, ...(phone ? { PHONE: '1' } : {}) }; if (!phone) delete e.PHONE;
  const run = (args) => new Promise((ok) => { const p = spawn(process.execPath, args, { env: e, stdio: ['ignore', 'pipe', 'pipe'] }); let o = ''; const t = setTimeout(() => p.kill('SIGKILL'), 420_000); for (const s of [p.stdout, p.stderr]) s.on('data', (d) => { o += d; }); p.on('close', (c) => { clearTimeout(t); ok({ c, o }); }); });
  const t = Date.now(), w = await run([join(SHIP, 'walk.mjs'), dir, world.page]);
  const walk = existsSync(join(dir, 'walk.json')) ? JSON.parse(readFileSync(join(dir, 'walk.json'), 'utf8')) : [], c = await run([join(SHIP, 'checks.mjs'), 'walks', '1', join(dir, 'walk.json')]);
  const answers = readFileSync(seen, 'utf8').trim().split('\n').filter(Boolean).map((l) => JSON.parse(l)), own = answers.filter((a) => /uploads/.test(a.file ?? '')).map((a) => [a.at, a.status, a.file.split('/').pop().slice(4, 14)]);
  const r = { name, look, phone: !!phone, late, tookS: Math.round((Date.now() - t) / 1000), walkExit: w.c, exit: c.c, arrivalMs: walk[0]?.arrivalMs ?? null, errors: walk[0]?.errors ?? null, retired: walk[0]?.retired ?? null, ownFiles: own, held: answers.filter((a) => a.held !== undefined).length, said: c.o.split('\n').filter((l) => /^(PROBLEM|NOTE|PASS|FAIL)/.test(l)) };
  facts.visits.push(r); save(); say(JSON.stringify(r)); if (w.c) say(w.o.slice(-900)); return r;
}
/** The finished page asked directly, as the walk asks it. */
async function ask(look, files) {
  process.env.WALK_CHECKOUT = resolve('.'); process.env.WALK_SEEN = join(out, 'ask.seen'); process.env.WALK_LOOK = look;
  const { createRequire } = await import('node:module'), { chromium } = createRequire(join(process.env.WALK_SHIM, 'package.json'))('@playwright/test');
  const b = await chromium.launch({ channel: 'chromium', headless: true });
  try {
    const p = await (await b.newContext({ viewport: { width: 1280, height: 800 } })).newPage(); await p.addInitScript(keepNodes); await p.goto(world.page, { waitUntil: 'domcontentloaded' });
    await p.waitForSelector('.world-viewport canvas', { timeout: 120_000 }); await p.waitForFunction(() => !document.querySelector('.viewer-arrival-stage'), null, { timeout: 180_000 }); await sleep(4000);
    const has = await p.evaluate(() => ({ address: location.search, snapshots: globalThis.__walkNodes?.snapshots, nodes: globalThis.__walkNodes?.nodes.size, things: globalThis.__soulsEntity?.layer?.model?.entities?.size, resolvedDef: typeof globalThis.__soulsEntity?.layer?.model?.resolvedDef, looks: globalThis.__simConfig?.v2Appearance?.url ?? null, look: globalThis.__simConfig?.worldId ?? null }));
    const r = { look, has, names: await p.evaluate(namesOf, files) }; (facts.asked ??= []).push(r); save(); say('asked directly', JSON.stringify(r)); await p.screenshot({ path: join(out, `ask-${look || 'plain'}.png`) }); return r;
  } finally { await b.close(); }
}
const LATE = Number(process.env.LATE_MS ?? 25_000), WAYS = [['plain-desktop', { look: '' }], ['plain-phone', { look: '', phone: true }], ['next-desktop', { look: 'next' }], ['next-phone', { look: 'next', phone: true }]];
try {
  mkdirSync(join(work, 'world'), { recursive: true }); mkdirSync(home, { recursive: true });
  world = await startOldPage({ template: resolve('worlds/templates/hello-hamlet.json'), dir: join(work, 'world'), pkg: PKG, bin: process.env.V2_BIN, timeoutMs: 580_000, log: (l) => { if (/fail|error|refus/i.test(l)) say('world:', String(l).slice(0, 200)); } });
  say('world stands'); await pairHome();
  const map = await must('map'), [x, z] = map.arrives ?? [0, 0]; say('map', JSON.stringify(map).slice(0, 300));
  const ground = (await must('describe')).nodes.find((n) => /:ground$/.test(String(n.kind).split('@')[0])).id;
  const put = async (name, boxes, spots) => {
    const file = join(work, `${name}.glb`); writeFileSync(file, boxesGlb(boxes)); let last;
    for (const at of spots) { last = await god('adopt', file, '--name', `trial:${name}`, '--place', '--at', at.join(',')); if (last.ok) break; if (last.answer?.defined?.ok) { for (const more of spots.slice(1)) { const p = await god('place', `trial:${name}`, '--in', ground, '--at', `${more[0]},0,${more[1]}`); if (p.ok) return { hash: last.answer.hash, kind: last.answer.defined.names?.['1'], thing: Object.values(p.answer.names)[0] }; } } }
    if (!last.ok) throw new Error(`${name} not placed: ${last.out.slice(-400)}`);
    return { hash: last.answer.hash, kind: last.answer.defined.names?.['1'], thing: Object.values(last.answer.placed.names)[0] };
  };
  const ring = (a) => [[a, 6], [a, -6], [6, a], [-6, a], [a, 14], [a, -14], [14, a], [-14, a]].map(([dx, dz]) => [+(x + dx).toFixed(1), +(z + dz).toFixed(1)]);
  const A = await put('pillar', [[-1, 0, -1, 1, 3, 1], [-0.5, 3, -0.5, 0.5, 4, 0.5]], ring(5)), B = await put('arch', [[-2, 0, -0.5, -1, 3, 0.5], [1, 0, -0.5, 2, 3, 0.5], [-2, 3, -0.5, 2, 4, 0.5]], ring(-9));
  const files = [A.hash, B.hash]; facts.files = files; say('two kinds of its own', JSON.stringify([A, B]));
  // changes until a base is cut that has both kinds (its parts are few here: SOULS_STREAM_GENERATION_PARTS)
  let k = base(files); const first = k?.id;
  for (let n = 0; n < 60 && !(k && k.id !== first && k.names.every(Boolean) && k.parts <= 3); n++) { await must('move', B.thing, '--by', n % 2 ? '-0.2,0' : '0.2,0'); await sleep(900); k = base(files); }
  facts.base = k; say('the base', JSON.stringify(k)); if (!k?.names.every(Boolean)) throw new Error('no base with both kinds');
  // c. an ordinary world: both files there, both named
  for (const look of ['', 'next']) await ask(look, [`1220${'a'.repeat(64)}`, ...files]);
  for (const [n, o] of WAYS.slice(2)) await visit(`c-${n}`, o);
  // a. the first kind is retired with its thing, and its file taken away: the base still has them
  await must('batch', JSON.stringify([{ op: 'remove', node: A.thing }, { op: 'remove', node: A.kind }])); say('files taken from the folder', takeAway(A.hash)); await sleep(2500);
  const there = async (h) => (await fetch(`${world.page}v2/uploads/${h}`)).status; facts.after = { base: base(files), files: [await there(A.hash), await there(B.hash)] }; say('retired', JSON.stringify(facts.after));
  if (facts.after.base.id !== k.id || facts.after.files[0] !== 404) throw new Error('the base moved, or the file is still there');
  for (const [n, o] of WAYS) await visit(`a-${n}`, { ...o, late: LATE });
  // b. the second kind stands, and its file is gone from the world's folder
  say('files taken from the folder', takeAway(B.hash));
  facts.gone = [await there(A.hash), await there(B.hash)]; say('answers now', JSON.stringify(facts.gone));
  for (const [n, o] of WAYS) await visit(`b-${n}`, { ...o, late: LATE });
  const short = (B0) => B0.hash.slice(4), of = (c) => facts.visits.filter((v) => v.name.startsWith(`${c}-`));
  facts.verdict = {
    c: of('c').map((v) => v.exit === 0 && !v.said.some((l) => l.startsWith('NOTE') && /404/.test(l)) && v.ownFiles.filter((f) => f[1] === 200).length === 2),
    a: of('a').map((v) => v.exit === 0 && v.retired?.length === 1 && v.retired[0].includes(short(A))),
    b: of('b').map((v) => v.exit === 1 && v.errors.some((l) => l.includes(short(B)) && /still named by/.test(l)) && !v.errors.some((l) => l.includes(short(A)))),
  }; say('verdict', JSON.stringify(facts.verdict)); if (!Object.values(facts.verdict).flat().every(Boolean)) code = 1;
} catch (e) { say('FAILED', String(e.stack ?? e).slice(0, 1500)); facts.failed = String(e).slice(0, 500); code = 1; }
finally { save(); try { copyFileSync(join(world.world.dir, 'logs/worldd.log'), join(out, 'worldd.log')); copyFileSync(join(world.world.dir, 'logs/gatewayd.log'), join(out, 'gatewayd.log')); } catch (e) { say('copy', String(e)); } await down(); say('all down'); }
process.exit(code);
