// Trial only, never merged: a person's own walk through building the rack bay on a world of this machine, through its
// front door: New world, the creator's agent, the set as one scene file, four Souls in one folder, and the commands an
// agent sends, nothing else. Fake minds. Prints each command, its seconds and its answer.
import { execFileSync, spawn } from 'node:child_process';
import { mkdirSync, rmSync, writeFileSync, copyFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { setTimeout as sleep } from 'node:timers/promises';
const here = p => import(pathToFileURL(resolve(p)).href);
const { startOldPage } = await here('tools/playtest/arena/new-engine/old-page.mjs');
const { newWorld, testOwner, creatorGrantOf } = await here('tools/playtest/rack-bay/staged.mjs');
const { chromium, launchOptions } = await here('tools/world-launcher/deploy/ship/browser.mjs');
const arm = process.argv[2], dir = resolve('.local/rack-walk'), chat = join(dir, 'chat'), person = join(dir, 'home'), files = join(dir, 'files'), out = join(dir, 'out');
rmSync(dir, { recursive: true, force: true }); for (const d of [chat, person, files]) mkdirSync(d, { recursive: true }); mkdirSync(out, { recursive: true });
const FILE = join(files, 'RACK-BY-HAND.scene.json'); copyFileSync(new URL('./set.scene.json', import.meta.url), FILE);
const TALL = join(files, 'tall.json'); writeFileSync(TALL, JSON.stringify({ height: 2.0, hair: 'bob' }));
let hide = []; const clean = x => hide.reduce((s, h) => s.replaceAll(h, '<world>/'), String(x));
const t0 = Date.now(), at = () => ((Date.now() - t0) / 1000).toFixed(1);
const say = (...x) => console.log(clean(`[${arm} ${at()}] ${x.join(' ')}`));
const env = { PATH: process.env.PATH, HOME: person, BRAIN_MODE: 'fake' };
let owner, stack, browser, page, world; const jobs = [];
/** One command as the agent types it; a pairing code it prints is approved as the card's Approve does. */
function eden(words, { show = 1500, ms = 180_000, quiet = false } = {}) {
  const t = Date.now(), p = spawn(process.execPath, [join(person, '.souls/soul.mjs'), ...words], { cwd: chat, env, stdio: ['ignore', 'pipe', 'pipe'] });
  let o = '', e = '', approved = null; const kill = setTimeout(() => p.kill('SIGKILL'), ms);
  const read = () => { const m = !approved && /(?:shows the code |"code":")([A-Z0-9]{3,}(?:-[A-Z0-9]+)*)/.exec(o + e); if (m) approved = owner.post('/v1/pair/approve', { code: m[1], confirm: true }).then(r => r.status); };
  p.stdout.on('data', d => { o += d; read(); }); p.stderr.on('data', d => { e += d; read(); });
  return new Promise(done => p.on('close', async code => {
    clearTimeout(kill); const s = (Date.now() - t) / 1000, a = await approved;
    let j = null; try { j = JSON.parse(o); } catch { for (const l of o.split('\n')) try { j = JSON.parse(l); } catch { /* not a line of JSON */ } }
    if (!quiet) say(`$ ${words.join(' ')}\n   ${s.toFixed(1)} s, exit ${code}${a ? `, the owner's Approve ${a}` : ''}: ${(o || e).trim().slice(0, show)}`);
    done({ j: j ?? {}, code, s, text: o, err: e });
  }));
}
const shot = async name => { try { await page.screenshot({ path: join(out, `${name}.png`), timeout: 60_000 }); say(`picture ${name}`); } catch (e) { say(`picture ${name} failed: ${e.message.split('\n')[0]}`); } };
const dash = id => String(id).replace(/\.(\d+)$/, '-$1');
const nodes = async () => (await eden(['god', 'describe'], { quiet: true })).j;
const inPlan = (d, plan) => (d.nodes ?? []).filter(n => dash(n.parent) === dash(plan) && n.slot != null).length;
const builds = (d, plan) => (d.nodes ?? []).filter(n => /_activity(@|$)/.test(n.kind) && dash(n.parent) === dash(plan)).map(n => dash(n.id));
let ok = false;
try {
  stack = await startOldPage({ template: 'worlds/templates/empty/genesis.json', dir: join(dir, 'stack'), create: true, history: false, pinnedArtifacts: true, timeoutMs: 400_000 });
  owner = testOwner(stack.base); hide = [stack.base, new URL(stack.base).host, process.cwd()];
  say('STEP 1: New world, Empty plain; the God Mode line; Approve');
  let t = Date.now(); const slug = await newWorld(owner, { name: 'By hand', template: 'genesis' });
  world = new URL(`/w/${slug}/`, stack.base).href; hide = [world, stack.base, new URL(stack.base).host, slug, process.cwd()]; say(`the world stands after ${((Date.now() - t) / 1000).toFixed(1)} s`);
  const page0 = await (await fetch(new URL('instructions.md', world))).text(); say(`the start page of this world, its lines with a command or a version:\n${page0.split('\n').filter(l => /soul\.mjs|version|bytes/.test(l)).join('\n')}`);
  execFileSync('bash', ['-c', `curl -fsS --create-dirs -o ~/.souls/soul.mjs ${world}soul.mjs`], { env }); say('fetched the client by the start page\'s own line');
  await eden(['god', 'pair', world, '--creator', creatorGrantOf(await owner.owned()), '--wait']);
  await eden(['version'], { show: 900 });
  browser = await chromium().launch(launchOptions(['--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'], process.env));
  page = await (await browser.newContext({ viewport: { width: 1280, height: 720 }, locale: 'en-US' })).newPage(); await page.goto(`${world}?hour=12:00`, { timeout: 120_000 }).catch(e => say(`page: ${e.message.split('\n')[0]}`));
  say('STEP 2: the set');
  const placed = await eden(['god', 'scene', 'place', FILE, '--at', '4,8.5'], { show: 2500 });
  if (!placed.j.ok) throw Error('the set was not placed');
  await sleep(15_000); await shot('1-set');
  say('STEP 3: four Souls');
  const names = ['Ada', 'Bo', 'Cy', 'Di'];
  for (const [i, n] of names.entries()) { const r = await eden(['pair', world, '--name', n, '--another', ...(n === 'Di' ? ['--look', TALL] : []), '--wait'], { show: i ? 500 : 1800 }); if (r.code) throw Error(`${n} did not come`); }
  say('THE BLOCK PASTED TWICE'); await eden(['pair', world, '--name', 'Ada', '--another', '--wait'], { show: 700 }); await eden(['pair', world, '--name', 'Di', '--another', '--wait'], { show: 700 }); await eden(['status', '--soul', 'Bo'], { show: 300 });
  const bodies = async w => { for (const b of ((await nodes()).nodes ?? []).filter(x => /body/.test(x.kind))) say(`${w}: the creator's list says of a body: ${JSON.stringify(b).slice(0, 420)}`); };
  await sleep(4000); await bodies('before the look line');
  say('STEP 3b: the look and the height, one line each');
  for (const [i, n] of names.entries()) await eden(['look', 'set', ['casual', 'woman', 'punk', 'casual'][i], '--soul', n], { show: 700 });
  await sleep(3000); await bodies('after the look line');
  const d = await nodes(), plan = d.nodes.find(n => n.kind.startsWith('mars:deck_single')), kind = Object.keys(Array.isArray(d.kinds) ? Object.fromEntries(d.kinds.map(k => [k.name ?? k.kind ?? k, 1])) : d.kinds ?? {}).find(k => k.startsWith('mars:carry_activity@'));
  say(`god describe: the plan's id as printed ${plan?.id}, title ${plan?.title ?? plan?.config?.title ?? JSON.stringify(plan).slice(0, 200)}; the kind's full name ${kind}`);
  say('BEFORE IT IS OPENED: what an agent told "build the rack bay with the others" reads');
  const first = await eden(['look', '--soul', 'Ada'], { show: 6000 });
  const seen = /rack bay \(([0-9a-f]{32}-\d+),/.exec(JSON.stringify(first.j.to_join))?.[1]; say(`the plan's id as look gives it: ${seen}, the creator's: ${plan.id}`);
  await eden(['join', dash(plan.id), '--soul', 'Ada'], { show: 1200 });
  await eden(['help', 'build'], { show: 900 });
  say('STEP 4: open');
  const line = target => ['act', '--request-json', JSON.stringify({ op: 'act', verb: 'activity:propose', target, params: { 1: kind } })];
  let opened = await eden([...line(plan.id), '--soul', 'Ada', '--wait'], { show: 2000 });
  if (!opened.j.ok && dash(plan.id) !== plan.id) { say('the id as printed was not taken; the same with a dash'); opened = await eden([...line(dash(plan.id)), '--soul', 'Ada', '--wait'], { show: 2000 }); }
  say('IT FAILS ONCE: only Ada joins, nobody else within the minute');
  const lone = /join ([0-9a-f]{32}-\d+)/.exec(JSON.stringify((await eden(['look', '--soul', 'Ada'], { show: 700 })).j.to_join))?.[1];
  await eden(['join', lone, '--soul', 'Ada'], { show: 700 });
  for (let k = 0; k < 40 && builds(await nodes(), plan.id).length; k++) await sleep(3000);
  await eden(['look', '--soul', 'Ada'], { show: 900 }); await eden(['join', lone, '--soul', 'Bo'], { show: 900 });
  say('OPENED AGAIN by the same line'); await eden([...line(seen), '--soul', 'Ada', '--wait'], { show: 900 });
  const t1 = Date.now(), look = await eden(['look', '--soul', 'Ada'], { show: 5000 });
  const id = /join`? ?`?([a-z0-9_:-]+-\d+)/.exec(JSON.stringify(look.j.to_join ?? look.text))?.[1] ?? builds(await nodes(), plan.id)[0];
  say(`the id an agent reads in to_join: ${id}; in the creator's list: ${builds(await nodes(), plan.id)}`);
  say('STEP 5: join, one after the other, as one chat does');
  for (const n of names) { await eden(['join', id, '--soul', n], { show: n === 'Ada' ? 1500 : 500 }); await sleep(4000); }
  const t2 = Date.now(); let last = -1, n = 0, half = false;
  for (const end = Date.now() + 600_000; Date.now() < end;) { const now = await nodes(); n = inPlan(now, plan.id); if (n !== last) { say(`${n} of 13 in their places, ${((Date.now() - t2) / 1000).toFixed(0)} s after the last join; builds ${builds(now, plan.id).length}`); last = n; } if (n >= 13) break; if (n >= 7 && !half) { half = true; await eden(['look', '--soul', 'Bo'], { show: 1200 }); await shot('2-half'); } await sleep(3000); }
  say(`BUILT ${n} of 13, ${((Date.now() - t1) / 1000).toFixed(0)} s after the opening`); await sleep(8000); await shot('3-end');
  await eden(['look', '--soul', 'Ada'], { show: 1800 });
  say('STEP 6: leave');
  for (const x of names) await eden(['leave', id, '--soul', x], { show: 500 });
  await sleep(5000); const after = await nodes(); say(`after the leaves: ${inPlan(after, plan.id)} of 13, builds ${builds(after, plan.id).length}, ${at()} s since the start`);
  ok = n === 13;
} catch (e) { say(`FAILED ${e.stack?.split('\n').slice(0, 4).join(' | ')}`); await shot('failed'); }
finally { for (const n of ['Ada', 'Bo', 'Cy', 'Di']) await eden(['quit', '--soul', n], { quiet: true, ms: 15_000 }).catch(() => {}); await eden(['god', 'quit'], { quiet: true, ms: 15_000 }).catch(() => {}); await browser?.close().catch(() => {}); await stack?.stop().catch(() => {}); }
say(ok ? 'RESULT the walk works' : 'RESULT the walk does not work'); process.exit(ok ? 0 : 1);
