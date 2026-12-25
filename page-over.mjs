// The page (apps/web, as soul.game serves it) opened once and left open, with Souls of two released clients in view, while
// its world, made and first served by the older program, goes to the new one, is turned into blocks, and back. Fake minds only.
// `own`: the served client carries the library built from this tree (as the next release's will); `released`: 0.6.37's as it is.
// node page-over.mjs small|large <checkout> <older worldd> <older checkout> <out> own|released
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { chmodSync, copyFileSync, cpSync, mkdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
const size = process.argv[2], lib = process.argv[7], [at, oldWorldd, oldAt, out] = process.argv.slice(3, 7).map((p) => resolve(p));
const from = (f) => import(pathToFileURL(join(at, f)).href), sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));
const { startOldPage } = await from('tools/playtest/arena/new-engine/old-page.mjs'), { served, readPin, fetchRelease, PIN } = await from('v2/client/pin.mjs');
const { resolvePlaywright, launchArgs } = await from('tools/playtest/lib/platform.mjs'), { worldArrived } = await from('tools/playtest/lib/arrival.mjs');
mkdirSync(out, { recursive: true });
const no = []; const ask = (what, yes, detail = '') => { console.log(`ASK ${yes ? 'yes' : 'NO '}  ${what}  ${JSON.stringify(detail)?.slice(0, 500)}`); if (!yes) no.push(what); };
async function until(f, secs) { const t = Date.now(); for (;;) { let v = null; try { v = await f(); } catch { /* not yet */ } if (v) return Date.now() - t; if (Date.now() - t > secs * 1000) return null; await sleep(300); } }

const pin = readPin(), rel = join(at, 'v2/target/release'), bin = join(out, 'bin'), pkg = process.env.V2_REPLICA_PKG;
const c37 = join(out, 'c37'), c35 = join(out, 'c35'), own = join(out, 'own');
console.log(`SEEN clients ${(await served({ out: c37 })).version} and ${(await served({ out: c35, pin: { ...pin, ...pin.supported.find((x) => x.version === '0.6.35') } })).version}`);
// The newer one with the library of this source, as the next release would have it.
cpSync(c37, own, { recursive: true });
const says = JSON.parse(readFileSync(join(own, 'soul-client.json'), 'utf8'));
for (const f of (says.files ?? says.soulClient?.files)) if (/^replica/.test(f.name)) { const b = readFileSync(join(pkg, f.name)); writeFileSync(join(own, f.name), b); f.bytes = b.length; f.sha256 = createHash('sha256').update(b).digest('hex'); }
writeFileSync(join(own, 'soul-client.json'), JSON.stringify(says));
// Packed as a release file and put in the pin's place, in this checkout only.
if (lib === 'own') {
  const raw = join(out, 'raw'), tar = join(out, 'own.tar'), had = await fetchRelease(pin); mkdirSync(raw);
  const run = (...a) => { const r = spawnSync('tar', a, { encoding: 'utf8' }); assert.equal(r.status, 0, r.stderr); };
  run('-xf', had, '-C', raw); const m = JSON.parse(readFileSync(join(raw, 'soul-client.json'), 'utf8'));
  for (const f of m.files) if (/^replica/.test(f.name)) { const b = readFileSync(join(pkg, f.name)); writeFileSync(join(raw, f.name), b); f.bytes = b.length; f.sha256 = createHash('sha256').update(b).digest('hex'); }
  writeFileSync(join(raw, 'soul-client.json'), JSON.stringify(m, null, 2)); run('-cf', tar, '-C', raw, 'soul-client.json', ...m.files.map((f) => f.name));
  const b = readFileSync(tar); writeFileSync(PIN, JSON.stringify({ ...pin, sha256: createHash('sha256').update(b).digest('hex'), bytes: b.length }, null, 2)); process.env.SOUL_RELEASE_FROM = tar;
  process.on('exit', () => writeFileSync(PIN, JSON.stringify(pin, null, 2) + '\n'));
}
mkdirSync(bin, { recursive: true });
for (const b of ['gatewayd', 'directoryd', 'testworld', 'assets-check', 'register-world']) copyFileSync(join(rel, b), join(bin, b));
const put = (file) => { copyFileSync(file, join(bin, 'next')); chmodSync(join(bin, 'next'), 0o755); renameSync(join(bin, 'next'), join(bin, 'worldd')); };
put(oldWorldd);

