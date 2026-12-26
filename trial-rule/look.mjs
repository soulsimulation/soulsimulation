// Trial, never merged (#11040): one world of one's own, its page in a real browser: no line, a rule set, the line, a moment
// before it, the rule cleared, no line; and what its export, a copy of that file and an import into the copy say.
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, realpathSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { launchArgs, resolvePlaywright } from '../tools/playtest/lib/platform.mjs';
const REPO = process.cwd(), out = resolve('trial-rule/out'), root = realpathSync(mkdtempSync('/tmp/rule-')), wait = (ms) => new Promise((ok) => setTimeout(ok, ms));
mkdirSync(out, { recursive: true });
const RAIN = join(REPO, 'v2/addons/evening-rain/evening_rain.wasm'), LINE = 'The weather here comes from a rule of this world\'s creator: evening rain.';
const running = [];
async function up(...args) {
  const p = spawn('bash', [join(REPO, 'v2/tools/dev/run.sh'), ...args, '--page', '--client', process.env.CLIENT], { cwd: REPO, stdio: ['ignore', 'pipe', 'pipe'] }); p.said = ''; running.push(p);
  for (const s of [p.stdout, p.stderr]) s.on('data', (d) => { p.said += d; });
  while (!/^end /m.test(p.said)) { assert.ok(p.exitCode === null, p.said); await wait(200); }
  console.log(p.said); p.world = /^world (\S+)/m.exec(p.said)[1]; p.dir = /^god +(\S+)\/god /m.exec(p.said)[1]; return p;
}
const god = (p, ...w) => { const r = spawnSync(join(p.dir, 'god'), w, { encoding: 'utf8', timeout: 240_000 }); try { return JSON.parse(r.stdout.trim().split('\n').at(-1)); } catch { throw new Error(r.stdout + r.stderr); } };
const addon = (p, ...w) => { const r = spawnSync(join(process.env.V2_BIN, 'worldd'), ['addon', '--dir', join(p.dir, 'world'), ...w], { encoding: 'utf8' }); console.log(`addon ${w[0]}: ${r.stdout}${r.stderr}`); assert.equal(r.status, 0); return r.stdout; };
const again = async (p) => { const n = p.said.split('restarted worldd').length; p.kill('SIGUSR1'); for (const end = Date.now() + 90_000; p.said.split('restarted worldd').length === n; await wait(200)) assert.ok(Date.now() < end && p.exitCode === null, p.said.slice(-2000)); };
const right = (s) => console.log(`RIGHT ${s}`);
try {
  const p = await up('--copy', 'pond-village', '--dir', join(root, 'pond'), '--port', '7600');
  const pw = resolvePlaywright({ serverRoot: REPO }), browser = await pw.chromium.launch({ headless: true, args: launchArgs({ gpu: 'swiftshader' }).args });
  const errors = [];
  async function open(world) {
    const page = await browser.newPage({ viewport: { width: 1100, height: 700 } });
    page.on('pageerror', (e) => errors.push(String(e)));
    await page.goto(world); await page.locator('button.time-pill:not([disabled])').click({ timeout: 300_000 });
    await page.locator('.time-panel').waitFor({ timeout: 30_000 }); return page;
  }
  const line = (page) => page.locator('[data-weather-rule]'), shot = (page, name) => page.screenshot({ path: join(out, `${name}.png`), timeout: 120_000 });
  const until = async (page, n, ms) => { for (const end = Date.now() + ms; await line(page).count() !== n; await wait(500)) assert.ok(Date.now() < end, `${n} lines wanted, not in ${ms / 1000} s`); };
  const page = await open(p.world); await wait(5000);
  assert.equal(await line(page).count(), 0); await shot(page, '1-none'); right('a world without a rule: no line');
  await wait(65_000);
  addon(p, '--weather', RAIN); await again(p);
  await until(page, 1, 120_000); assert.equal(await line(page).textContent(), LINE); await shot(page, '2-rule'); right('the open page has the line after the world\'s restart');
  console.log('panel:', await page.locator('.time-panel').innerText());
  await page.locator('.time-line').press('Home');
  try { await until(page, 0, 90_000); await shot(page, '3-before'); right('a moment before the rule: no line'); } catch (e) { await shot(page, '3-before'); console.log(`WRONG a moment before the rule: ${e.message}`); process.exitCode = 1; }
  await page.close();
  await browser.newContext({ viewport: { width: 390, height: 780 } }).then(async (c) => { const m = await c.newPage(); await m.goto(p.world); await wait(60_000); await shot(m, '4-phone-closed').catch(() => {}); await c.close(); });
  const file = join(root, 'pond.json'), took = god(p, 'export', file);
  console.log(JSON.stringify(took)); assert.match(took.weather_rule, /"evening_rain", which is not in the file/); right('the export says so');
  const c = await up('--copy', file, '--port', '7700');
  const from = /^from .*$/m.exec(c.said)[0]; assert.match(from, /comes from a rule of its creator's, evening_rain, which no file brings/); right('the copy of the file says so');
  const told = /`worldd (addon [^`]*)`/.exec(from)[1]; console.log(told);
  assert.match(addon(c, '--state'), /weather: the core's own/);
  const other = await open(c.world); await wait(5000); assert.equal(await line(other).count(), 0); await shot(other, '5-copy'); right('the copy\'s page has no line');
  addon(c, '--weather', RAIN); await again(c); await until(other, 1, 120_000); right('and has it after the command it names'); await other.close();
  addon(c, '--clear'); await again(c);
  const into = god(c, 'import', file); console.log(JSON.stringify(into).slice(0, 1500)); assert.match(into.weather_rule, /"evening_rain", which did not come along/); right('the import says so');
  assert.equal('weather_rule' in god(c, 'export', join(root, 'c.json')), false); right('the export of a world without a rule says nothing');
  const last = await open(p.world); await until(last, 1, 60_000);
  addon(p, '--clear'); await again(p); await until(last, 0, 120_000); await shot(last, '6-cleared'); right('cleared: no line');
  console.log('page errors:', errors.length, errors.slice(0, 5));
  await browser.close();
} finally { for (const p of running) if (p.exitCode === null) p.kill('SIGTERM'); await wait(5000); }
