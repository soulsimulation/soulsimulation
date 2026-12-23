// Trial only, never merged (#9895): the world page with 131 waiting prayers, in a real browser, on a local world of this
// runner: its own directory, gateway, world and launcher, a creator's client, three Souls with no mind. Every prayer goes
// to the directory as the gateway sends it. node .github/trial/prayers.mjs <label> <new|old page> <new|old directory> <out>
import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join, resolve } from 'node:path';
const root = process.cwd(), at = (p) => import(join(root, p));
const [label, page, directory, outArg] = process.argv.slice(2), out = resolve(outArg); mkdirSync(out, { recursive: true });
const { startOldPage } = await at('tools/playtest/arena/new-engine/old-page.mjs');
const { creatorSeat, newWorld, soulSeat, testOwner } = await at('tools/playtest/rack-bay/staged.mjs');
const { openGod } = await at('tools/first-day/page.mjs');
const { chromium } = createRequire(join(root, 'apps/web/package.json'))('@playwright/test');
const say = (...a) => console.log(label + ':', ...a), sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const must = (ok, what, seen) => { say(ok ? 'ok  ' : 'FAIL', what, seen === undefined ? '' : JSON.stringify(seen)); if (!ok) process.exitCode = 1; };
const MAKER = 'gaia', dir = resolve('.local/pic', label);
const stack = await startOldPage({ template: 'worlds/templates/hello-hamlet.json', dir, create: true, maker: MAKER, history: false, pinnedArtifacts: true, log: say, timeoutMs: 400_000 });
let god = null, browser = null; const seats = [];
try {
  const owner = testOwner(stack.base, MAKER);
  const slug = await newWorld(owner, { name: 'Prayer Hollow', template: 'hello-hamlet', log: say });
  const world = new URL(`/w/${slug}/`, stack.base).href; say('world made');
  god = await creatorSeat(world, join(dir, 'creator'), owner);
  for (const n of ['Ana', 'Ben', 'Cleo']) { const s = await soulSeat(world, join(dir, n.toLowerCase()), owner, n, say); seats.push(s); }
  say('three Souls joined');
  const d = stack.world.dir, key = readFileSync(join(d, 'mailbox.key'), 'utf8').trim(), creator = 'creator-' + readFileSync(join(d, 'creator'), 'utf8').trim();
  const pray = async (seat, text) => {
    const r = await fetch(new URL('/v1/mailbox/pray', stack.world.directory), { method: 'POST', headers: { authorization: `Bearer ${key}`, 'souls-soul': seat.soul.replace(/^s_/, 'soul-'), 'souls-creator': creator, 'content-type': 'application/json' }, body: JSON.stringify({ pray: { text } }) });
    const j = await r.json(); if (!j.reply?.ok) throw new Error('a prayer was refused: ' + JSON.stringify(j).slice(0, 200)); return j.reply.id;
  };
  const asks = ['Could the well have a roof? The rain fills it.', 'Please put a bench by the big oak.', 'May we have a lamp on the path at night?', 'The bridge is narrow. Could it be wider?', 'Could there be a small garden behind the barn?', 'I would like a table long enough for all of us.'];
  const ids = [];
  for (let i = 0; i < 131; i++) { if (i === 1 || i === 130) await sleep(1100); ids.push(await pray(seats[i < 60 ? 0 : i < 100 ? 1 : 2], asks[i % asks.length])); }   // the first and the last a second apart from the rest: their order is certain
  must(ids.length === 131, '131 prayers sent');
  browser = await chromium.launch({ headless: true, args: ['--no-sandbox', '--disable-dev-shm-usage', '--ignore-gpu-blocklist', '--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader'] });
  const ctx = await browser.newContext({ viewport: { width: 1280, height: 860 }, deviceScaleFactor: 1, locale: 'en-US' });
  await ctx.addInitScript((n) => { try { localStorage.setItem('sim.dev', n); } catch { /* none */ } }, MAKER);
  const p = await ctx.newPage(), errors = []; p.on('pageerror', (e) => errors.push(String(e).slice(0, 200)));
  await p.goto(world + '#god', { waitUntil: 'domcontentloaded' });
  await p.locator('[data-god-open],[data-god-modal]').first().waitFor({ state: 'attached', timeout: 180_000 });
  must((await openGod(p, { timeout: 60_000 })).open, 'God Mode opens');
  const sec = p.locator('[data-prayers]'); await sec.waitFor({ timeout: 120_000 }).catch(async (e) => { await p.screenshot({ path: join(out, `${label}-stuck.png`) }); throw e; });
  const head = () => sec.locator('.gm-h').textContent(), rows = () => sec.locator('[data-prayer]').evaluateAll((l) => l.map((x) => x.getAttribute('data-prayer')));
  const shot = (n) => p.screenshot({ path: join(out, `${label}-${n}.png`) });
  const until = async (f, ms = 30_000) => { for (const end = Date.now() + ms; Date.now() < end; await sleep(200)) if (await f().catch(() => false)) return true; return false; };
  const inView = (sel) => p.evaluate((q) => { const b = document.querySelector(q)?.getBoundingClientRect(), v = document.querySelector('.gm-scroll')?.getBoundingClientRect(); return !!b && !!v && b.top >= v.top - 1 && b.bottom <= v.bottom + 1; }, sel);
  must(await until(async () => (await sec.locator('[data-prayer] b').first().innerText()) !== 'A Soul', 90_000), 'the Souls are named');
  let r = await rows(); say('says', await head()); must(r.length === 100, 'a hundred rows', r.length); await shot('1-list');
  const full = page === 'new' && directory === 'new';
  must(r[0] === ids[directory === 'new' ? 130 : 0], directory === 'new' ? 'the newest is first' : 'the old directory gives the oldest first');
  if (page === 'new') must((await head()).includes(full ? '131 prayers waiting' : '100 or more prayers waiting'), 'how many wait', await head());
  must(await sec.locator('[data-put-aside]').count() === (full ? 100 : 0), '"Put aside" only where it works', await sec.locator('[data-put-aside]').count());
  // an answer, on every pairing of page and directory
  const first = r[0]; await sec.locator(`[data-answer="${first}"]`).click(); await sec.locator(`[data-answer-text="${first}"]`).fill('Yes, tomorrow.'); await sec.locator(`[data-answer-send="${first}"]`).click();
  must(await until(async () => !(await rows()).includes(first)), 'an answered prayer leaves the list');
  if (full) {
    must(await until(async () => (await head()).includes('130')), '130 wait after the answer', await head());
    const second = (await rows())[0]; await sec.locator(`[data-put-aside="${second}"]`).click();
    must(await until(async () => (await head()).includes('129') && await sec.locator('[data-put-back]').count() === 1), 'one put aside: 129 wait, with Undo', await head());
    must(await inView('[data-put-back]'), 'its Undo is in sight, where the prayer stood'); await shot('2-put-aside');
    await sec.locator('[data-put-back]').click(); must(await until(async () => (await head()).includes('130') && (await rows()).includes(second)), 'Undo brings it back', await head());
    await sec.locator('[data-prayers-more]').click();
    must(await until(async () => (await rows()).length === 30), 'More prayers: the other thirty', (await rows()).length); must(await inView('.gm-prayers .gm-h'), 'and their top is in sight'); await shot('3-more');
    await sec.locator('[data-prayers-newest]').click(); must(await until(async () => (await rows()).length === 100), 'back to the newest');
    await p.setViewportSize({ width: 390, height: 844 }); await sleep(1500); await sec.evaluate((e) => e.scrollIntoView({ block: 'start' })).catch(() => {}); await shot('4-phone'); await p.setViewportSize({ width: 1280, height: 860 });
    // the directory this run started stands still: the list cannot be read
    const pid = execFileSync('pgrep', ['-f', `directoryd --listen ${new URL(stack.world.directory).host}`], { encoding: 'utf8' }).trim().split('\n')[0];
    process.kill(Number(pid), 'SIGSTOP');
    try { must(await until(async () => await sec.locator('[data-prayers-unread]').count() === 1, 60_000), 'a list that cannot be read is said', await sec.locator('[data-prayers-unread]').innerText().catch(() => null)); await sec.evaluate((e) => e.scrollIntoView({ block: 'start' })).catch(() => {}); await shot('5-unread'); }
    finally { process.kill(Number(pid), 'SIGCONT'); }
    must(await until(async () => await sec.locator('[data-prayers-unread]').count() === 0, 60_000), 'and gone when it can be read again');
  }
  must(errors.length === 0, 'no page error', errors);
} catch (e) { must(false, 'the run', String(e?.stack ?? e).slice(0, 900)); }
finally { await browser?.close().catch(() => {}); for (const s of seats) await s.quit().catch(() => {}); await god?.quit().catch(() => {}); await stack.stop(); }
process.exit(process.exitCode ?? 0);
