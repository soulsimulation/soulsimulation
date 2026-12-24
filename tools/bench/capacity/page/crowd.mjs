#!/usr/bin/env node
// #8116: a minute of a world's page with a crowd, from the moment its loading card lifts (page.mjs waits and measures
// the steady state only; the world, the walkers and the page are its own). Per arm, for the first 10 s, to 20, to 40 and
// to 60 s after the card: frame times, how long the page's own frame callback ran, how many Souls stand as plain figures,
// and how much processor time the page's process and the browser's graphics process used. One arm of each speed more is
// profiled: the first 20 s, a steady 10 s, and a 4 s trace. `away` looks from the same place with the crowd behind it.
//   node tools/bench/capacity/page/crowd.mjs --souls 200 [--plan desktop:free,laptop:free,...] [--out <dir>] [--browser-cpus 24-31]
// A plan's arm is <desktop|laptop>:<free|away>[:profile|nogap|turns|plain|light]. Needs what page.mjs needs. Loopback only, never a live world.
import { execFileSync, spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { serialize } from 'node:v8';
import { mkdirSync, openSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { availableParallelism, loadavg } from 'node:os';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { parseArgs } from 'node:util';
import { startOldPage } from '../../../playtest/arena/new-engine/old-page.mjs';
import { browsersPath, launchArgs, resolvePlaywright } from '../../../playtest/lib/platform.mjs';
import { cbor, idText } from '../viewers/v2-stats.mjs';
import { costs, quantile } from './page-stats.mjs';

const ROOT = resolve(import.meta.dirname, '../../../..');
const { values: o } = parseArgs({ options: { souls: { type: 'string', default: '200' }, plan: { type: 'string', default: 'desktop:free,laptop:free,desktop:free,laptop:free,desktop:away,desktop:free:profile,laptop:free:profile' },
  seconds: { type: 'string', default: '60' }, radius: { type: 'string', default: '30' }, out: { type: 'string' }, 'browser-cpus': { type: 'string' }, hour: { type: 'string', default: '12:00' }, 'gather-sec': { type: 'string', default: '120' }, 'allow-software': { type: 'boolean', default: false } } });
const SECONDS = Number(o.seconds), VIEWPORT = { viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 };
const TIER = { desktop: { slow: 1 }, laptop: { slow: 2 } }, CAMERA = { free: 'eye=0,16,36&at=0,0,0', away: 'eye=0,16,36&at=0,0,120' };
const PLAN = o.plan.split(',').map((x) => { const [tier, camera, profile] = x.split(':'); if (!TIER[tier] || !CAMERA[camera] || (profile && !['profile', 'nogap', 'turns', 'plain', 'light'].includes(profile))) throw new Error(`--plan: ${x}`); return { tier, camera, profile: profile === 'profile', what: profile === 'profile' ? undefined : profile }; });
const OUT = resolve(o.out ?? join(ROOT, '.local/bench/page', new Date().toISOString().replace(/[:.]/g, '-')));
mkdirSync(OUT, { recursive: true });
const sleep = (ms) => new Promise((r) => setTimeout(r, Math.max(0, ms))), log = (s) => console.error(`[page ${new Date().toISOString().slice(11, 19)}] ${s}`);
// the engine's programs and the stream's reader: V2_BIN and V2_REPLICA_PKG, else this machine's shared build of this engine
if (!process.env.V2_BIN || !process.env.V2_REPLICA_PKG) { const b = JSON.parse(execFileSync(process.execPath, [join(ROOT, 'v2/tools/dev/engine-build.mjs'), '--checkout', ROOT], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'] })); process.env.V2_BIN ??= b.bin; process.env.V2_REPLICA_PKG ??= b.pkg; }
const REPLICA_PKG = resolve(process.env.V2_REPLICA_PKG);
const wire = await import(pathToFileURL(join(REPLICA_PKG, 'replica.js')).href);
wire.initSync({ module: readFileSync(join(REPLICA_PKG, 'replica_bg.wasm')) });

// ------------------------------------------------------------------ the Souls
/** The things that stand on the open ground now, from the world's own stream: [{id, pos: [x, y, z] mm}]. */
async function thingsOf({ world, page }) {
  const route = Object.values(JSON.parse(readFileSync(join(world.dir, 'routes.json'), 'utf8')).worlds)[0], base = new URL(route.stream, page);
  const file = async (f) => { const r = await fetch(new URL(f, base)); if (!r.ok) throw new Error(`${f}: ${r.status}`); return new Uint8Array(await r.arrayBuffer()); };
  let p = null;
  for (let i = 0; i < 240 && !(p?.generation && (p.newest ?? -1) >= 0); i++) { p = await file('pointer').then((b) => JSON.parse(wire.readPointer(b)), () => null); if (!(p?.newest >= 0)) await sleep(500); }
  if (!(p?.newest >= 0)) throw new Error(`the stream at ${base} has no first part`);
  const player = wire.StreamPlayer.fromBaseline(await file(`../../../headers/${p.header}`), await file(`g/${p.generation}/baseline`));
  for (let n = 0; n <= p.newest; n++) player.playDeferred(await file(`g/${p.generation}/${n}`));
  // a thing of the import keeps its old id (its field 1): where it stands is in the facts the world was seeded from
  const where = new Map(JSON.parse(readFileSync(join(world.dir, 'genesis.facts.json'), 'utf8')).things.filter((t) => t.parent === null).map((t) => [t.id, t.world]));
  const out = cbor(player.snapshot()).flatMap((n) => { const origin = n.get(6)?.get?.(1), at = origin instanceof Uint8Array ? where.get(Buffer.from(origin).toString('utf8')) : undefined; return at ? [{ id: idText(n.get(1)), pos: at }] : []; });
  player.free();
  return out;
}
/** The seeded Souls' grants, given back to the gateway: the directory of a local world writes the file with its own only. */
function admit(world) {
  const file = join(world.dir, 'world/tokens'), own = readFileSync(file, 'utf8').trim(), seeded = readFileSync(join(world.dir, 'world/souls.tokens'), 'utf8').trim().split('\n');
  writeFileSync(file, [own, ...seeded.map((t) => `${t.slice(0, t.lastIndexOf('.'))} ${createHash('sha256').update(t).digest('hex')}`)].filter(Boolean).join('\n') + '\n');
}
/** Every seeded Soul signed in and walking among `targets`: a new walk 0 to 4 s after the last one ended, or after 90 s. */
function walkers(world, targets) {
  const meta = JSON.parse(readFileSync(join(world.dir, 'world/world.json'), 'utf8')), scope = Buffer.from(meta.souls_scope, 'hex');
  const tokens = readFileSync(join(world.dir, 'world/souls.tokens'), 'utf8').trim().split('\n'), counts = { signedIn: 0, sent: 0, refused: 0, ended: 0, as: {}, arrived: 0, closed: 0 };
  const stops = tokens.map((token) => {
    const counter = BigInt(/^soul-[0-9a-f]+-(\d+)\./.exec(token)[1]);
    let ws = null, seq = 0n, timer = null, step = 'hello', on = true, arrived = false, signed = false;
    const again = (ms) => { clearTimeout(timer); timer = setTimeout(walk, ms); };
    const walk = () => { if (!on) return; ws.send(wire.wireIntent(scope, counter, 'world:walk', ++seq, new Uint8Array(), BigInt(Number.MAX_SAFE_INTEGER), targets[Math.floor(Math.random() * targets.length)])); counts.sent++; again(90_000); };
    const open = () => {
      ws = new WebSocket(world.gateway); ws.binaryType = 'arraybuffer'; step = 'hello';
      ws.onopen = () => ws.send(wire.wireHello());
      ws.onmessage = (m) => {
        if (step === 'hello') { ws.send(wire.wireSignIn(token, new Uint8Array(), undefined)); step = 'outcome'; return; }
        if (typeof m.data === 'string' || !m.data.byteLength) return; // a keep-alive
        const f = wire.wireFrame(new Uint8Array(m.data)).split(' ');
        if (f[0] === 'outcome' && step === 'outcome') { step = 'on'; if (!signed) { signed = true; counts.signedIn++; } again(Math.random() * 4000); return; }
        if (f[0] !== 'answer' || f[1] !== String(seq)) return;
        const k = f[3] === '2' ? `refused ${f[4]}` : `${f[3]} ${f[4]}`; counts.as[k] = (counts.as[k] ?? 0) + 1;
        // 3: under way; 1: its receipt, the walk done; 4: ended otherwise
        if (f[3] === '2') counts.refused++; else if (f[3] === '1') { counts.ended++; if (!arrived) { arrived = true; counts.arrived++; } } else if (f[3] !== '4') return;
        again(Math.random() * 4000);
      };
      // a client whose connection ends comes back (the gateway turns part of a burst of new connections away)
      ws.onclose = () => { clearTimeout(timer); if (on) { counts.closed++; timer = setTimeout(open, 1000 + Math.random() * 3000); } };
    };
    open();
    return () => { on = false; clearTimeout(timer); ws.close(); };
  });
  return { counts, stop: () => stops.forEach((f) => f()) };
}

// ------------------------------------------------------------------ the page
// Before the app loads: frame timestamps, draws and triangles a frame, long tasks, and when a stream part arrives.
const INIT = `(() => {
  const P = window.__pageBench = { frames: [], perFrame: [], long: [], parts: [], ran: [], bodies: [], skinned: 0, shades: 0, calls: [], took: {}, kept: [], keep: false, gap: true, turns: false, same: false, light: false, bones: 0, copies: 0, on: true, draws: 0, tris: 0, moved: null, plain: [], followed: null, near: null, group: null, looked: 0 };
  try { new PerformanceObserver((l) => { for (const e of l.getEntries()) P.long.push([e.startTime, e.duration]); }).observe({ type: 'longtask', buffered: true }); } catch {}
  const first = new Map();
  const tick = (t) => { if (P.on) { P.frames.push(t); if (P.draws) P.perFrame.push([t, P.draws, P.tris]); } P.draws = 0; P.tris = 0;
    if (P.moved === null) for (const r of window.__soulsEntity?.residents?.() ?? []) { const a = first.get(r.id); if (!a) first.set(r.id, r.p); else if (Math.hypot(r.p[0] - a[0], r.p[2] - a[2]) > 0.25) { P.moved = t; break; } }
    if (P.on) crowd(t);
    if (t - P.looked > 200) { P.looked = t; stands(performance.now()); }
    raf(tick); };
  // the bodies of the last picture: how many there are, stand in the camera's view, had a bone moved, and their draws (the picture's own and the shadows')
  const seen = new WeakMap(), hooked = new WeakSet(); let humans = null, hookedAt = 0;
  // what-if \`light\`: three.js finds nothing to draw under a body's bones (they carry only bones), so it need not walk them in each picture; and the plain
  // records a picture reads are copied by plain code, not by the browser's structuredClone
  const only = (o) => o.isBone && o.children.every(only), done = new WeakSet();
  const unwalked = (g) => { for (const h of g.children) if (!done.has(h)) { let tops = []; h.traverse((o) => { if (o.isBone && !o.parent.isBone) tops.push(o); }); if (!tops.length) continue; done.add(h); for (const b of tops) if (only(b)) { b.visible = false; b.traverse(() => P.bones++); } } };
  if (P.light) { const whole = window.structuredClone.bind(window), copy = (v) => { if (v === null || typeof v !== 'object') return v; if (Array.isArray(v)) return v.map(copy); const q = Object.getPrototypeOf(v); if (q !== Object.prototype && q !== null) return whole(v); const o = {}; for (const k in v) o[k] = copy(v[k]); return o; };
    window.structuredClone = (v, o) => { P.copies++; return o ? whole(v, o) : copy(v); }; }
  const crowd = (t) => {
    const w = window.__soulsEntity; if (!w?.scene || !w.camera) return;
    if (!humans?.parent) { if (t - hookedAt < 500) return; hookedAt = t; humans = w.scene.getObjectByName('engine humans') ?? null; if (!humans) return; }
    if (t - hookedAt > 500) { hookedAt = t; if (P.light) unwalked(humans); for (const h of humans.children) if (!hooked.has(h) || t < 0) h.traverse((o) => { if (!o.isSkinnedMesh || hooked.has(o)) return; hooked.add(o); hooked.add(h); const a = o.onBeforeRender, b = o.onBeforeShadow; o.onBeforeRender = function (...x) { P.skinned++; return a.apply(this, x); }; o.onBeforeShadow = function (...x) { P.shades++; return b.apply(this, x); }; }); }
    const m = w.camera.matrixWorldInverse.elements, q = w.camera.projectionMatrix.elements; let view = 0, moved = 0;
    for (const h of humans.children) {
      const x = h.position.x, y = h.position.y + 0.9, z = h.position.z, ex = m[0] * x + m[4] * y + m[8] * z + m[12], ey = m[1] * x + m[5] * y + m[9] * z + m[13], ez = m[2] * x + m[6] * y + m[10] * z + m[14];
      if (-ez > 0 && Math.abs(q[0] * ex) <= -ez + 1.3 * q[0] && Math.abs(q[5] * ey) <= -ez + 1.3 * q[5]) view++;
      let k = seen.get(h); if (!k) { const bones = []; h.traverse((o) => { if (o.isBone && bones.length < 24) bones.push(o); }); if (!bones.length) continue; seen.set(h, k = { bones, was: 0 }); }
      let now = 0; for (const b of k.bones) now += b.quaternion.x * 3.1 + b.quaternion.y * 5.3 + b.quaternion.z * 7.7; if (now !== k.was) { moved++; k.was = now; }
    }
    P.bodies.push([t, humans.children.length, view, moved, P.skinned, P.shades]); P.skinned = 0; P.shades = 0;
  };
  // a body not built yet stands as a plain capsule named after it: how many there are, and when the followed Soul has none
  const stands = (now) => {
    const w = window.__soulsEntity, plain = (g) => g.isGroup && g.children.length > 0 && g.children[0].geometry?.type === 'CapsuleGeometry' && !!g.children[0].name;
    P.group ??= w?.scene?.children.find(plain) ?? null;
    const n = P.group?.children.length ?? 0, last = P.plain.at(-1);
    if (last ? last[1] !== n : n > 0) P.plain.push([now, n]);
    const eye = w?.camera?.position;   // the last moment one stood within 15 m of the camera
    if (eye && P.group?.children.some((c) => Math.hypot(c.position.x - eye.x, c.position.y - eye.y, c.position.z - eye.z) < 15)) P.near = now;
    const id = location.hash.startsWith('#soul/') ? decodeURIComponent(location.hash.slice(6)) : null;
    if (id && P.followed === null && performance.getEntriesByName('sim:card-done').length) { const r = w?.residents?.().find((x) => x.id === id); if (r && !P.group?.children.some((c) => c.name === r.body)) P.followed = now; }
  };
  const raf = window.requestAnimationFrame.bind(window);
  window.requestAnimationFrame = (f) => raf((t) => { const a = performance.now(); try { f(t); } finally { const ms = performance.now() - a, last = P.ran.at(-1); if (last && last[0] === t) last[1] += ms; else P.ran.push([t, ms]); if (P.after && ms > 5) P.after(ms); } });
  raf(function own(t) { tick(t); });
  // Three what-ifs, in the bench alone (the page's code is not changed): \`nogap\`, the 30 ms the page waits after a slow picture (frame-pacing.ts) left out;
  // \`turns\`, that and the steps in which a new look is prepared (people.ts yieldTemplate) let in, once the card has lifted, only after a picture and for at most 0.7 of the time the picture took; and \`plain\` (below, where the worker's messages come in): every Soul in one of two plain looks, none of its own.
  if (!P.gap) { const later = window.setTimeout.bind(window); window.setTimeout = (f, ms, ...a) => { if (ms === 30 && typeof f === 'function' && String(f).includes('requestAnimationFrame')) { f(); return 0; } return later(f, ms, ...a); }; }
  if (P.turns) {
    const C = window.MessageChannel, wait = [], own = new C(); let until = 0, open = false, last = 0, lifted = false;
    window.MessageChannel = class extends C { constructor() { super(); const port = this.port2, post = port.postMessage.bind(port); port.postMessage = (d, ...r) => { if (d === 0 && (lifted ||= performance.getEntriesByName('sim:card-done').length > 0)) wait.push(() => post(0)); else post(d, ...r); }; } };
    const next = () => { if (wait.length && performance.now() < until) { wait.shift()(); own.port2.postMessage(1); } else open = false; };
    own.port1.onmessage = next;
    P.after = (ms) => { last = performance.now(); until = last + Math.max(8, 0.7 * ms); if (!open) { open = true; own.port2.postMessage(1); } };
    setInterval(() => { if (performance.now() - last > 250) P.after(0); }, 100);
  }
  const W = window.Worker; window.Worker = class extends W { constructor(...a) { super(...a); this.addEventListener('message', (e) => { const t = e.data?.t; if (P.same && (t === 'part' || t === 'snapshot')) for (const n of (e.data.p ?? e.data.s).nodes) if (!n.body && String(n.kind).startsWith('souls:body')) n.look = Number(n.id.split('.').pop()) % 2 ? '{"preset":"casual"}' : '{"preset":"woman"}'; if (t === 'part') P.parts.push(performance.now()); if (P.keep && (t === 'part' || t === 'snapshot') && P.kept.length < 160) P.kept.push(e.data); }); } };
  const p = WebGL2RenderingContext.prototype, wrap = (o, name, f) => { const orig = o[name]; if (orig) o[name] = function (...a) { f(a); return orig.apply(this, a); }; };
  const draw = (mode, count, n) => { P.draws++; if (mode === 4) P.tris += (count / 3) * n; };
  wrap(p, 'drawElements', (a) => draw(a[0], a[1], 1)); wrap(p, 'drawArrays', (a) => draw(a[0], a[2], 1)); wrap(p, 'drawRangeElements', (a) => draw(a[0], a[3], 1));
  wrap(p, 'drawElementsInstanced', (a) => draw(a[0], a[1], a[4])); wrap(p, 'drawArraysInstanced', (a) => draw(a[0], a[2], a[3]));
  // calls that can make the browser wait for the graphics process: how often, how long, and each one over 2 ms (or any that reads pixels back) with its moment and bytes
  const timed = (o, name, bytes, always) => { const orig = o[name]; if (orig) o[name] = function (...a) { const t = performance.now(); try { return orig.apply(this, a); } finally { const ms = performance.now() - t, k = P.took[name] ??= { n: 0, ms: 0, most: 0 }; k.n++; k.ms += ms; if (ms > k.most) k.most = ms; if ((ms > 2 || always) && P.calls.length < 20000) P.calls.push([t, name, ms, bytes ? bytes(a) : 0]); } }; };
  timed(p, 'readPixels', (a) => a[2] * a[3] * 4, true); timed(p, 'getBufferSubData', (a) => a[2]?.byteLength ?? 0, true); timed(HTMLCanvasElement.prototype, 'toDataURL', null, true);
  for (const n of ['clientWaitSync', 'getSyncParameter', 'getProgramParameter', 'getShaderParameter', 'getProgramInfoLog', 'getActiveUniform', 'getError', 'finish', 'flush', 'linkProgram', 'compileShader', 'texImage2D', 'texSubImage2D', 'texImage3D', 'texSubImage3D', 'texStorage2D', 'compressedTexImage2D', 'compressedTexSubImage2D', 'generateMipmap', 'bufferData', 'bufferSubData', 'checkFramebufferStatus']) timed(p, n);
  const ext = p.getExtension; p.getExtension = function (n) { const e = ext.call(this, n); if (e && n === 'WEBGL_multi_draw' && !e.__bench) { e.__bench = true; wrap(e, 'multiDrawElementsWEBGL', (a) => { for (let i = 0; i < a[6]; i++) draw(a[0], a[1][a[2] + i], 1); }); } return e; };
})();`;

/** The built page's functions by their source names, where the build has source maps (`vite build --sourcemap`). */
function sourceNames() {
  let maps; try { maps = new Map(readdirSync(join(ROOT, 'apps/web/dist/assets')).filter((f) => f.endsWith('.js.map')).map((f) => [f.slice(0, -4), f])); } catch { return undefined; }
  if (!maps.size) return undefined;
  const read = new Map();
  return async (profile) => {
    const { SourceMap } = await import('node:module'), names = new Map();
    for (const n of profile.nodes) {
      const f = n.callFrame, file = (f.url || '').split('/').pop().replace(/[?#].*$/, ''), key = `${file}:${f.lineNumber}:${f.columnNumber}:${f.functionName}`;
      if (names.has(key) || !maps.has(file)) continue;
      if (!read.has(file)) read.set(file, new SourceMap(JSON.parse(readFileSync(join(ROOT, 'apps/web/dist/assets', maps.get(file)), 'utf8'))));
      const e = read.get(file).findEntry(f.lineNumber, f.columnNumber);
      if (e?.originalSource) names.set(key, { fn: `${e.name ?? f.functionName ?? ''}:${e.originalLine + 1}`, file: e.originalSource.split('/').slice(-2).join('/') });
    }
    return (f) => names.get(`${(f.url || '').split('/').pop().replace(/[?#].*$/, '')}:${f.lineNumber}:${f.columnNumber}:${f.functionName}`) ?? { fn: f.functionName || '(anonymous)', file: (f.url || '').split('/').pop().replace(/[?#].*$/, '') };
  };
}
const naming = sourceNames();

const WINDOWS = [[0, 10], [10, 20], [20, 40], [40, 60], [60, 70]];
/** The page's process and the browser's graphics process: processor seconds used so far, by type. */
const used = async (sys) => { const { processInfo } = await sys.send('SystemInfo.getProcessInfo'), by = {}; for (const p of processInfo) by[p.type] = (by[p.type] ?? 0) + p.cpuTime; return by; };
/** A 4 s trace: how long each thread of the page's and of the graphics process was busy, and with what, longest first. */
function traced(events) {
  const thread = new Map(), proc = new Map(), busy = new Map(), what = new Map();
  for (const e of events) { if (e.name === 'thread_name') thread.set(`${e.pid}/${e.tid}`, e.args.name); if (e.name === 'process_name') proc.set(e.pid, e.args.name); }
  const by = new Map(); let from = Infinity, to = -Infinity;
  for (const e of events) if (e.ph === 'X' && e.dur > 0) { const k = `${e.pid}/${e.tid}`; if (!by.has(k)) by.set(k, []); by.get(k).push(e); from = Math.min(from, e.ts); to = Math.max(to, e.ts + e.dur); }
  for (const [k, list] of by) {
    const name = `${proc.get(+k.split('/')[0]) ?? '?'} / ${thread.get(k) ?? '?'}`; list.sort((a, b) => a.ts - b.ts || b.dur - a.dur);
    let end = -Infinity, sum = 0; for (const e of list) { const a = Math.max(end, e.ts), b = e.ts + e.dur; if (b > a) { sum += b - a; end = b; } }
    busy.set(name, (busy.get(name) ?? 0) + sum);
    const w = what.get(name) ?? what.set(name, new Map()).get(name); for (const e of list) w.set(e.name, (w.get(e.name) ?? 0) + e.dur);
  }
  const ms = (x) => Math.round(x / 1000);
  return { ms: ms(to - from), threads: [...busy].sort((a, b) => b[1] - a[1]).slice(0, 10).map(([name, t]) => ({ name, busyMs: ms(t), most: [...what.get(name)].sort((a, b) => b[1] - a[1]).slice(0, 8).map(([n, x]) => `${n} ${ms(x)}`) })) };
}
/** Where the main thread's time went, each sample counted once, by what called it. */
function split(profile, name) {
  const nodes = new Map(profile.nodes.map((x) => [x.id, x])), up = new Map(), kind = new Map(), ms = {};
  for (const x of profile.nodes) for (const c of x.children ?? []) up.set(c, x.id);
  const of = (id) => {
    if (kind.has(id)) return kind.get(id);
    const own = nodes.get(id).callFrame.functionName; if (['(idle)', '(program)', '(garbage collector)'].includes(own)) return own;
    const st = []; for (let at = id; at != null; at = up.get(at)) { const f = name(nodes.get(at).callFrame); st.push(`${f.fn} ${f.file}`); }
    const has = (re) => st.some((x) => re.test(x));
    const k = has(/^render:\d+ engine-view\/humans/) ? 'posing the bodies' : has(/^setFrame:\d+ engine-view\/humans/) ? 'setting the bodies (and building new ones)' : has(/engine-view\/(take-replay|humans)/) && has(/^(show|setTake):/) ? 'reading the recording at this moment' :
      has(/three\.module\.js/) && has(/^render/) ? (has(/engine-view|hadow/i) && has(/^renderObject|^render:/) && has(/WebGLShadowMap|hadow/i) ? 'drawing: shadows' : has(/^projectObject/) ? 'drawing: what is in view, bones' : 'drawing: the calls') : has(/rendering\//) ? 'the look and its passes' : has(/v2-engine\/(early-stream|bridge|take|recorded|creator|world-|kept)/) ? 'the stream and the page\u2019s copy of it' : has(/v2-engine\//) ? 'other work of the page\u2019s copy' :
      has(/WorldEntityLayer|WorldDistanceDetail|MotionInstancer|WorldMeshLod/) ? 'the world\u2019s things' : has(/^animate/) ? 'the rest of the picture\u2019s script' : has(/react/i) ? 'the panels (React)' : 'other script';
    kind.set(id, k); return k;
  };
  profile.samples.forEach((id, i) => { if (nodes.has(id)) { const k = of(id); ms[k] = (ms[k] ?? 0) + (profile.timeDeltas[i] ?? 0) / 1000; } });
  return Object.fromEntries(Object.entries(ms).sort((a, b) => b[1] - a[1]).map(([k, v]) => [k, Math.round(v)]));
}
async function arm(browser, url, { tier, camera, profile, what }, file) {
  const ctx = await browser.newContext({ ...VIEWPORT, locale: 'en-US' });
  try {
    await ctx.addInitScript(INIT.replace('keep: false', `keep: ${profile && camera === 'free'}`).replace('gap: true', `gap: ${!['nogap', 'turns'].includes(what)}`).replace('same: false', `same: ${what === 'plain'}`).replace('light: false', `light: ${what === 'light'}`).replace('turns: false', `turns: ${what === 'turns'}`));
    const page = await ctx.newPage(), cdp = await ctx.newCDPSession(page), sys = await browser.newBrowserCDPSession(), errors = [];
    page.on('pageerror', (e) => errors.push(String(e?.message ?? e).slice(0, 200)));
    if (TIER[tier].slow > 1) await cdp.send('Emulation.setCPUThrottlingRate', { rate: TIER[tier].slow });
    await page.goto(url, { waitUntil: 'domcontentloaded', timeout: 180_000 });
    await page.waitForFunction(() => performance.getEntriesByName('sim:card-done').length > 0, null, { timeout: 150_000, polling: 50 });
    const card = await page.evaluate(() => performance.getEntriesByName('sim:card-done')[0].startTime), late = await page.evaluate(() => performance.now()) - card, began = Date.now() - late;
    const until = (s) => sleep(began + s * 1000 - Date.now()), profiles = {};
    const profiled = async (name, to) => { await cdp.send('Profiler.enable'); await cdp.send('Profiler.setSamplingInterval', { interval: 1000 }); await cdp.send('Profiler.start'); await until(to); const p = (await cdp.send('Profiler.stop')).profile; writeFileSync(`${file}-${name}.cpuprofile`, JSON.stringify(p)); const names = naming ? await naming(p) : (f) => ({ fn: f.functionName, file: (f.url || '').split('/').pop() }); profiles[name] = { from: +((Date.now() - began) / 1000).toFixed(1), split: split(p, names), ...costs(p, { top: 60, name: names }) }; };
    const cpu = [[(Date.now() - began) / 1000, await used(sys)]], at = async (s) => { await until(s); cpu.push([(Date.now() - began) / 1000, await used(sys)]); };
    if (profile) {
      await profiled('first20', 20); cpu.push([(Date.now() - began) / 1000, await used(sys)]);
      await until(40); cpu.push([(Date.now() - began) / 1000, await used(sys)]);
      await until(60); cpu.push([(Date.now() - began) / 1000, await used(sys)]);
      await profiled('steady', 70); cpu.push([(Date.now() - began) / 1000, await used(sys)]);
      await browser.startTracing(page, { path: `${file}-trace.json`, screenshots: false, categories: ['toplevel', 'gpu', 'viz', 'cc', 'devtools.timeline', 'disabled-by-default-gpu.service'] });
      await sleep(4000); const trace = JSON.parse((await browser.stopTracing()).toString('utf8')); profiles.trace = traced(trace.traceEvents ?? trace);
    } else { for (const s of [10, 20, 40, 60]) if (s <= SECONDS) await at(s); }
    const d = await page.evaluate(() => {
      const P = window.__pageBench, w = window.__soulsEntity, s = w?.stats?.() ?? {}, all = w?.residents?.() ?? []; P.on = false;
      const cam = w?.camera, V = cam?.position?.constructor, inView = V ? all.filter((r) => { const v = new V(r.p[0], r.p[1] + 1, r.p[2]).project(cam); return Math.abs(v.x) <= 1 && Math.abs(v.y) <= 1 && v.z < 1; }).length : null;
      return { bones: P.bones, copies: P.copies, frames: P.frames, ran: P.ran, perFrame: P.perFrame, bodies: P.bodies, parts: P.parts, long: P.long, plain: P.plain, calls: P.calls, took: P.took, heapMb: performance.memory ? performance.memory.usedJSHeapSize / 1048576 : null, geometries: s.geometries ?? null, textures: s.textures ?? null, souls: all.length, inView,
        marks: performance.getEntriesByType('mark').filter((m) => m.name.startsWith('sim:')).map((m) => [m.name.slice(4), +(m.startTime / 1000).toFixed(1)]) };
    });
    await page.screenshot({ path: `${file}.png` }).catch(() => {});
    const r1 = (x) => (x == null ? null : +x.toFixed(1)), standing = (s) => d.plain.filter(([t]) => t <= card + s * 1000).at(-1)?.[1] ?? 0;
    const windows = WINDOWS.filter(([, b]) => b <= (profile ? 70 : SECONDS)).map(([a, b]) => {
      const from = card + a * 1000, to = card + b * 1000, inside = (t) => t >= from && t < to, iv = d.frames.slice(1).map((t, i) => [t, t - d.frames[i]]).filter(([t]) => inside(t)).map(([, x]) => x);
      const shown = d.ran.filter(([t, x]) => inside(t) && x > 3).map(([t]) => t), between = shown.slice(1).map((t, i) => t - shown[i]), ran = d.ran.filter(([t]) => inside(t)).map(([, x]) => x), draws = d.perFrame.filter(([t]) => inside(t)), crowd = d.bodies.filter(([t]) => inside(t)), mid = (k) => quantile(crowd.map((x) => x[k]), 0.5), long = d.long.filter(([t]) => inside(t)).map(([, x]) => x), sum = (l) => l.reduce((x, y) => x + y, 0);
      const c0 = cpu.filter(([t]) => t <= a + 1).at(-1), c1 = cpu.find(([t]) => t >= b - 1), share = (k) => (c0 && c1 && c1[0] - c0[0] > 5 ? r1(100 * ((c1[1][k] ?? 0) - (c0[1][k] ?? 0)) / (c1[0] - c0[0])) : null);
      return { from: a, to: b, pictures: shown.length, perSecond: r1(shown.length / (b - a)), betweenP50: r1(quantile(between, 0.5)), betweenP95: r1(quantile(between, 0.95)), betweenWorst: r1(Math.max(0, ...between)), pictures50: between.filter((x) => x > 50).length, frames: iv.length, p50: r1(quantile(iv, 0.5)), p95: r1(quantile(iv, 0.95)), worst: r1(Math.max(0, ...iv)), over50: iv.filter((x) => x > 50).length, over100: iv.filter((x) => x > 100).length, callbackP50: r1(quantile(ran, 0.5)), callbackP95: r1(quantile(ran, 0.95)), callbackShare: r1(100 * sum(ran) / (to - from)),
        longMsPerS: r1(sum(long) / (b - a)), draws: quantile(draws.map((x) => x[1]), 0.5), trisK: r1((quantile(draws.map((x) => x[2]), 0.5) ?? 0) / 1000), pageProcess: share('renderer'), graphicsProcess: share('GPU'), pillarsAtEnd: standing(b), bodies: mid(1), bodiesInView: mid(2), bodiesMoved: mid(3), bodyDraws: mid(4), bodyShadowDraws: mid(5) };
    });
    if (profile && camera === 'free') {
      // the parts the page had, as they came: for the benchmark in Node (watched.mjs --parts)
      const n = await page.evaluate(() => window.__pageBench.kept.length), kept = [];
      for (let i = 0; i < n; i++) kept.push(JSON.parse(await page.evaluate((k) => JSON.stringify(window.__pageBench.kept[k], (key, v) => (v instanceof Uint8Array ? { $u8: btoa(Array.from(v, (x) => String.fromCharCode(x)).join('')) } : typeof v === 'bigint' ? { $big: String(v) } : v)), i), (key, v) => (v && typeof v === 'object' && '$u8' in v ? new Uint8Array(Buffer.from(v.$u8, 'base64')) : v && typeof v === 'object' && '$big' in v ? BigInt(v.$big) : v)));
      writeFileSync(`${file}-parts.v8`, serialize(kept));
    }
    writeFileSync(`${file}-raw.json`, JSON.stringify({ card, frames: d.frames, ran: d.ran, long: d.long, plain: d.plain, parts: d.parts, calls: d.calls, took: d.took }));
    // every wait for pixels to come back, by size (a Soul's portrait is 96 x 96 = 36,864 bytes), and what else held the page
    const back = {}; for (const [t, name, ms, bytes] of d.calls) if (['readPixels', 'getBufferSubData', 'toDataURL'].includes(name)) { const k = `${name} ${bytes} ${t < card ? 'before' : 'after'} the card`, x = back[k] ??= { n: 0, ms: 0, most: 0 }; x.n++; x.ms = +(x.ms + ms).toFixed(1); x.most = +Math.max(x.most, ms).toFixed(1); }
    const held = {}; for (const [t, name, ms] of d.calls) if (t >= card && ms > 2) { const x = held[name] ??= { n: 0, ms: 0, most: 0 }; x.n++; x.ms = +(x.ms + ms).toFixed(1); x.most = +Math.max(x.most, ms).toFixed(1); }
    return { back, held, ...(d.bones ? { bonesUnwalked: d.bones, copies: d.copies } : {}), card: r1(card / 1000), profilerLateMs: Math.round(late), pillarsMost: Math.max(0, ...d.plain.map(([, n]) => n)), pillarsGoneAfterCard: !d.plain.length ? 0 : d.plain.at(-1)[1] ? null : r1(Math.max(0, d.plain.at(-1)[0] - card) / 1000), souls: d.souls, inView: d.inView, heapMb: r1(d.heapMb), geometries: d.geometries, textures: d.textures, marks: d.marks, windows, cpu, profiles, errors: errors.slice(0, 5) };
  } finally { await ctx.close().catch(() => {}); }
}

/** What else uses the graphics card just before an arm, percent; null where nothing says. */
function cardUse() {
  try { return Number(execFileSync('nvidia-smi', ['--query-gpu=utilization.gpu', '--format=csv,noheader,nounits', '-i', (process.env.CUDA_VISIBLE_DEVICES || '0').split(',')[0]], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim()); } catch { return null; }
}
/** The browser's processes kept to their own cores (children it starts later inherit them). */
function pin(browserPid, cpus) {
  const kids = (pid) => { let out = ''; try { out = execFileSync('ps', ['-o', 'pid=', '--ppid', String(pid)], { encoding: 'utf8' }); } catch { /* none */ } return out.trim().split(/\s+/).filter(Boolean).flatMap((k) => [k, ...kids(k)]); };
  for (const pid of [String(browserPid), ...kids(browserPid)]) execFileSync('taskset', ['-a', '-c', '-p', cpus, pid], { stdio: 'ignore' });
}

// ------------------------------------------------------------------ the run
const res = { schema: 'crowd-bench/1', args: o, cores: availableParallelism(), renderer: null, rows: [], worlds: [] };
const save = () => {
  writeFileSync(join(OUT, 'results.json'), JSON.stringify(res, null, 1));
  const L = [`Renderer: ${res.renderer}. ${res.cores} logical processors.`, '', '| Souls | arm | s after the card | pictures a second | between two pictures p50 / p95 / worst, ms | frame p50 / p95 / worst, ms | over 50 / over 100 ms | frame callback p50 / p95, ms | callback, % | long tasks, ms a s | page process, % | graphics process, % | draws | triangles, k | pillars at the end | bodies: there / in view / posed | body draws: picture / shadow |', '|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|'];
  for (const r of res.rows) if (r.error) L.push(`| ${r.souls} | ${r.arm} | ${r.error} |`); else for (const w of r.windows) L.push(`| ${r.souls} | ${r.arm} | ${w.from} to ${w.to} | ${w.perSecond} | ${w.betweenP50} / ${w.betweenP95} / ${w.betweenWorst} | ${w.p50} / ${w.p95} / ${w.worst} | ${w.over50} / ${w.over100} of ${w.frames} | ${w.callbackP50} / ${w.callbackP95} | ${w.callbackShare} | ${w.longMsPerS} | ${w.pageProcess ?? '-'} | ${w.graphicsProcess ?? '-'} | ${w.draws} | ${w.trisK} | ${w.pillarsAtEnd} | ${w.bodies} / ${w.bodiesInView} / ${w.bodiesMoved} | ${w.bodyDraws} / ${w.bodyShadowDraws} |`);
  for (const r of res.rows.filter((x) => !x.error)) L.push('', `${r.arm}: card ${r.card} s; pillars most ${r.pillarsMost}, last gone ${r.pillarsGoneAfterCard ?? 'not by the end'} s after it; ${r.inView} in view of ${r.souls}; heap ${r.heapMb} MB; ${r.geometries} geometries, ${r.textures} textures; load ${r.load}, card in use ${r.gpu} %; errors ${JSON.stringify(r.errors)}`, '', `Pixels read back: ${JSON.stringify(r.back)}. Graphics calls over 2 ms after the card: ${JSON.stringify(r.held)}`);
  for (const r of res.rows.filter((x) => x.profiles)) for (const [k, p] of Object.entries(r.profiles)) L.push('', `**${r.souls} Souls, ${r.arm}, ${k}**`, '', k === 'trace' ? p.threads.map((t) => `${t.name}: busy ${t.busyMs} of ${p.ms} ms; ${t.most.join('; ')}`).join('\n\n') : `${((n) => `ms a picture (${n} pictures): ${Object.entries(p.split).map(([k, v]) => `${k} ${(v / n).toFixed(1)}`).join('; ')}`)(Math.max(1, r.windows.filter((w) => (k === 'steady' ? w.from === 60 : w.to <= 20)).reduce((a, w) => a + w.pictures, 0)))}\n\nbusy ${Math.round(100 * p.busy)} %. By file: ${p.files.slice(0, 14).map((x) => `${x.what} ${(100 * x.share).toFixed(1)} %`).join('; ')}\n\nSelf: ${p.self.slice(0, 25).map((x) => `${x.what} ${(100 * x.share).toFixed(1)} %`).join('; ')}\n\nWith what it calls: ${p.inclusive.slice(0, 45).map((x) => `${x.what} ${(100 * x.share).toFixed(1)} %`).join('; ')}`);
  writeFileSync(join(OUT, 'REPORT.md'), L.join('\n') + '\n');
};
const { chromium } = resolvePlaywright({ serverRoot: ROOT }) ?? {};
if (!chromium) throw new Error('no Playwright: pnpm install');
browsersPath();
const gl = launchArgs({}), server = await chromium.launchServer({ headless: true, args: [...gl.args, '--enable-precise-memory-info'] }), browser = await chromium.connect(server.wsEndpoint());
let page = null, walk = null;
const end = async () => { walk?.stop(); await page?.stop().catch(() => {}); page = walk = null; };
process.on('uncaughtException', async (e) => { console.error(e); await end(); await server.close().catch(() => {}); process.exit(1); }); // never a world left running
for (const s of ['SIGINT', 'SIGTERM']) process.once(s, async () => { await end(); await server.close(); process.exit(143); });
try {
  if (o['browser-cpus']) pin(server.process().pid, o['browser-cpus']);
  const p = await browser.newPage();
  res.renderer = await p.evaluate(() => { const g = document.createElement('canvas').getContext('webgl2'), x = g?.getExtension('WEBGL_debug_renderer_info'); return g ? String(g.getParameter(x ? x.UNMASKED_RENDERER_WEBGL : g.RENDERER)) : 'none'; });
  await p.close();
  log(`renderer ${res.renderer}`);
  if (!o['allow-software'] && /none|swiftshader|llvmpipe|software/i.test(res.renderer)) throw new Error('a software renderer: its times are no result (--allow-software to try the bench itself)');
  // the card's own use, a line a second, for as long as this runs
  const smi = spawn('nvidia-smi', ['--query-gpu=timestamp,utilization.gpu,clocks.sm', '--format=csv,noheader,nounits', '-i', (process.env.CUDA_VISIBLE_DEVICES || '0').split(',')[0], '-l', '1'], { stdio: ['ignore', openSync(join(OUT, 'card.csv'), 'w'), 'ignore'] });
  smi.on('error', () => {}); process.on('exit', () => smi.kill());
  const souls = Number(o.souls);
  process.env.V2_SEED_SOULS = String(souls);
  page = await startOldPage({ template: 'worlds/templates/eden-2026.json', dir: join(OUT, `w${souls}`), pkg: REPLICA_PKG, bin: resolve(process.env.V2_BIN), log, timeoutMs: 600_000 });
  const near = (await thingsOf(page)).filter((n) => Math.hypot(n.pos[0], n.pos[2]) <= Number(o.radius) * 1000).map((n) => n.id);
  if (near.length < 2) throw new Error('nothing near the Souls to walk to');
  admit(page.world);
  await sleep(5000); // the gateway looks at the file every 2 s
  walk = walkers(page.world, near);
  for (const from = Date.now(); walk.counts.arrived < 0.95 * souls && Date.now() - from < Number(o['gather-sec']) * 1000;) await sleep(2000);
  await sleep(5000);
  log(`walks: ${JSON.stringify(walk.counts)}`);
  if (walk.counts.signedIn < souls) throw new Error(`${walk.counts.signedIn} of ${souls} Souls signed in`);
  let n = 0;
  for (const p of PLAN) {
    const name = `${++n}-${p.tier}-${p.camera}${p.profile ? '-profile' : p.what ? `-${p.what}` : ''}`, load = +loadavg()[0].toFixed(1), gpu = cardUse(), started = new Date().toISOString();
    let row; try { row = await arm(browser, `${page.page}?hour=${o.hour}&${CAMERA[p.camera]}`, p, join(OUT, name)); } catch (e) { row = { error: String(e?.message ?? e).split('\n')[0].slice(0, 400) }; }
    res.rows.push({ souls, arm: name, load, gpu, started, ...row }); save();
    log(`${name}: ${row.error ?? row.windows.map((w) => `${w.from}-${w.to} s p50 ${w.p50} p95 ${w.p95} callback ${w.callbackP50}, pillars ${w.pillarsAtEnd}`).join('; ')}`);
  }
  res.worlds.push({ souls, walks: { ...walk.counts } }); save();
  smi.kill();
  await end();
} finally { await end(); await browser.close().catch(() => {}); await server.close().catch(() => {}); }
log(`done: ${join(OUT, 'REPORT.md')}`);
process.exit(0);
