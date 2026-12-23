// Trial only, never merged (#6499): the live take rehearsed on a world of this machine, through its front door. The
// film runs as a program of its own that is given the world's address and nothing else; a creator, a foreman and four
// builders are six separate clients with fake minds. Prints one line a step with its seconds.
//   node rehearse-film.mjs <all|late|missing>
import { spawn } from 'node:child_process';
import { mkdirSync, readFileSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import { createInterface } from 'node:readline';
import { setTimeout as sleep } from 'node:timers/promises';
import { startOldPage } from '../../../tools/playtest/arena/new-engine/old-page.mjs';
import { creatorSeat, newWorld, soulSeat, testOwner } from '../../../tools/playtest/rack-bay/staged.mjs';
import { placeSite } from '../../../tools/playtest/rack-bay/site.mjs';

const arm = process.argv[2], dir = join(process.cwd(), '.local', `film-${arm}`), plan = 'mars:deck_single';
const list = JSON.parse(readFileSync('tools/playtest/rack-bay/fixtures/single-bay-east-final-sheet.json', 'utf8'));
const LATE_S = 30, STOP_S = 45;
rmSync(dir, { recursive: true, force: true }); mkdirSync(dir, { recursive: true });
const t0 = Date.now(); let last = t0, hide = [];
const clean = x => hide.reduce((s, h) => s.replaceAll(h, '<world>'), String(x));
const row = (step, facts = {}) => { const n = Date.now(); console.log(clean(JSON.stringify({ arm, step, took: +((n - last) / 1000).toFixed(1), at: +((n - t0) / 1000).toFixed(1), ...facts }))); last = n; };
const code = a => a?.ok === true ? 'ok' : a?.code ?? a?.receipt?.reason ?? a?.reason ?? 'no answer';
let stack, god, film, ok = false; const seats = [];
try {
  stack = await startOldPage({ template: 'worlds/templates/empty/genesis.json', dir: join(dir, 'stack'), create: true, history: false, pinnedArtifacts: true, timeoutMs: 400_000 });
  row('the site');
  const owner = testOwner(stack.base), slug = await newWorld(owner, { name: 'Film rehearsal', template: 'genesis' });
  const world = new URL(`/w/${slug}/`, stack.base).href; hide = [world, stack.base, new URL(stack.base).host, slug, process.cwd()];
  row('the world');
  god = await creatorSeat(world, join(dir, 'creator'), owner);
  row('the creator paired');
  for (const name of ['Foreman', 'Ada', 'Bo', 'Cy', 'Di']) { seats.push(await soulSeat(world, join(dir, name), owner, name, m => row(m))); row(`${name} paired and born`); }
  const site = await placeSite({ list, plan, at: { x: 4, z: 8.5 }, god, dir, deadline: Date.now() + 120_000 });
  row('the site placed');
  const points = [site.foreman, ...site.stations];
  for (const [i, s] of seats.entries()) row(`walk ${i}`, { answer: code(await s.cli('walk', `${points[i][0]},${points[i][2]}`, '--wait')) });
  // the film: its own program, the address alone
  film = spawn(process.execPath, ['tools/playtest/rack-bay/film.mjs', '--world', world, '--out', join(dir, 'film.mp4'), '--size', '640x360', '--fps', '30', '--mbps', '6', '--still', '150'], { stdio: ['ignore', 'pipe', 'inherit'] });
  const seen = []; let tail = '', heard = () => {};
  createInterface({ input: film.stdout }).on('line', l => { console.log(clean(`${arm} film: ${l}`)); try { const j = JSON.parse(l); if (j.film && typeof j.film === 'string') { seen.push(j.film); return heard(); } } catch { /* the last words, over several lines */ } tail += l; });
  const ended = new Promise(done => film.on('close', c => { heard(); done(c); }));
  let over = null; ended.then(c => { over = c; });
  const until = async (what, ms) => { for (const end = Date.now() + ms; Date.now() < end && over === null && !seen.includes(what);) await Promise.race([sleep(500), new Promise(r => { heard = r; })]); return seen.includes(what); };
  if (!await until('open now', 400_000)) throw Error('the film did not start');
  row('the film runs');
  row('the foreman opens', { answer: code(await seats[0].cli('act', '--request-json', JSON.stringify(site.open))) });
  const opened = Date.now(); let activity;
  while (!activity && Date.now() - opened < 60_000) { activity = (await god('describe')).nodes?.find(n => /_activity(@|$)/.test(n.kind) && String(n.parent).replace(/\.(\d+)$/, '-$1') === site.planId)?.id?.replace(/\.(\d+)$/, '-$1'); if (!activity) await sleep(250); }
  if (!activity) throw Error('no build to join');
  const comes = arm === 'missing' ? [0, 0, 0] : [0, 0, 0, arm === 'late' ? LATE_S : 0];
  await Promise.all(comes.map(async (s, i) => {
    await sleep(Math.max(0, opened + s * 1000 - Date.now()));
    const looked = await seats[i + 1].cli('look'), joined = await seats[i + 1].cli('join', activity);
    row(`builder ${i + 1} joined`, { afterOpen: +((Date.now() - opened) / 1000).toFixed(1), look: code(looked), answer: code(joined) });
  }));
  const placed = async () => ((await god('describe')).nodes ?? []).filter(n => String(n.parent).replace(/\.(\d+)$/, '-$1') === site.planId && n.slot != null).length;
  if (arm === 'missing') {
    await sleep(Math.max(0, opened + STOP_S * 1000 - Date.now()));
    row('one never came: stop', { afterOpen: STOP_S, lifted: seen.includes('first part lifted'), placed: await placed() });
  } else {
    let n = 0; const end = Date.now() + 480_000;
    while ((n = await placed()) < 13 && Date.now() < end) await sleep(1000);
    row('all parts seen by the creator', { placed: n });
  }
  await Promise.all(comes.map(async (_, i) => row(`builder ${i + 1} left`, { answer: code(await seats[i + 1].cli('leave', activity)) })));
  const wait = setTimeout(() => film.kill('SIGTERM'), 420_000), exit = await ended; clearTimeout(wait);
  row('the film is written', { exit, placed: await placed() });
  ok = arm === 'missing' ? exit === 1 && (seen.includes('all-left') || seen.includes('still')) : exit === 0 && seen.includes('finished');
} catch (e) { row('failed', { why: clean(e.message ?? e).split('\n')[0].slice(0, 300) }); }
finally {
  if (film?.exitCode === null) film.kill('SIGTERM');
  for (const s of seats) await s.quit().catch(() => {});
  await god?.quit().catch(() => {});
  await stack?.stop().catch(() => {});
}
row('closed', { ok });
process.exit(ok ? 0 : 1);
