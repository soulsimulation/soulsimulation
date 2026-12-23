// Trial only, never merged: a person's own walk through building the rack bay on a world of this machine, through its
// front door: New world, the creator's agent, the set as one scene file, four Souls in one folder, and the commands an
// agent sends, nothing else. Fake minds. Prints each command, its seconds and its answer.
import { execFileSync, spawn } from 'node:child_process';
import { mkdirSync, rmSync, readFileSync, copyFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { setTimeout as sleep } from 'node:timers/promises';
const here = p => import(pathToFileURL(resolve(p)).href);
const { startOldPage } = await here('tools/playtest/arena/new-engine/old-page.mjs');
const { newWorld, testOwner, creatorGrantOf } = await here('tools/playtest/rack-bay/staged.mjs');
const { chromium, launchOptions } = await here('tools/world-launcher/deploy/ship/browser.mjs');
const arm = process.argv[2], dir = resolve('.local/rack-walk'), person = join(dir, 'home'), chat = join(person, 'work/chat'), files = join(dir, 'files'), out = join(dir, 'out');
rmSync(dir, { recursive: true, force: true }); for (const d of [chat, person, files]) mkdirSync(d, { recursive: true }); mkdirSync(out, { recursive: true });
const FILE = join(files, 'RACK-BY-HAND.scene.json'); copyFileSync(new URL('./set.scene.json', import.meta.url), FILE);
let hide = []; const clean = x => hide.reduce((s, h) => s.replaceAll(h, '<world>/'), String(x));
const t0 = Date.now(), at = () => ((Date.now() - t0) / 1000).toFixed(1);
const say = (...x) => console.log(clean(`[${arm} ${at()}] ${x.join(' ')}`));
const env = { PATH: process.env.PATH, HOME: person, BRAIN_MODE: 'fake' };
let owner, stack, stack2, browser, page, world; const jobs = [];
/** One command as the agent types it; a pairing code it prints is approved as the card's Approve does. */
function eden(words, { show = 1500, ms = 180_000, quiet = false, line = null } = {}) {
  const t = Date.now(), p = spawn(line ? 'bash' : process.execPath, line ? ['-c', own(line)] : [join(person, '.souls/soul.mjs'), ...words], { cwd: chat, env, stdio: ['ignore', 'pipe', 'pipe'] });
  let o = '', e = '', approved = null; const kill = setTimeout(() => p.kill('SIGKILL'), ms);
  const read = () => { const m = !approved && /(?:shows the code |"code":")([A-Z0-9]{3,}(?:-[A-Z0-9]+)*)/.exec(o + e); if (m) approved = owner.post('/v1/pair/approve', { code: m[1], confirm: true }).then(r => r.status); };
  p.stdout.on('data', d => { o += d; read(); }); p.stderr.on('data', d => { e += d; read(); });
  return new Promise(done => p.on('close', async code => {
    clearTimeout(kill); const s = (Date.now() - t) / 1000, a = await approved;
    let j = null; try { j = JSON.parse(o); } catch { for (const l of o.split('\n')) try { j = JSON.parse(l); } catch { /* not a line of JSON */ } }
    if (!quiet) say(`$ ${line ?? words.join(' ')}\n   ${s.toFixed(1)} s, exit ${code}${a ? `, the owner's Approve ${a}` : ''}: ${(o || e).trim().slice(0, show)}`);
    done({ j: j ?? {}, code, s, text: o, err: e });
  }));
}
const shot = async name => { try { await page.screenshot({ path: join(out, `${name}.png`), timeout: 60_000 }); say(`picture ${name}`); } catch (e) { say(`picture ${name} failed: ${e.message.split('\n')[0]}`); } };
const dash = id => String(id).replace(/\.(\d+)$/, '-$1');
const nodes = async () => (await eden(['god', 'describe'], { quiet: true })).j;
const inPlan = (d, plan) => (d.nodes ?? []).filter(n => dash(n.parent) === dash(plan) && n.slot != null).length;
const builds = (d, plan) => (d.nodes ?? []).filter(n => /_activity(@|$)/.test(n.kind) && dash(n.parent) === dash(plan)).map(n => dash(n.id));
const PAGE = readFileSync(new URL('./page.md', import.meta.url), 'utf8'), blocks = PAGE.split('```\n').filter((_, k) => k % 2);
/** A command of block `n` as the page has it, its placeholders filled; refused when the page does not hold it. The names are the ones the Souls got. */
const names = { Ada: 'Ada', Bo: 'Bo', Cy: 'Cy', Di: 'Di' };
function typed(n, text, fill = {}, who = null, o = {}) {
  if (!blocks[n - 1].includes(text)) throw Error(`block ${n} does not hold: ${text}`);
  let l = text; for (const [k, v] of Object.entries(fill)) l = l.replaceAll(k, v);
  if (who) l = l.replace(/--soul \w+|--name "\w+"/, m => m.startsWith('--soul') ? `--soul ${names[who]}` : `--name "${names[who]}"`);
  return eden([], { line: l, ...o });
}
const S = 'node OWN_FOLDER/.souls/soul.mjs --home OWN_FOLDER/.souls';
/** The page's folder, in the person's home. */
function own(line) { return line.replaceAll('OWN_FOLDER', '"$HOME"/rack-bay'); }
const mine = (words, o) => eden(words, { ...o, line: `${S} ${words.join(' ')}` });
let ok = false;
try {
  say(`the page's ${blocks.length} blocks as run (scene file and folder written SCENE_FILE and OWN_FOLDER): sha256 ${createHash('sha256').update(blocks.join('')).digest('hex')}`);
  // two stands: every world one stand makes is one engine world under another name
  const stand = (d, port) => startOldPage({ template: 'worlds/templates/empty/genesis.json', dir: join(dir, d), port, create: true, history: false, pinnedArtifacts: true, timeoutMs: 400_000 });
  stack = await stand('stack-old', 7400); stack2 = await stand('stack-new', 8200);
  const veil = () => { hide = [stack2.base, stack.base, new URL(stack2.base).host, new URL(stack.base).host, process.cwd()]; };
  owner = testOwner(stack.base); veil();
  const grants = async () => (await owner.owned() ?? []).map(o => o.grant).filter(g => /^creator-[0-9a-f]{32}-\d+$/.test(g ?? ''));
  say('BEFORE: this computer already builds another world, and has two Souls there, one of them Ada');
  const oldSlug = await newWorld(owner, { name: 'Old world', template: 'genesis' }), old = new URL(`/w/${oldSlug}/`, stack.base).href;
  const [oldGrant] = await grants(), oldSeat = oldGrant.replace('creator-', 'c_');
  execFileSync('bash', ['-c', `curl -fsS --create-dirs -o ~/.souls/soul.mjs ${old}soul.mjs`], { env });
  await eden(['god', 'pair', old, '--creator', oldGrant, '--wait'], { show: 300 });
  await eden(['pair', old, '--name', 'Ada', '--wait'], { show: 300 }); await eden(['pair', old, '--name', 'Zoe', '--another', '--wait'], { show: 300 });
  await eden(['god', 'scene', 'place', FILE, '--at', '4,8.5', '--creator', oldSeat], { show: 120 }); // the same set stands there too: a command that goes astray would find it
  await sleep(8000);
  const seenOld = async () => { const d = (await eden(['god', 'describe', '--creator', oldSeat], { quiet: true })).j, st = {};
    for (const n of ['Ada', 'Zoe']) { const j = (await eden(['status', '--soul', n], { quiet: true })).j; st[n] = { sent: j.sent, sequence: j.sequence, world: j.worldName ?? null }; }
    return { nodes: Object.fromEntries((d.nodes ?? []).map(n => [n.id, JSON.stringify(n)])), souls: st, count: (d.nodes ?? []).length }; };
  const before = await seenOld(); say(`the old world before: ${before.count} nodes; its Souls ${JSON.stringify(before.souls)}`);
  say('STEP 1: the new world, the God Mode line, Approve');
  const oldOwner = owner; owner = testOwner(stack2.base);
  const slug = await newWorld(owner, { name: 'By hand', template: 'genesis' }); world = new URL(`/w/${slug}/`, stack2.base).href;
  const [grant] = await grants(); say(`the new world's creator id is ${grant === oldGrant ? 'THE SAME as the old one\'s' : 'its own'}`);
  const guide = await (await fetch(new URL('creator.md', world))).text(), moved = t => { if (!guide.includes(t)) throw Error(`the guide does not say: ${t}`); return t.replaceAll('node ~/.souls/soul.mjs', S).replaceAll('~/.souls/soul.mjs', 'OWN_FOLDER/.souls/soul.mjs').replaceAll('<world>', world.replace(/\/$/, '')).replaceAll('<grant>', grant); };
  if (!blocks[0].includes(`download the client to OWN_FOLDER/.souls/soul.mjs, and wherever a guide or an answer says node ~/.souls/soul.mjs, write ${S}`)) throw Error('block 1 changed');
  execFileSync('bash', ['-c', own(moved('curl -fsS --create-dirs -o ~/.souls/soul.mjs <world>/soul.mjs'))], { env });
  const paired = await eden([], { line: moved('node ~/.souls/soul.mjs god pair <world> --creator <grant> --wait'), show: 900 }); if (paired.code) throw Error('the creator did not pair');
  await mine(['version'], { show: 300 });
  const nodesNew = async () => (await mine(['god', 'describe'], { quiet: true })).j;
  browser = await chromium().launch(launchOptions(['--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'], process.env));
  page = await (await browser.newContext({ viewport: { width: 1280, height: 720 }, locale: 'en-US' })).newPage(); await page.goto(`${world}?hour=12:00`, { timeout: 120_000 }).catch(e => say(`page: ${e.message.split('\n')[0]}`));
  say('BLOCK 2');
  const placed = await typed(2, `${S} god scene place SCENE_FILE --at 4,8.5`, { SCENE_FILE: FILE }, null, { show: 500 });
  if (!placed.j.ok) throw Error('the set was not placed');
  await sleep(10_000); await shot('1-set');
  const pairs = async () => { for (const n of ['Ada', 'Bo', 'Cy', 'Di']) {
    const go = () => typed(3, `${S} pair <this world's address> --name "Ada" --another --wait`, { "<this world's address>": world }, n, { show: 420 });
    const r = await go(); if (r.code) throw Error(`${n} did not come`); } };
  say('BLOCK 3'); await pairs(); say(`the four names: ${JSON.stringify(names)}`);
  const looks = async () => { for (const [n, l] of [['Ada', 'casual'], ['Bo', 'woman'], ['Cy', 'punk'], ['Di', 'casual']]) await typed(3, `${S} look set ${l} --soul ${n}`, {}, n, { show: 160 }); };
  await looks(); say('BLOCK 3 PASTED AGAIN'); await pairs(); await looks();
  const d = await nodesNew(), plan = d.nodes.find(n => n.kind.startsWith('mars:deck_single')); say(`people in the new world: ${d.nodes.filter(n => n.kind.startsWith('souls:body')).map(n => n.name).sort().join(', ')}`);
  let joined = null, t1 = 0;
  const block4 = async who => {
    const look = () => typed(4, `${S} look --soul Ada`, {}, 'Ada', { show: 700 });
    const open = l => /rack bay's carry \(([0-9a-f]{32}-\d+)/.exec(l.text)?.[1];
    joined = open(await look());
    if (!joined) { const l = await look(), target = /rack bay \(([0-9a-f]{32}-\d+)/.exec(JSON.stringify(l.j.to_join ?? []))?.[1];
      await typed(4, `${S} act --request-json '{"op":"act","verb":"activity:propose","target":"<that id>","params":{"1":"mars:carry_activity@12206405d65f4fb25e7b496af30a636ef8bd7366eb95c5076e18d36f889a091d6ef5"}}' --soul Ada --wait`, { '<that id>': target }, 'Ada', { show: 300 });
      t1 = Date.now(); joined = open(await look()); }
    for (const n of who) { await typed(4, `${S} join <id> --soul Ada`, { '<id>': joined }, n, { show: 330 }); await sleep(3000); }
  };
  say('BLOCK 4, AND IT FAILS: only the first joins'); await block4(['Ada']);
  for (let k = 0; k < 40 && builds(await nodesNew(), plan.id).length; k++) await sleep(3000);
  say('BLOCK 4 AGAIN'); await block4(['Ada', 'Bo', 'Cy', 'Di']); say('BLOCK 4 ONCE MORE while they build'); await block4(['Ada', 'Bo', 'Cy', 'Di']);
  let last = -1, n = 0, half = false;
  for (const end = Date.now() + 600_000; Date.now() < end;) { const now = await nodesNew(); n = inPlan(now, plan.id); if (n !== last) { say(`${n} of 13 in their places, ${((Date.now() - t1) / 1000).toFixed(0)} s after the opening`); last = n; } if (n >= 13) break; if (n >= 7 && !half) { half = true; await shot('2-half'); } await sleep(3000); }
  say(`BUILT ${n} of 13`); await sleep(8000); await shot('3-end');
  say('BLOCK 5'); for (const x of ['Ada', 'Bo', 'Cy', 'Di']) await typed(5, `${S} leave <the id they joined> --soul Ada`, { '<the id they joined>': joined }, x, { show: 200 });
  await sleep(5000); const end = await nodesNew(); n = inPlan(end, plan.id); say(`after the leaves: ${n} of 13, builds ${builds(end, plan.id).length}`);
  const after = await seenOld(), changed = [...new Set([...Object.keys(before.nodes), ...Object.keys(after.nodes)])].filter(k => before.nodes[k] !== after.nodes[k]);
  say(`the old world after: ${after.count} nodes; its Souls ${JSON.stringify(after.souls)}; nodes that differ: ${changed.length}`);
  for (const k of changed.slice(0, 6)) say(`   ${before.nodes[k] ?? 'was not there'}\n   -> ${after.nodes[k] ?? 'is gone'}`);
  const same = changed.length === 0 && JSON.stringify(before.souls) === JSON.stringify(after.souls); say(same ? 'THE OLD WORLD: nothing changed' : 'THE OLD WORLD CHANGED');
  ok = n === 13 && same;
  const live = (await eden(['god', 'status'], { show: 260 })).j; say(`the old home still builds its world: connected ${live.connected}`);
  say('AND WITHOUT A FOLDER OF ITS OWN (after all is compared): the old home pairs with a second world of its owner, then asks what it builds');
  owner = oldOwner; const second = await newWorld(owner, { name: 'Second', template: 'genesis' }), [g2] = await grants();
  await eden(['god', 'pair', new URL(`/w/${second}/`, stack.base).href, '--creator', g2, '--wait'], { show: 400 });
  const seat = (await eden(['god', 'status'], { show: 500 })).text; say(`the second world is ${second}, the first ${oldSlug}; the status names ${seat.includes(second) ? 'the second' : seat.includes(oldSlug) ? 'the first' : 'neither'}`);
} catch (e) { say(`FAILED ${e.stack?.split('\n').slice(0, 4).join(' | ')}`); await shot('failed'); }
finally { for (const n of Object.values(names)) await mine(['quit', '--soul', n], { quiet: true, ms: 15_000 }).catch(() => {}); for (const n of ['Ada', 'Zoe']) await eden(['quit', '--soul', n], { quiet: true, ms: 15_000 }).catch(() => {}); await browser?.close().catch(() => {}); await stack?.stop().catch(() => {}); await stack2?.stop().catch(() => {}); }
say(ok ? 'RESULT the walk works' : 'RESULT the walk does not work'); process.exit(ok ? 0 : 1);
