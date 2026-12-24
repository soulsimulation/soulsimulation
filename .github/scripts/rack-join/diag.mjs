// Trial only, never merged: what the home of a Soul paired as a real one holds of the bay's plan, what its look offers, and
// what `join <plan id>` typed by hand does. args: arm, client file, port, template file, template name, plan's x,z
import { spawn } from 'node:child_process';
import { mkdirSync, rmSync, copyFileSync, readdirSync, readFileSync, existsSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { setTimeout as sleep } from 'node:timers/promises';
const here = (p) => import(pathToFileURL(resolve(p)).href);
const { startOldPage } = await here('tools/playtest/arena/new-engine/old-page.mjs');
const { newWorld, testOwner, creatorGrantOf } = await here('tools/playtest/rack-bay/staged.mjs');
const [arm, client, port, template, tname, spot] = process.argv.slice(2);
const dir = resolve('.local/rack-diag', arm); rmSync(dir, { recursive: true, force: true }); mkdirSync(dir, { recursive: true });
let hide = []; const say = (...x) => console.log(hide.reduce((s, [h, w]) => s.replaceAll(h, w), `[${arm}] ${x.join(' ')}`));
let owner, stack; const seats = [];
function seat(name) {
  const folder = join(dir, name), home = join(folder, '.souls'), file = join(home, 'soul.mjs');
  mkdirSync(home, { recursive: true, mode: 0o700 }); copyFileSync(client, file);
  const env = { PATH: process.env.PATH, HOME: folder, SOULS_HOME: home, BRAIN_MODE: 'fake' };
  const run = (words, { show = 900, ms = 180_000 } = {}) => new Promise((done) => {
    const p = spawn(process.execPath, [file, ...words], { cwd: folder, env, stdio: ['ignore', 'pipe', 'pipe'] });
    let o = '', e = '', approved = null; const kill = setTimeout(() => p.kill('SIGKILL'), ms);
    const read = () => { const m = !approved && /(?:shows the code |"code":")([A-Z0-9]{3,}(?:-[A-Z0-9]+)*)/.exec(o + e); if (m && words.includes('pair')) approved = owner.post('/v1/pair/approve', { code: m[1], confirm: true }).then((r) => r.status); };
    p.stdout.on('data', (d) => { o += d; read(); }); p.stderr.on('data', (d) => { e += d; read(); });
    p.on('close', async (code) => { clearTimeout(kill); await approved; let j = {}; for (const l of o.split('\n')) try { j = JSON.parse(l); } catch { /* not JSON */ } if (show) say(`${name} $ ${words.join(' ')} -> ${code}: ${(o || e).trim().slice(0, show)}`); done(j); });
  });
  return { name, run, home };
}
const dash = (id) => String(id).replace(/\.(\d+)$/, '-$1');
function held(s, when) {
  const k = join(s.home, 'kinds'); if (!existsSync(k)) return say(when, 'no kinds folder');
  const files = readdirSync(k), read = (f) => { try { return JSON.parse(readFileSync(join(k, f), 'utf8')); } catch { return null; } };
  const carry = read('mars.carry.json'), deck = read('mars.deck_single.json');
  say(when, `${s.name}'s home: ${files.length} files; carry ${carry ? JSON.stringify(carry.state?.member_steps ?? 'no member_steps') : 'NOT HELD'}; plan ${deck ? `children ${JSON.stringify(deck.children ?? 'none')}, ${Object.keys(deck.slots ?? {}).length} places` : 'NOT HELD'}`);
  for (const f of files.filter((x) => x.startsWith('.'))) { const j = read(f); say(when, `  ${f}: ${j ? Object.keys(j).join(',') : 'unread'}; bindings ${Object.keys(j?.bindings ?? {}).length} ${JSON.stringify(Object.entries(j?.bindings ?? {}).filter(([n]) => /deck_single|mars:carry@/.test(n)).map(([n, e]) => [n.slice(0, 34), e.children ?? null, e.state?.member_steps?.default ?? null]))}`); }
}
try {
  stack = await startOldPage({ template, dir: join(dir, 'stack'), port: Number(port), create: true, history: false, pinnedArtifacts: true, timeoutMs: 600_000 });
  hide = [[stack.base, '<site>'], [new URL(stack.base).host, '<site>'], [process.cwd(), '<checkout>']]; owner = testOwner(stack.base);
  const slug = await newWorld(owner, { name: `Diag ${arm}`, template: tname }), world = new URL(`/w/${slug}/`, stack.base).href;
  const maker = seat('creator'); seats.push([maker, ['god', 'quit']]);
  await maker.run(['god', 'pair', world, '--creator', creatorGrantOf(await owner.owned()), '--wait'], { show: 300 });
  const ground = (await maker.run(['god', 'describe'], { show: 0 })).nodes?.find((n) => /:ground$/.test(n.kind));
  const s = seat('Ada'); seats.push([s, ['quit']]);
  await s.run(['pair', world, '--name', 'Ada', '--wait'], { show: 200 });
  held(s, 'just paired');
  say('client in the home', (await s.run(['version'], { show: 0 })).local);
  const [x, z] = spot.split(',');
  const placed = await maker.run(['god', 'place', 'mars:deck_single', '--in', dash(ground.id), '--at', `${x},0,${z}`], { show: 500 });
  const plan = Object.values(placed.names ?? {})[0]; say('plan', plan);
  await sleep(3000);
  let l = await s.run(['look'], { show: 0 }); say('look to_join', JSON.stringify(l.to_join));
  await sleep(5000); held(s, 'later');
  l = await s.run(['look'], { show: 0 }); say('look again to_join', JSON.stringify(l.to_join));
  say('look <plan> build', JSON.stringify((await s.run(['look', plan], { show: 0 })).build));
  await s.run(['join', plan], { show: 1500 }); await sleep(4000);
  say('look <plan> after', JSON.stringify((await s.run(['look', plan], { show: 0 })).build));
} catch (e) { say(`FAILED ${e.stack?.split('\n').slice(0, 4).join(' | ')}`); }
finally { for (const [s, w] of seats) await s.run(w, { show: 0, ms: 15_000 }).catch(() => {}); await stack?.stop().catch(() => {}); }
process.exit(0);
