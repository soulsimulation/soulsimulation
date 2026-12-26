// Trial only, never merged: a creator's usual edits, one after another, as an agent types them, and what a Soul sees of them.
// The head of this file is walk.mjs's: four made-up Souls build the rack bay with `join <plan id>` alone, on a world this job starts.
// Each Soul has a folder and a home of its own (SOULS_HOME) under the checkout's .local, is paired there, and is driven by
// a script that does only what its own client's answers say: look, the `join` its look prints, wait, the `leave` it is told.
// Fake minds. Prints every command, its seconds and its answer. arms: main (the client's main), next (with the open changes).
import { spawn } from 'node:child_process';
import { mkdirSync, rmSync, copyFileSync, writeFileSync, appendFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { setTimeout as sleep } from 'node:timers/promises';
const here = (p) => import(pathToFileURL(resolve(p)).href);
const { startOldPage } = await here('tools/playtest/arena/new-engine/old-page.mjs');
const { newWorld, testOwner, creatorGrantOf } = await here('tools/playtest/rack-bay/staged.mjs');
const { chromium, launchOptions } = await here('tools/world-launcher/deploy/ship/browser.mjs');
const [arm, client, port, gaps, want] = process.argv.slice(2);   // gaps: seconds before each Soul's own start, after the set stands
const starts = gaps.split(',').map(Number), NAMES = ['Ada', 'Bo', 'Cy', 'Di'];
const dir = resolve('.local/rack-join', arm), out = resolve('.local/rack-join/out');
rmSync(dir, { recursive: true, force: true }); mkdirSync(dir, { recursive: true }); mkdirSync(out, { recursive: true });
let hide = []; const clean = (x) => hide.reduce((s, [h, w]) => s.replaceAll(h, w), String(x));
const t0 = Date.now(), at = () => ((Date.now() - t0) / 1000).toFixed(1);
const say = (...x) => { const l = clean(`[${arm} ${at()}] ${x.join(' ')}`); console.log(l); appendFileSync(join(out, `${arm}.log`), `${l}\n`); };
let owner, stack, browser, page, failedAt = null;
const stuck = (who, what) => { failedAt ??= `${who}: ${what}`; say(`STUCK ${who}: ${what}`); };
/** A seat: a folder with a home of its own and the client in it. `run(words)`: one command as an agent types it. */
function seat(name) {
  const folder = join(dir, name), home = join(folder, '.souls'), file = join(home, 'soul.mjs');
  mkdirSync(home, { recursive: true, mode: 0o700 }); copyFileSync(client, file);
  const env = { PATH: process.env.PATH, HOME: folder, SOULS_HOME: home, BRAIN_MODE: 'fake' };
  const run = (words, { show = 900, ms = 180_000, quiet = false } = {}) => new Promise((done) => {
    const t = Date.now(), p = spawn(process.execPath, [file, ...words], { cwd: folder, env, stdio: ['ignore', 'pipe', 'pipe'] });
    let o = '', e = '', approved = null; const kill = setTimeout(() => p.kill('SIGKILL'), ms);
    const read = () => { const m = !approved && /(?:shows the code |"code":")([A-Z0-9]{3,}(?:-[A-Z0-9]+)*)/.exec(o + e); if (m && words.includes('pair')) approved = owner.post('/v1/pair/approve', { code: m[1], confirm: true }).then((r) => r.status); };
    p.stdout.on('data', (d) => { o += d; read(); }); p.stderr.on('data', (d) => { e += d; read(); });
    p.on('close', async (code) => {
      clearTimeout(kill); const s = (Date.now() - t) / 1000, a = await approved;
      let j = null; try { j = JSON.parse(o); } catch { for (const l of o.split('\n')) try { j = JSON.parse(l); } catch { /* not JSON */ } }
      if (!quiet) say(`${name} $ ${words.join(' ')}\n   ${s.toFixed(1)} s, exit ${code}${a ? `, the owner's Approve ${a}` : ''}: ${(o || e).trim().slice(0, show)}`);
      done({ j: j ?? {}, code, s, text: o, err: e });
    });
  });
  return { name, run };
}
const dash = (id) => String(id).replace(/\.(\d+)$/, '-$1');
const shot = async (n) => { try { await page.screenshot({ path: join(out, `${arm}-${n}.png`), timeout: 60_000 }); say(`picture ${n}`); } catch (e) { say(`picture ${n} failed: ${e.message.split('\n')[0]}`); } };
let ok = false; const seats = [], told = {};
try {
  stack = await startOldPage({ template: 'worlds/templates/empty/genesis.json', dir: join(dir, 'stack'), port: Number(port), create: true, history: false, pinnedArtifacts: true, timeoutMs: 400_000 });
  hide = [[stack.base, '<site>'], [new URL(stack.base).host, '<site>'], [process.cwd(), '<checkout>']];
  owner = testOwner(stack.base);
  const slug = await newWorld(owner, { name: `Rack ${arm}`, template: 'genesis' }), world = new URL(`/w/${slug}/`, stack.base).href;
  const maker = seat('creator'); seats.push([maker, ['god', 'quit']]);
  const god = (...w) => maker.run(['god', ...w]);
  await maker.run(['version'], { show: 300 });
  const paired = await maker.run(['god', 'pair', world, '--creator', creatorGrantOf(await owner.owned()), '--wait'], { show: 900 }); if (paired.code) throw Error('the creator did not pair');
  // The home's first pair installs what the world serves: each home must run the client under test, or this proves nothing.
  const ranBy = async (s) => { const { local: runs } = (await s.run(['version'], { show: 400 })).j; if (runs !== want) throw Error(`${s.name}'s home runs the client ${runs}, not ${want}`); };
  await ranBy(maker);
  let red = 0; const CREATURE = process.env.CREATURE === '1';
  /** One edit: it must be taken (or, with `no`, refused with that code). */
  const edit = async (what, words, { no = null, show = 700 } = {}) => {
    const r = await maker.run(['god', ...words], { show }), good = no ? r.j.ok === false && no.test(String(r.j.code)) : r.j.ok === true;
    if (!good) red++; say(`EDIT ${good ? 'ok' : 'RED'}: ${what}`); return r.j;
  };
  const nodes = async () => (await maker.run(['god', 'describe'], { quiet: true })).j.nodes ?? [];
  const see = (what, ok, more = '') => { if (!ok) red++; say(`SEEN ${ok ? 'ok' : 'RED'}: ${what} ${more}`); };
  const one = async (id) => (await maker.run(['god', 'describe', id], { quiet: true })).j;
  const all = await nodes(), root = all.find((n) => /^souls:place/.test(n.kind)), ground = all.find((n) => /ground/.test(n.kind)) ?? root; say(`nodes ${all.length}; ground ${ground?.id} ${ground?.kind}`);
  await edit('the map', ['map']); await edit('kinds for a word', ['find', 'bench']); await edit('what to use', ['recommend', 'a place to sit']);
  await edit('the scenes', ['scene', 'list']); const cat = await edit('the catalog', ['catalog', '--category', 'seating'], { show: 300 }); say(`catalog rows ${cat.count}`);
  const at = (x, z) => `${x},${z}`, bench = await edit('place a bench', ['place', 'eden:bench', '--in', ground.id, '--at', at(6, 4), '--title', 'Red bench']), id = bench.names?.['1'];
  const ada = seat('Ada'); seats.push([ada, ['quit']]); { const r = await ada.run(['pair', world, '--name', 'Ada', '--wait'], { show: 700 }); if (r.code) throw Error('Ada did not come in'); await ranBy(ada); }
  const found = async (w) => ((await ada.run(['find', w], { show: 500 })).j.found ?? []);
  see('a Soul finds the bench by its title', (await found('red bench')).some((r) => r.id === id));
  await edit('checked only', ['check', 'place', 'eden:bench', '--in', ground.id, '--at', at(9, 4)]);
  await edit('its name and other words', ['about', id, '--title', 'Blue bench', '--alias', 'the long seat', '--what', 'a seat by the path']);
  const soon = async (f) => { for (let n = 0; n < 20; n++) { if (await f()) return true; await sleep(500); } return false; };   // its copy hears of an edit a moment later
  see('a Soul finds it by the other word', await soon(async () => (await found('the long seat')).some((r) => r.id === id)));
  await edit('moved by metres', ['move', id, '--by', '2,1', '--yaw', '0.5']); await edit('moved to a point', ['move', id, '--at', at(7, 5)]);
  await edit('a tint', ['recolor', id, '#3366cc']); const copy = await edit('copied', ['clone', id, '--at', at(10, 5)]);
  await edit('three in one', ['batch', JSON.stringify([1, 2, 3].map((n) => ({ op: 'place', name: n, kind: 'eden:bench', in: ground.id, at: [4 + 2 * n, 0, 9], title: `Row ${n}` })))]);
  const count = async () => (await nodes()).filter((n) => /^eden:bench/.test(n.kind)).length, had = await count(); see('five benches stand', had === 5, `${had}`);
  await edit('the newest edit taken back', ['undo']); see('two are left', (await count()) === 2); await edit('done again', ['redo']); see('five again', (await count()) === 5);
  await edit('chosen by name (as in 0.6.37, a title is not looked at)', ['select', '--kind', 'eden:bench', '--name', 'Row']); await edit('chosen by area and taken away', ['select', '--kind', 'eden:bench', '--area', '5,8,11,10', '--remove']); see('two are left', (await count()) === 2);
  await edit('one removed', ['remove', copy.names?.['1'] ?? copy.copies?.[0] ?? 'none']); see('one is left', (await count()) === 1);
  await edit('a named place', ['name-place', 'Bench corner', '--around', id, '--pad', '2']); see('a Soul finds the place', await soon(async () => (await found('Bench corner')).length > 0));
  await edit('the ground raised', ['land', 'hill', '--at', at(-60, -60), '--height', '5', '--radius', '20']); await edit('the weather', ['weather', '--kind', 'cloudy', '--minutes', '10']);
  await edit('the time of day', ['time', '15:30']); await edit('the welcome', ['welcome', 'Come in and sit down.'], { no: /^no-worlds$/ });   // this stand-in directory lists no world; soul's own tests set the words
  await edit('a line said by a thing', ['announce', id, 'Fresh paint.', '--for', '5']);
  await edit('a scene', ['scene', 'place', 'rack-bay', '--at', at(-6, 10)]); await edit('the scene taken back', ['undo']);
  await edit('a thing in a place that does not exist', ['place', 'eden:bench', '--in', `${'0'.repeat(32)}-77`, '--at', at(1, 1)], { no: /./ });
  await edit('a kind that does not exist', ['place', 'eden:no_such_thing', '--in', ground.id, '--at', at(1, 1)], { no: /./ });
  await edit('who is here', ['who']); await edit('its history', ['history', '--thing', id]); await edit('one thing in full', ['describe', id]);
  { const r = await ada.run(['act', `sit:${id}`, '--wait'], { show: 700 }); see('a Soul sits on the bench', r.j.ok === true, r.j.code ?? r.j.phase ?? ''); await ada.run(['act', 'rise', '--wait'], { show: 300 }); }
  if (CREATURE) {
    const b = await edit('a creature that walks', ['place', 'eden:bugbot', '--in', ground.id, '--at', at(3, -6)]), bug = b.names?.['1'], m = [];
    for (let n = 0; n < 24; n++) { m.push((await ada.run(['find', 'bugbot'], { quiet: true })).j.found?.find((r) => r.id === bug)?.metres ?? null); await sleep(2500); }
    say(`Ada says the bugbot is off by, m: ${m.join(' ')}`); const seen = m.slice(4); see('a Soul sees it walk (from ten seconds after it was placed)', seen.every((x) => typeof x === 'number') && Math.max(...seen) - Math.min(...seen) > 0.3);
    { const r = await ada.run(['act', `walk:${bug}`, '--wait'], { show: 700 }); see('a Soul walks to it', r.j.ok === true, r.j.code ?? r.j.phase ?? ''); } await ada.run(['look'], { show: 900 });
  }
  browser = await chromium().launch(launchOptions(['--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'], process.env));
  page = await (await browser.newContext({ viewport: { width: 1280, height: 720 }, locale: 'en-US' })).newPage(); const errors = []; page.on('pageerror', (e) => errors.push(e.message)); await page.goto(world, { timeout: 120_000 }); await sleep(20_000); await shot('edits');
  if (CREATURE) { await sleep(6000); await shot('edits-6s-later'); } see('the page throws nothing', errors.length === 0, errors.slice(0, 3).join(' | '));
  say(`RESULT ${red ? `${red} RED` : 'all as it should be'}`); ok = red === 0;
} catch (e) { say(`FAILED ${e.stack?.split('\n').slice(0, 4).join(' | ')}`); if (page) await shot('failed'); }
finally { for (const [s, w] of seats) await s.run(w, { quiet: true, ms: 15_000 }).catch(() => {}); await browser?.close().catch(() => {}); await stack?.stop().catch(() => {}); }
process.exit(ok ? 0 : 1);