const facts = JSON.parse(readFileSync(join(oldAt, 'worlds/templates/pond-village/facts.json'), 'utf8'));
if (size === 'large') {
  // On more squares of 256 m than a stream's first file may hold: every tile near, every fourth far out.
  const t0 = facts.ground.tiles[0], has = new Set(facts.ground.tiles.map((t) => `${t.tx},${t.tz}`));
  for (let tz = -14; tz < 14; tz++) for (let tx = -14; tx < 14; tx++) {
    if (has.has(`${tx},${tz}`) || !(Math.max(Math.abs(tx), Math.abs(tz)) <= 9 || (tx % 2 === 0 && tz % 2 === 0))) continue;
    const h = Buffer.alloc(65 * 65 * 4);
    for (let j = 0; j <= 64; j++) for (let i = 0; i <= 64; i++) { const x = tx * 64 + i, z = tz * 64 + j, far = Math.min(60, Math.max(0, Math.max(Math.abs(x), Math.abs(z)) - 160)); h.writeInt32LE(Math.trunc((1450 + (((Math.trunc(x / 9) + Math.trunc(z / 7)) % 1400) + 1400) % 1400) * far / 60), (j * 65 + i) * 4); }
    facts.ground.tiles.push({ ...t0, tx, tz, heights: h.toString('base64') });
  }
}
writeFileSync(join(out, 'facts.json'), JSON.stringify(facts)); console.log(`SEEN ${size}: ${facts.ground.tiles.length} tiles`);

const alive = [];
function person(name, client) {
  const home = join(out, 'people', name); mkdirSync(home, { recursive: true });
  const env = { PATH: process.env.PATH, HOME: home, SOULS_HOME: join(home, '.souls'), BRAIN_MODE: 'fake' };
  const say = (...words) => {
    const r = spawnSync(process.execPath, [join(client, 'soul.mjs'), ...words], { cwd: home, env, encoding: 'utf8', timeout: 180_000, maxBuffer: 1 << 28 });
    for (const line of (r.stdout ?? '').trim().split('\n').reverse()) try { return JSON.parse(line); } catch { /* not its answer */ }
    return { ok: false, raw: `${r.stdout}${r.stderr}`.slice(-600) };
  };
  const approve = async (asked) => { assert.ok(asked.code, JSON.stringify(asked)); const yes = await fetch(new URL('/v1/pair/approve', stack.world.directory), { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ code: asked.code, confirm: true, test_person: 'Ada' }) }); assert.equal(yes.status, 200, await yes.text()); };
  alive.push(say);
  return { name, say, async soul() { await approve(say('pair', stack.page)); const s = say('start'); assert.ok(s.started, JSON.stringify(s)); const j = say('act', 'life:join', '--wait'); assert.equal(j.phase, 'done', JSON.stringify(j).slice(0, 400)); await until(() => (this.body = say('status').body), 60); return this; },
    async god() { await approve(say('god', 'pair', stack.page, '--creator', `creator-${readFileSync(join(stack.world.dir, 'creator'), 'utf8').trim()}`)); say('god', 'start'); assert.ok(await until(() => say('god', 'status').connected, 90) !== null, 'the creator connects'); return this; } };
}
const short = (a) => ({ ok: a.ok, phase: a.phase, code: a.code, error: a.error, reason: a.reason, raw: a.raw });

