// When a page of a quiet and of a busy world gets its first picture, and what is in it. Fake minds, a local test world.
//   node first.mjs <out folder> <work folder>
import { execFileSync, spawn } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, renameSync, statSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { startOldPage } from '../playtest/arena/new-engine/old-page.mjs';
import { resolvePlaywright } from '../playtest/lib/platform.mjs';
const out = resolve(process.argv[2]), work = resolve(process.argv[3]);
const t0 = Date.now(), sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const say = (...a) => console.log('      ' + ((Date.now() - t0) / 1000).toFixed(1).padStart(6), ...a);
const facts = { opens: [] }, save = () => writeFileSync(join(out, 'first.json'), JSON.stringify(facts, null, 1));
const SRC = resolve(process.env.SOUL_CLIENT_SRC), GOD = join(SRC, 'creator/souls-god.mjs'), PKG = process.env.V2_REPLICA_PKG;
const { boxesGlb } = await import(pathToFileURL(join(SRC, '../test/boxes-glb.mjs')).href);
const home = join(work, 'home/.souls');
const env = { PATH: process.env.PATH, HOME: join(work, 'home'), SOULS_HOME: home, SOULS_REPLICA_PKG: PKG, BRAIN_MODE: 'fake', TMPDIR: process.env.TMPDIR };
const { requestOf, godSeats } = await import(pathToFileURL(GOD).href), { call } = await import(pathToFileURL(join(SRC, 'daemon/client.mjs')).href);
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
/** A model's file taken out of the world's folder, as it is once a file is removed. */
const takeAway = (hash) => { const disk = under(join(world.world.dir, 'world/uploads')).filter((f) => f.includes(hash) && statSync(f).isFile()); disk.forEach((f, n) => renameSync(f, join(work, `${hash}-${n}`))); return disk.length; };
const under = (dir) => readdirSync(dir, { recursive: true }).map((f) => join(dir, String(f)));
/** The newest base the world's public stream opens from: which it is, how many parts stand after it, and which of the files it names. */
function base(files) {
  const all = under(join(world.world.dir, 'world/views')).filter((f) => /\/g\/[0-9a-f]{64}\/baseline$/.test(f)).map((f) => ({ f, at: statSync(f).mtimeMs })).sort((a, b) => b.at - a.at);
  if (!all.length) return null;
  const dir = all[0].f.replace(/\/baseline$/, ''), bytes = readFileSync(all[0].f);
  return { id: dir.split('/').pop().slice(0, 10), bases: all.length, bytes: bytes.length, parts: readdirSync(dir).filter((n) => /^\d+$/.test(n)).length, names: files.map((h) => bytes.includes(h.slice(4))) };
}
const median = (v) => { const s = [...v].sort((a, b) => a - b); return s.length ? s[Math.floor((s.length - 1) / 2)] : null; };
/** One opening on a slow line, recorded: all the page reads shares 10 Mbit/s, 80 ms away. `hold`: the parts since the baseline come
 *  only after so many ms. What is noted: when the first picture was handed over, when the loading screen begins to go, and at every
 *  moment whether it covers the view and what the world's layer holds. */
