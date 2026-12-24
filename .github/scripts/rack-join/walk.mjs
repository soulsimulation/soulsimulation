// Trial only, never merged: four made-up Souls build the rack bay with `join <plan id>` alone, on a world this job starts.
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
  await god('recommend', 'build a rack');
  const placed = await maker.run(['god', 'scene', 'place', 'rack-bay', '--at', '4,8.5'], { show: 1200 }); if (!placed.j.ok) throw Error('the set was not placed');
  const nodes = async () => (await maker.run(['god', 'describe'], { quiet: true })).j.nodes ?? [];
  const plan = dash((await nodes()).find((n) => n.kind.startsWith('mars:deck_single')).id); say(`the plan is ${plan}`);
  browser = await chromium().launch(launchOptions(['--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'], process.env));
  page = await (await browser.newContext({ viewport: { width: 1280, height: 720 }, locale: 'en-US' })).newPage(); await page.goto(`${world}?hour=12:00`, { timeout: 120_000 }).catch((e) => say(`page: ${e.message.split('\n')[0]}`));
  for (const n of NAMES) { const s = seat(n); seats.push([s, ['quit']]); const r = await s.run(['pair', world, '--name', n, '--wait'], { show: 700 }); if (r.code) throw Error(`${n} did not come in`); await ranBy(s); }
  await shot('1-before');
  const inPlan = (d) => d.filter((n) => dash(n.parent) === plan && n.slot != null).length;
  let built = null, first = null, over = false; const guesses = [];
  /** One Soul, by itself: nothing it does comes from the script but the four words look, join, wait, leave. */
  const soul = async ([s], k) => {
    await sleep(starts[k] * 1000);
    let mine = null;
    for (let tries = 0; !mine && tries < 4; tries++) {
      const l = await s.run(['look'], { show: 1600 });
      mine = (l.j.to_join ?? []).map((x) => /`join ([0-9a-f]{32}-\d+)`/.exec(x)).find((m, i) => m && /rack bay/.test(l.j.to_join[i]))?.[1] ?? null;
      if (!mine) await sleep(3000);
    }
    if (!mine) return stuck(s.name, 'its look prints no `join` for the rack bay');
    say(`${s.name}'s look gives join ${mine === plan ? 'the plan\'s id' : `another id than the plan's, ${mine}`}`);
    let j = await s.run(['join', mine], { show: 900 }); first ??= Date.now();
    if (!j.j.ok) return stuck(s.name, `join refused: ${j.j.code}`);
    let half = false, build = j.j.joined;
    while (!over) {
      const w = await s.run(['wait', '25'], { quiet: true, ms: 60_000 }), said = JSON.stringify(w.j), events = w.j.events ?? [];
      const gist = events.length || (w.j.inbox ?? []).length || w.j.part_ended ? said.slice(0, 1300) : `nothing${w.j.timedOut ? ', time limit' : ''}: ${said.slice(0, 160)}`;
      say(`${s.name} was told by \`wait\` after ${w.s.toFixed(1)} s: ${gist}`);
      // The end is what the Soul is told, whatever this script has counted: the line of the whole build, or its words with a leave.
      const end = events.find((e) => e.kind === 'build' && e.what === 'over') ?? events.find((e) => /all places are filled/.test(e.next ?? ''));
      if (end) {
        told[s.name] = { at: at(), after: first ? ((Date.now() - first) / 1000).toFixed(0) : null, standing: inNow, words: end.note ?? end.say ?? end.next ?? end.text ?? JSON.stringify(end), event: end };
        // STAY: seconds a Soul that was told stays on, so that another hears it by itself and not by this one's leaving
        if (Number(process.env.STAY)) { say(`${s.name} was told and stays ${process.env.STAY} s`); await sleep(Number(process.env.STAY) * 1000); }
        let go = /`(?:[^`]*\s)?leave ([0-9a-f]{32}-\d+)[^`]*`/.exec(JSON.stringify(events))?.[1];
        if (!go) { say(`GUESS ${s.name}: told of the end with no \`leave\` command; it looks`); guesses.push(`${s.name}: end without leave`); go = /`leave ([0-9a-f]{32}-\d+)`/.exec(JSON.stringify((await s.run(['look'], { show: 900 })).j))?.[1]; }
        if (!go) return stuck(s.name, 'no `leave` is printed anywhere');
        const l = await s.run(['leave', go], { show: 400 }); if (!l.j.ok) stuck(s.name, `leave refused: ${l.j.code}`); return null;
      }
      // The build itself (not a crew for one part) is over before it was built: what was it told to do?
      const lapsed = events.find((e) => e.activity === build && ['ended', 'over', 'gone', 'lapsed'].includes(e.what));
      const l = lapsed || w.j.timedOut ? (await s.run(['look'], { quiet: true })).j : null, line = (l?.in ?? []).join(' ');
      if (l) say(`${s.name}'s look: in ${JSON.stringify(l.in ?? null)}; to_join ${JSON.stringify((l.to_join ?? []).filter((x) => /rack bay/.test(x))).slice(0, 500)}`);
      if (l && !line.includes(build)) {
        const again = /`(?:[^`]*\s)?join ([0-9a-f]{32}-\d+)[^`]*`/.exec(lapsed ? JSON.stringify(events) : '')?.[1], seen = (l.to_join ?? []).filter((x) => /rack bay/.test(x)).map((x) => /`join ([0-9a-f]{32}-\d+)`/.exec(x)?.[1]).find(Boolean);
        say(`${s.name} is no more in the build ${build}: ${lapsed ? 'it was told' : 'NOBODY TOLD IT'}${again ? ', with the join to use' : ', no join in what it was told'}`);
        if (!again) { say(`GUESS ${s.name}: it joins again as its look prints it`); guesses.push(`${s.name}: ${lapsed ? 'lapse without its join' : 'a lapse nobody told it'}`); }
        if (!again && !seen) return stuck(s.name, 'out of the build, and no `join` is printed anywhere');
        j = await s.run(['join', again ?? seen], { show: 900 }); if (!j.j.ok) return stuck(s.name, `join refused: ${j.j.code}`); build = j.j.joined;
      }
      if (!half && inNow >= 6) { half = true; await s.run(['look'], { show: 900 }); }
      if (built && Date.now() - built > 40_000) { await s.run(['look'], { show: 2500 }); await s.run(['events'], { show: 2500 }); return stuck(s.name, 'was not told of the end by `wait` in a minute; its look and events are above'); }
      if (w.s < 1) await sleep(1000);
    }
    return null;
  };
  let inNow = 0;
  const watch = (async () => {
    let last = -1, half = false;
    for (const end = Date.now() + 1_000_000; Date.now() < end && !built;) {
      const d = await nodes(); inNow = inPlan(d);
      if (inNow !== last) { say(`${inNow} of 13 in their places${first ? `, ${((Date.now() - first) / 1000).toFixed(0)} s after the first join` : ''}`); last = inNow; }
      if (inNow >= 13) { built = Date.now(); break; }
      if (inNow >= 7 && !half) { half = true; await shot('2-half'); }
      await sleep(2000);
    }
    if (!built) { over = true; stuck('the build', `stands at ${inNow} of 13 when the time was up`); }
  })();
  await Promise.all([watch, ...seats.slice(1).map(soul)]);
  if (!built) for (const [s] of seats.slice(1)) { await s.run(['look'], { show: 2500 }); await s.run(['events'], { show: 2500 }); }
  await sleep(4000); await shot('3-end');
  const end = await nodes(), left = end.filter((n) => /_activity(@|$)/.test(n.kind) && dash(n.parent) === plan).length, stand = inPlan(end);
  say(`after the leaves: ${stand} of 13, builds open on the plan ${left}; told of the end at ${JSON.stringify(Object.fromEntries(Object.entries(told).map(([n, t]) => [n, t.at])))}`);
  say(`guesses: ${guesses.length ? guesses.join('; ') : 'none'}`);
  if (stand !== 13 || left || failedAt) say(`NOTE beside the question of this trial: ${stand} of 13, builds open ${left}, first trouble ${failedAt ?? 'none'}`);
} catch (e) { say(`FAILED ${e.stack?.split('\n').slice(0, 4).join(' | ')}`); if (page) await shot('failed'); }
finally { for (const [s, w] of seats) await s.run(w, { quiet: true, ms: 15_000 }).catch(() => {}); await browser?.close().catch(() => {}); await stack?.stop().catch(() => {}); }
// The one question: was each Soul told, by its own `wait`, that the whole is done? Red for a Soul that was not, and for nothing else.
const done = (n) => (n in told ? `TOLD ${n}: yes, at ${told[n].at} s, ${told[n].after} s after the first join, with ${told[n].standing} of 13 counted, in these words: ${told[n].words} || the event: ${JSON.stringify(told[n].event)}` : `TOLD ${n}: NO`);
for (const n of NAMES) say(done(n));
ok = NAMES.every((n) => n in told);
say(`RESULT ${NAMES.filter((n) => n in told).length} of 4 were told the end`); process.exit(ok ? 0 : 1);