let stack, browser, stage = 'older';
try {
  stack = await startOldPage({ dir: join(out, 's'), facts: join(out, 'facts.json'), bin, pkg, log: (l) => console.log(`SEEN ${l}`), timeoutMs: 400_000 });
  let said = ''; stack.world.child.stdout.on('data', (d) => { said += d; });
  const folder = join(stack.world.dir, 'world'), restarts = () => (said.match(/restarted worldd/g) ?? []).length;
  const again = async (what) => { const n = restarts(); process.kill(stack.world.pid, 'SIGUSR1'); const ms = await until(() => restarts() > n, 180); ask(`${what}: the world serves again`, ms !== null, ms); };
  const step = () => { try { return JSON.parse(readFileSync(join(folder, 'tiles.step'), 'utf8')); } catch { return null; } };
  const turn = async (what, how) => {
    const r = spawnSync(join(bin, 'worldd'), ['tiles', '--dir', folder, how], { encoding: 'utf8' }); ask(`${what}: it is asked`, r.status === 0, r.stdout + r.stderr);
    await again(what); await until(() => ['turned', 'refused'].includes(step()?.state), 90); return step();
  };
  const a = await person('a', c37).soul(), b = await person('b', c35).soul(); await a.god();
  console.log(`SEEN bodies ${a.body} (0.6.37), ${b.body} (0.6.35)`);

  browser = await resolvePlaywright({ serverRoot: at }).chromium.launch({ headless: true, args: launchArgs({ gpu: 'swiftshader' }).args });
  const context = await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 });
  const errors = [], loads = [];
  const open = async () => {
    const p = await context.newPage(); p.setDefaultTimeout(240_000);
    p.on('pageerror', (e) => errors.push(`${stage}: ${String(e?.stack ?? e).slice(0, 400)}`));
    p.on('console', (m) => { if (m.type() === 'error' && !/Failed to load resource|WebSocket connection|net::ERR/.test(m.text())) errors.push(`${stage}: console: ${m.text().slice(0, 300)}`); });
    p.on('framenavigated', (f) => { if (f === p.mainFrame()) loads.push(stage); });
    await p.goto(stack.page, { waitUntil: 'domcontentloaded' }); await p.waitForFunction(worldArrived, null, { timeout: 240_000 });
    return p;
  };
  const page = await open();
  await page.evaluate(() => { window.__stays = 'the same page'; });
  const seen = (p) => p.evaluate(() => { const e = window.__soulsEntity; return e && { mark: window.__stays, souls: Object.fromEntries(e.residents().map((r) => [r.body, [...r.p]])), draws: e.stats().draws, entities: e.stats().entities }; });
  const height = (p, [x, z]) => p.evaluate(([x, z]) => window.__soulsEntity?.layer?.groundAt(x, z) ?? null, [x, z]);
  const far = [[-70, 60], [70, -70], [0, 0], [60, 40], ...(size === 'large' ? [[-500, 300], [560, 560]] : [])];
  const lie = async (p) => { const h = []; for (const q of far) h.push(await height(p, q)); return h; };
  const key = (s) => s.replace(/^v2_/, '').replace(/[^0-9a-z]/gi, '_'); const names = async () => page.evaluate(() => window.__soulsEntity?.residents().map((r) => ({ id: r.id, body: r.body, p: [...r.p] })) ?? null);
  await until(async () => (await names())?.length >= 2, 60); const all = await names(); console.log(`SEEN the page's Souls ${JSON.stringify(all)}`);
  const by = new Map([a, b].map((who) => [who, (all ?? []).find((x) => key(x.body) === key(who.body) || key(x.body).startsWith(`${key(who.body)}_`) || key(x.body).endsWith(`_${who.body.split('-').pop()}`) || key(x.id).includes(key(who.body)))?.body])); const drawn = (who) => by.get(who); let there = false, first = null; const raised = [];
  async function look(name) {
    stage = name;
    for (const who of [a, b]) {
      const back = await until(() => who.say('status').connected === true, 120); ask(`${name}: ${who.name}'s client is connected by itself`, back !== null, back);
      const before = (await seen(page))?.souls[drawn(who)] ?? null, to = there ? 'bank-bench' : '2,30';
      const w = to === 'bank-bench' && who === a ? who.say('act', to, '--wait') : who.say('walk', who === a ? to : (there ? '6,34' : '-4,34'), '--wait'); ask(`${name}: ${who.name} walks`, w.phase === 'done', short(w));
      const moved = await until(async () => { const now = (await seen(page))?.souls[drawn(who)]; return now && before && Math.hypot(now[0] - before[0], now[2] - before[2]) > 1; }, 45);
      ask(`${name}: the open page draws ${who.name} walk`, moved !== null, { before, now: (await seen(page))?.souls[drawn(who)], ms: moved });
    }
    there = !there;
    const s = await seen(page); ask(`${name}: it is the page opened first, never loaded again`, s?.mark === 'the same page' && s.draws > 0 && s.entities > 0, { mark: s?.mark, draws: s?.draws, entities: s?.entities, loads });
    const h = await lie(page); first ??= h; ask(`${name}: its ground lies as it lay`, JSON.stringify(h) === JSON.stringify(first) && h.every((x) => x !== null), h);
    for (const [q, to] of raised) { const now = await height(page, q); ask(`${name}: land raised before is there`, Math.abs(now - to) < 0.02, { q, now, to }); }
    const pill = await page.evaluate(() => document.body.innerText.slice(0, 1500)); ask(`${name}: the page does not say its stream is gone`, !/stream is not available|out of step/i.test(pill), pill.replace(/\s+/g, ' ').slice(0, 300)); await page.screenshot({ path: join(out, `${name.replace(/\W+/g, '-')}.png`), timeout: 180_000 }).catch((e) => console.log(`SEEN no picture: ${e.message.slice(0, 100)}`));
  }
  async function raise(name, who, x, must = true) {
    const q = [x, 80], was = await height(page, q), k = who.say('god', 'land', 'knoll', '--at', q.join(','), '--height', '1', '--radius', '6');
    if (!must) { console.log(`SEEN ${name}: ${JSON.stringify(short(k))}`); return; }
    ask(`${name}: a creator raises land`, k.ok === true, short(k)); if (!k.ok) return;
    const ms = await until(async () => (await height(page, q)) > was + 0.5, 90), now = await height(page, q); ask(`${name}: the open page draws it`, ms !== null, { was, now, ms }); if (ms !== null) raised.push([q, now]);
  }
  await look('older'); await raise('older', a, 20);
  put(join(rel, 'worldd')); await again('new program'); await look('new program'); await raise('new program', a, 40);
  const into = await turn('into blocks', '--into-blocks'); ask('into blocks: the world says so', into?.state === 'turned', into);
  await look('into blocks'); await raise('into blocks, by the released client', a, 60, false);
  const c = await person('c', own).god(); await raise('into blocks, by a client with this library', c, 60, lib === 'own');
  await again('into blocks, started again'); await look('into blocks, started again');
  stage = 'a page opened in blocks'; const second = await open(); console.log(`SEEN its ground came after ${await until(async () => (await lie(second)).every((x) => x !== null), 120)} ms`); await second.screenshot({ path: join(out, 'opened-in-blocks.png'), timeout: 180_000 }).catch(() => {}); const h2 = await lie(second); ask(`${stage}: the same ground`, JSON.stringify(h2) === JSON.stringify(first), h2);
  for (const [q, to] of raised) { const now = await height(second, q); ask(`${stage}: the raised land`, Math.abs(now - to) < 0.02, { q, now, to }); } if (lib === 'own') {
    const q = [100, 80], k = c.say('god', 'land', 'knoll', '--at', q.join(','), '--height', '1', '--radius', '6'); ask('both pages open: a creator raises land', k.ok === true, short(k));
    const [m1, m2] = await Promise.all([page, second].map((p) => until(async () => (await height(p, q)) > 0.5, 60)));
    ask('both pages open: the page opened in blocks draws it', m2 !== null, m2); ask('both pages open: the page opened before draws it', m1 !== null, m1);
    if (m1 === null || m2 === null) for (const [n, p] of [['before', page], ['in blocks', second]]) {
      await p.evaluate(([x, z]) => { const e = window.__soulsEntity; e.controls?.target?.set(x, 0, z); e.camera.position.set(x + 15, 12, z + 15); e.camera.lookAt(x, 0, z); e.controls?.update?.(); }, q);
      const near = await until(async () => (await height(p, q)) > 0.5, 60); console.log(`SEEN the page opened ${n}, its view brought near the knoll: ${near} ms, height ${await height(p, q)}, [60,80] ${await height(p, [60, 80])}`);
    }
  } await second.close();
  const back = await turn('one piece', '--into-one-piece');
  if (size === 'large') ask('one piece: refused, too large', back?.state === 'refused' && /tiles.too-large/.test(back.said), back);
  else ask('one piece: the world says so', back?.state === 'turned', back);
  await look('one piece'); if (size !== 'large') await raise('one piece', c, 80);
  ask('no error on the page in all that time', errors.length === 0, errors.slice(0, 6)); for (const e of errors) console.log(`SEEN error ${e}`);
} catch (e) { console.log(`ASK NO   the run itself  ${e.stack}`); no.push('the run itself'); } finally {
  for (const say of alive) { say('quit'); say('god', 'quit'); }
  await browser?.close().catch(() => {}); await stack?.stop().catch(() => {});
}
console.log(no.length ? `failed: ${JSON.stringify(no)}` : 'all answered yes'); process.exit(no.length ? 1 : 0);