async function openOnce(b, name, { phone, hold = 0 }, files) {
  const c = await b.newContext(phone ? { viewport: { width: 390, height: 844 }, deviceScaleFactor: 1, isMobile: true, hasTouch: true } : { viewport: { width: 1280, height: 800 } }), p = await c.newPage(), gone = [], frames = [];
  await p.addInitScript(() => {
    const now = () => Math.round(performance.timeOrigin + performance.now()), W = globalThis.Worker, told = globalThis.__told = [], seen = globalThis.__seen = [];
    globalThis.Worker = new Proxy(W, { construct(t, a, n) { const w = Reflect.construct(t, a, n === globalThis.Worker ? t : n); w.addEventListener('message', (e) => { const m = e.data; if (!['snapshot', 'part', 'catching', 'error'].includes(m?.t) || told.length > 400) return; told.push([now(), m.t, m.t === 'snapshot' ? (m.s?.nodes ?? []).filter((x) => /^trial:/.test(x.kind)).map((x) => x.kind.split('@')[0]) : m.p?.number ?? m.message ?? null, m.t === 'snapshot' ? m.s?.nodes?.length : null]); }); return w; } });
    const look = () => {
      const card = document.querySelector('.viewer-arrival'), boot = document.querySelector('#boot-arrival'), l = globalThis.__soulsEntity?.layer;
      const covers = card ? card.dataset.dissolving !== 'true' : !!boot && getComputedStyle(boot).opacity === '1' && getComputedStyle(boot).visibility !== 'hidden';
      const x = [covers ? 'covered' : card || boot ? 'going' : 'open', l?.active === true, l?.building === true, l?.model?.entities?.size ?? 0, told.filter((m) => m[1] === 'snapshot').length], was = seen.at(-1);
      if (!was || was.slice(1).join() !== x.join()) seen.push([now(), ...x]);
    };
    setInterval(look, 25); const f = () => { look(); requestAnimationFrame(f); }; requestAnimationFrame(f);
  });
  let free = 0; const line = async (n) => { const t = Date.now(); free = Math.max(free, t) + n / 1250; await sleep(80 + free - t); };
  await c.route('**/*', async (r) => { try { const u = new URL(r.request().url()); if (hold && /\/g\/[0-9a-f]{64}\/\d+(\.text)?$/.test(u.pathname)) await sleep(hold); const x = await r.fetch(), body = await x.body(); await line(body.length); await r.fulfill({ response: x, body }); } catch { await r.abort().catch(() => {}); } });
  c.on('response', (r) => { if (r.status() === 404) gone.push(r.url().split('/').pop().slice(0, 24)); });
  const cdp = await c.newCDPSession(p); cdp.on('Page.screencastFrame', (f) => { frames.push([Math.round(f.metadata.timestamp * 1000), f.data]); cdp.send('Page.screencastFrameAck', { sessionId: f.sessionId }).catch(() => {}); });
  await cdp.send('Page.startScreencast', { format: 'jpeg', quality: 70, maxWidth: 640, maxHeight: 640, everyNthFrame: 1 });
  const t0 = Date.now(); let error = null;
  try { await p.goto(world.page, { waitUntil: 'commit', timeout: 60_000 }); await p.waitForSelector('.world-viewport canvas', { state: 'attached', timeout: 90_000 }); await p.waitForFunction(() => performance.getEntriesByName('sim:card-done').length && !document.querySelector('.viewer-arrival,#boot-arrival'), null, { timeout: 120_000 }); await sleep(Math.max(5000, hold ? hold - (Date.now() - t0) + 9000 : 0)); } catch (e) { error = String(e).slice(0, 160); }
  const got = await p.evaluate(() => ({ told: globalThis.__told, seen: globalThis.__seen, marks: performance.getEntriesByType('mark').filter((m) => m.name.startsWith('sim:')).map((m) => [Math.round(performance.timeOrigin + m.startTime), m.name.slice(4)]) })).catch(() => ({ told: [], seen: [], marks: [] }));
  await cdp.send('Page.stopScreencast').catch(() => {});
  const rel = (t) => t == null ? null : t - t0, first = got.told.find((m) => m[1] === 'snapshot'), going = got.seen.find((x) => x[1] !== 'covered' && x[0] - t0 > 300), mark = (n) => rel(got.marks.find((m) => m[1] === n)?.[0]);
  // the view is empty where the loading screen no longer covers it and no picture was handed over, or the layer holds nothing yet
  const empty = got.seen.filter((x) => x[1] !== 'covered' && !(x[2] && !x[3] && x[4] > 0 && x[5] > 0)).map((x) => [rel(x[0]), ...x.slice(1)]);
  const r = { name, phone: !!phone, hold, firstPictureAt: rel(first?.[0]), inFirst: first?.[2] ?? null, pictures: got.told.filter((m) => m[1] === 'snapshot').map((m) => [rel(m[0]), m[2], m[3]]), entityBuilt: mark('entity-built'), cardDone: mark('card-done'), screenGoesAt: rel(going?.[0]), thingsThen: going?.[4] ?? null, empty, asked404: files.filter((h) => gone.some((g) => h.startsWith(g))).length, frames: frames.length, seen: got.seen.map((x) => [rel(x[0]), ...x.slice(1)]).slice(0, 60), error };
  facts.opens.push(r); save(); say(JSON.stringify({ ...r, seen: undefined }));
  // the pictures: seconds before and after the loading screen begins to go
  const at = going?.[0] ?? t0, dir = join(out, name); mkdirSync(dir, { recursive: true }); frames.forEach(([t, d], n) => writeFileSync(join(dir, `${String(n).padStart(4, '0')}-${t - t0}.jpg`), Buffer.from(d, 'base64')));
  const picks = [-4, -2, -0.1, 0.4, 0.8, 1.3, 2.1, 4].map((s) => { const i = frames.findLastIndex(([t]) => t <= at + s * 1000); return i < 0 ? null : [s, frames[i]]; }).filter(Boolean);
  const sheet = await c.browser().newPage({ viewport: { width: phone ? 1240 : 1320, height: phone ? 760 : 520 } });
  await sheet.setContent(`<body style="margin:8px;font:14px sans-serif;background:#ddd"><b>${name}: ${hold ? 'the parts since the baseline come late' : 'a slow line'}; first picture handed over at ${(r.firstPictureAt / 1000).toFixed(1)} s, loading screen goes at ${(r.screenGoesAt / 1000).toFixed(1)} s</b><div style="display:grid;grid-template-columns:repeat(${phone ? 8 : 4},1fr);gap:6px;margin-top:6px">${picks.map(([s, [t, d]]) => `<div><img style="width:100%" src="data:image/jpeg;base64,${d}"><div>${((t - t0) / 1000).toFixed(1)} s (shown at ${s > 0 ? '+' : ''}${s} s)</div></div>`).join('')}</div>`);
  await sheet.screenshot({ path: join(out, `${name}.png`), fullPage: true }); await sheet.close(); await c.close(); return r;
}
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
  const who = godSeats(home)[0]; const files = [A.hash, B.hash]; facts.files = files; say('two kinds of its own', JSON.stringify([A, B]));
  // the world goes on changing twice a second, as one with people in it does
  let go = true, edits = 0; const churn = (async () => { const at = () => (edits % 2 ? '-0.2,0' : '0.2,0'); while (go) { const t = Date.now(); const r = await call(home, who, requestOf(['move', B.thing, '--by', at()]).req, { pkg: PKG, ms: 30_000 }); if (r?.ok !== false) edits++; await sleep(Math.max(0, 480 - (Date.now() - t))); } })();
  let k = base(files); const first = k?.id;
  for (const end = Date.now() + 400_000; Date.now() < end && !(k && k.id !== first && k.names.every(Boolean));) { await sleep(1000); k = base(files); }
  say('a base with both kinds', JSON.stringify(k), 'edits', edits); if (!k?.names.every(Boolean)) throw new Error('no base with both kinds');
  const b = await resolvePlaywright().chromium.launch({ headless: true, channel: 'chromium', args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'] });
  // a quiet world: soon after a base the first kind is retired with its thing and its file taken away; then nothing happens
  const was = k.id; let q = base(files); for (const end = Date.now() + 200_000; Date.now() < end && q.id === was && q.parts > 200;) { await sleep(400); q = base(files); }
  go = false; await churn;
  await must('batch', JSON.stringify([{ op: 'remove', node: A.thing }, { op: 'remove', node: A.kind }])); say('files taken from the folder', takeAway(A.hash)); await sleep(20_000);
  facts.quiet = base(files); say('quiet', JSON.stringify(facts.quiet)); if (!facts.quiet.names[0]) throw new Error('the base has not the retired kind');
  for (const [name, o] of [['phone', { phone: true }], ['computer', {}], ['phone-late', { phone: true, hold: 25_000 }], ['computer-late', { hold: 25_000 }], ['phone-2', { phone: true }], ['computer-2', {}]]) await openOnce(b, name, o, files);
  facts.verdict = facts.opens.map((o) => [o.name, !o.error && o.empty.length === 0]); say('verdict', JSON.stringify(facts.verdict));
  await b.close();
  save();
} catch (e) { say('FAILED', String(e.stack ?? e).slice(0, 1500)); facts.failed = String(e).slice(0, 500); code = 1; }
finally { save(); try { copyFileSync(join(world.world.dir, 'logs/worldd.log'), join(out, 'worldd.log')); copyFileSync(join(world.world.dir, 'logs/gatewayd.log'), join(out, 'gatewayd.log')); } catch (e) { say('copy', String(e)); } await down(); say('all down'); }
process.exit(code);
