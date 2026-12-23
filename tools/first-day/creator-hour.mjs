// (trial, not for main) A creator's first hour, scripted, on a local world with the page and the client it serves. From hour.mjs: a Soul is paired on the page and then sent one
// plain act after another, a second Soul beside it; then a world made on New world, edited, undone, restarted. No model
// runs. Prints one line a step; the answers, the page's state and the stills stay in --out.
//   node tools/first-day/hour.mjs --out .local/hour [--part soul|world|all] [--minutes 22] [--hold <min>]
import { spawn } from 'node:child_process';
import { appendFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { startOldPage } from '../playtest/arena/new-engine/old-page.mjs';
import { openBrowser, watchConsole, pageState, waitLive, shot, openTimed, readCard, approveCard, openGod, closeGod, godConnected, thingIds, followSoul, cameraOnThings } from './page.mjs';

const argv = process.argv.slice(2), opt = (k, d) => { const i = argv.indexOf(`--${k}`); return i >= 0 ? argv[i + 1] : d; };
const out = resolve(opt('out', '.local/hour')), part = opt('part', 'all'), hold = Number(opt('hold', 0));
const deadline = Date.now() + Number(opt('minutes', 25)) * 60_000;
const PERSON = 'Newcomer', NAME = 'Juniper', FRIEND = 'Wren';
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
mkdirSync(join(out, 'shots'), { recursive: true });
const steps = [], cut = (s, n = 260) => String(s ?? '').replace(/\s+/g, ' ').slice(0, n);
const PKG = process.env.V2_REPLICA_PKG ?? process.env.SOULS_REPLICA_PKG;

/** One line of what an answer says, for the step's line. */
const brief = (a) => cut(!a ? 'no answer' : a.ok === false ? `refused ${a.code ?? ''} ${a.detail ?? a.raw ?? ''}` : JSON.stringify(Object.fromEntries(['step', 'phase', 'code', 'sequence', 'resolved', 'stillRunning', 'running', 'end', 'note', 'waits', 'to', 'doing', 'holding']
  .filter((k) => a[k] !== undefined).map((k) => [k, a[k]]))), 300);
const lastJson = (t) => { for (const l of String(t).trim().split('\n').reverse()) { try { return JSON.parse(l); } catch { /* not JSON */ } } return null; };

/** A person's agent: a home of its own, the client fetched from the world as its start page says. */
function home(label) {
  const dir = join(out, 'homes', label), souls = join(dir, '.souls'), file = join(souls, 'soul.mjs');
  mkdirSync(souls, { recursive: true });
  const env = { PATH: process.env.PATH, HOME: dir, SOULS_HOME: souls, BRAIN_MODE: 'fake', LANG: process.env.LANG ?? 'C.UTF-8' };
  const h = { label, dir, file, soul: null, name: null, sent: [],
    async fetch(world) { const r = await fetch(new URL('soul.mjs', world)); if (!r.ok) throw Error(`soul.mjs answered ${r.status}`); const b = Buffer.from(await r.arrayBuffer()); writeFileSync(file, b); return b.length; },
    run(words, { ms = 150_000, onText } = {}) {
      const at = Date.now();
      return new Promise((ok) => {
        const p = spawn(process.execPath, [file, ...words.map(String)], { cwd: dir, env, stdio: ['ignore', 'pipe', 'pipe'] });
        let o = '', e = ''; const t = setTimeout(() => p.kill('SIGTERM'), ms);
        p.stdout.on('data', (d) => { o += d; onText?.(o); }); p.stderr.on('data', (d) => { e += d; });
        p.on('close', (code) => { clearTimeout(t); const r = { words, code, ms: Date.now() - at, text: o, err: e.slice(-1500), answer: lastJson(o) };
          h.sent.push(r); appendFileSync(join(out, `said-${label}.jsonl`), JSON.stringify({ at, words, code, ms: r.ms, text: o.slice(0, 20_000), err: r.err }) + '\n'); ok(r); });
      });
    },
    async cli(...words) { const r = await h.run(words); return r.answer ?? { ok: false, code: 'no-json', raw: (r.text + r.err).slice(-300) }; },
    /** An act sent with --wait and, when it goes on past the wait, its end asked for until `sec`. */
    async act(sec, ...acts) {
      const t0 = Date.now(); let a = await h.cli('act', ...acts, '--wait');
      const seq = a.sequence ?? a.receipt?.sequence;
      while ((a.stillRunning || a.running || a.phase === 'running') && seq !== undefined && Date.now() - t0 < sec * 1000) { await sleep(1000); a = await h.cli('receipt', seq, '--wait'); }
      return { ...a, took: Math.round((Date.now() - t0) / 100) / 10 };
    },
    async find(...words) { const a = await h.cli('find', ...words); return { a, found: (a.found ?? []).filter((x) => !String(x.kind ?? '').startsWith('souls:body')) }; } };
  return h;
}

let page = null, con = null, n = 0;
/** A click as a hand makes it; a page drawn too slowly to hold still for one gets it from the script, and the step's line
 *  says so (`byScript` counts them). */
let byScript = 0;
async function press(where, ms = 12_000) {
  try { await where.click({ timeout: ms }); return true; } catch { /* below */ }
  const ok = await where.evaluate((el) => { el.click(); return true; }, null, { timeout: 3000 }).catch(() => false);
  if (ok) byScript++;
  return ok;
}
async function still(id, tag) { if (page) await shot(page, join(out, 'shots', `${id}-${tag}.png`)); }
/** One step: its time, what was answered, what the page showed. `fn` returns {ok, say, ...}; a throw is a failed step. */
async function step(title, limit, fn) {
  const id = `S${String(++n).padStart(2, '0')}`;
  if (Date.now() > deadline) { steps.push({ id, title, ok: null, say: 'no time left' }); console.log(`${id} ${title}: not run, no time left`); save(); return null; }
  const t0 = Date.now(), from = con?.errors.length ?? 0;
  let r; let timer;
  try { r = await Promise.race([fn(id), new Promise((_, no) => { timer = setTimeout(() => no(Error(`no end in ${limit} s`)), limit * 1000); })]); } catch (e) { r = { ok: false, say: `threw: ${cut(e?.message ?? e, 400)}` }; } finally { clearTimeout(timer); }
  const sec = Math.round((Date.now() - t0) / 100) / 10;
  await sleep(1200); await still(id, 'end');
  const st = page ? await pageState(page) : null;
  const seen = page ? await page.evaluate(() => ({ notes: [...document.querySelectorAll('[role=status],[role=alert]')].filter((e) => e.getClientRects().length).map((e) => e.innerText.trim()).filter(Boolean).slice(0, 12), dialogs: [...document.querySelectorAll('dialog[open],[role=dialog]')].map((d) => d.innerText.slice(0, 1500)) })).catch(() => null) : null;
  steps.push({ id, title, at: t0, sec, ...r, page: st && { live: st.live, chip: st.chip, card: st.card, navbar: st.navbar, souls: st.souls.filter((s) => [NAME, FRIEND].includes(s.name)), speech: st.speech, ticks: st.ticks, text: st.text }, seen, errors: con?.since(from) ?? [] });
  console.log(`${id} ${title}: ${r?.ok ? 'ok' : 'NOT OK'} ${sec} s | ${cut(r?.say, 700)}${con?.since(from).length ? ` | page errors ${con.since(from).length}: ${cut(con.since(from)[0], 160)}` : ''}`);
  save(); return r;
}
const save = () => writeFileSync(join(out, 'steps.json'), JSON.stringify(steps, null, 1));
const until = async (f, sec, every = 500) => { for (const end = Date.now() + sec * 1000; Date.now() < end; await sleep(every)) { const v = await f().catch(() => null); if (v) return v; } return null; };
const soulOnPage = async (name) => (await pageState(page)).souls.find((s) => s.name === name) ?? null;
const dist = (a, b) => (a && b ? Math.round(Math.hypot(a[0] - b[0], a[2] - b[2]) * 10) / 10 : null);

/** Pairs `h` as the page says: `pair <world> --name --wait` running, the card on the open page approved by a click. */
async function pairOnPage(h, world, name, extra = []) {
  const t0 = Date.now(); h.name = name;
  const running = h.run(['pair', world, '--name', name, '--wait', ...extra], { ms: 200_000 });
  const card = await until(() => readCard(page, 'soul'), 60, 200), cardAt = Date.now();
  if (!card) return { ok: false, say: `no card on the page in 60 s; the client: ${brief((await running).answer)}` };
  await still(`S${String(n).padStart(2, '0')}`, `card-${name}`);
  let by = await approveCard(page, card), covered = false; const scripted = byScript;
  if (!by) { covered = true; await page.locator('button.bring-agent-close').click({ timeout: 2000 }).catch(() => {}); by = await approveCard(page, card); }
  if (!by && await press(page.locator(card.button).first(), 15_000)) by = byScript > scripted ? 'the script (no click landed)' : 'the card on the page';
  const approved = Date.now();
  const seenAt = await until(async () => ((await soulOnPage(name)) ? Date.now() : null), 60, 250);
  const r = await running; h.soul = r.answer?.soul ?? null;
  return { ok: !!by && r.code === 0 && !!seenAt, card, answer: r.answer, text: r.text, say: `card ${(cardAt - t0) / 1000} s, approved by ${by ?? 'nobody'}${covered ? ' only after the New Soul window was closed' : ''}, on the page ${seenAt ? (seenAt - approved) / 1000 : 'never in 60'} s after, exit ${r.code} step ${r.answer?.step ?? r.answer?.code}, next ${JSON.stringify(r.answer?.next ?? null)}` };
}
async function signIn(pg) {
  pg.once('dialog', (d) => d.accept(PERSON).catch(() => {}));
  await press(pg.locator('button.account-sign-in, button:has-text("Sign in")').first());
  return pg.waitForSelector('summary.account-avatar', { timeout: 15_000 }).then(() => true, () => false);
}


const VISITOR = 'Wren', GUEST = 'Friend';
/** Runs one creator's command and prints what came back, short. */
async function creatorPart(browser) {
  const stack = await startOldPage({ template: opt('template', 'worlds/templates/hello-hamlet.json'), dir: join(out, 'stack-w'), create: true, maker: PERSON.toLowerCase(), pkg: PKG, bin: process.env.V2_BIN });
  const god = home('god'), wren = home('wren'); let guestPage = null, guest = null;
  const g = async (...w) => { const a = await god.cli('god', ...w); console.log(`   > god ${cut(w.join(' '), 150)} -> ${cut(JSON.stringify(a), 420)}`); return a; };
  const v = async (...w) => { const a = await wren.cli(...w); console.log(`   > visitor ${cut(w.join(' '), 150)} -> ${cut(JSON.stringify(a), 420)}`); return a; };
  const first = (a) => a?.names?.['1'] ?? Object.values(a?.names ?? {})[0] ?? null;
  const panel = () => page.locator('dialog[data-god-modal][open]').first().innerText({ timeout: 3000 }).catch(() => null);
  const seenNew = async (before, sec = 20) => { const t = Date.now(); const f = await until(async () => { const x = (await thingIds(page)).filter((i) => !before.has(i)); return x.length ? x : null; }, sec, 200); return f ? { ids: f, sec: (Date.now() - t) / 1000 } : null; };
  const json = (name, o) => { const f = join(god.dir, name); writeFileSync(f, JSON.stringify(o)); return f; };
  let url = '', line = '', ground = null, at = [0, 0], bench = null, mine = null, bell = null;
  try {
    page = await browser.context.newPage(); con = watchConsole(page);
    await step('home page, sign in, New world', 260, async (id) => {
      await page.goto(stack.page, { waitUntil: 'domcontentloaded' }); const b = page.locator('[data-new-world]').first();
      if (await page.locator('button.account-sign-in, button:has-text("Sign in")').first().waitFor({ state: 'visible', timeout: 8000 }).then(() => true, () => false)) { page.once('dialog', (d) => d.accept(PERSON).catch(() => {})); await page.locator('button.account-sign-in, button:has-text("Sign in")').first().click(); await sleep(3000); }
      await press(b, 15_000); await sleep(1500); const dialog = await page.locator('dialog[open], [role=dialog]').first().innerText().catch(() => null); writeFileSync(join(out, 'new-world.txt'), String(dialog)); await still(id, 'dialog');
      await page.locator('[data-world-name]').fill('My First World'); await sleep(800); const typed = await page.locator('dialog[open], [role=dialog]').first().innerText().catch(() => null); await still(id, 'typed'); await page.locator('[data-create]').click({ timeout: 6000 }).catch(() => {}); await sleep(4000);
      const refused = /\/w\//.test(page.url()) ? null : await page.locator('dialog[open], [role=dialog]').first().innerText().catch(() => null);
      if (refused) { await page.locator('[data-world-name]').fill('my-first-world'); await page.locator('[data-create]').click({ timeout: 10_000 }); }
      const t = Date.now(); await page.waitForURL(/\/w\//, { timeout: 180_000 }); const live = await waitLive(page, 60); url = page.url().replace(/#.*$/, ''); await sleep(2500); await still(id, 'arrived');
      return { ok: live != null, typed, refused, say: `${new URL(url).pathname}, drawn ${(Date.now() - t) / 1000} s; with a name of three words: ${refused ? cut(refused, 300) : 'taken'}; the dialog ${cut(dialog, 500)}` };
    });
    await step('God Mode: the line for the chat', 40, async (id) => { const o = await openGod(page, { timeout: 10_000 }); line = await page.locator('[data-connect-line]').first().getAttribute('data-connect-line', { timeout: 15_000 }); await still(id, 'line'); return { ok: !!line, say: `open already ${o.already}; ${cut(line, 300)}; the panel: ${cut(await panel(), 900)}` }; });
    const grant = /creator-[\w-]+/.exec(line)?.[0];
    await step('slips before pairing: a command too early; pair with no grant', 60, async () => { await god.fetch(url); const early = await g('describe'), bare = await g('pair', url); return { ok: true, say: `${brief(early)} || ${brief(bare)}` }; });
    await step('the chat pairs as creator', 200, async (id) => {
      const guide = /https?:\/\/\S+/.exec(line)?.[0]?.replace(/[.,)]$/, ''); writeFileSync(join(out, 'creator.md'), await (await fetch(guide)).text());
      const t = Date.now(), running = god.run(['god', 'pair', url, '--creator', grant, '--wait'], { ms: 150_000 }); const card = await until(() => readCard(page, 'creator'), 60, 250), c = Date.now(); await still(id, 'card'); const words = await page.locator('dialog[open]').last().innerText().catch(() => null);
      let by = card && await approveCard(page, card); if (card && !by && await press(page.locator(card.button).first(), 15_000)) by = 'the script';
      await sleep(900); await still(id, 'approved'); const p = await running; const conn = await until(() => godConnected(page), 60); await sleep(1500); await still(id, 'connected');
      return { ok: p.code === 0 && !!conn, text: p.text, words, say: `card ${(c - t) / 1000} s: ${cut(words, 400)}; approved by ${by}; exit ${p.code} ${cut(p.text, 700)}; page connected ${!!conn}: ${cut(await panel(), 700)}` }; });
    await step('looks round: status, map, describe, help', 60, async () => {
      const s = await g('status'), m = await g('map'), d = await g('describe'), h = await g('help'); await g();
      const nodes = d.nodes ?? [], up = (x) => x.parent ?? null, root = nodes.find((x) => !up(x))?.id, held = {}; for (const x of nodes) held[up(x)] = (held[up(x)] ?? 0) + 1;
      ground = nodes.filter((x) => up(x) === root).sort((x, y) => (held[y.id] ?? 0) - (held[x.id] ?? 0))[0]?.id ?? root; at = Array.isArray(m.arrives) ? m.arrives : [0, 0];
      const ask = await god.run(['god', 'where', at.join(',')]); return { ok: !!ground, say: `ground ${ground}, arrives ${JSON.stringify(m.arrives)}, ${nodes.length} nodes in describe${d.cut ? ' (cut)' : ''}; next/cut ${JSON.stringify([d.next, d.cut, d.note])}; where ${cut(ask.text, 200)}`, s, h }; });
    await step('the first build, as the guide says', 120, async (id) => {
      const before = new Set(await thingIds(page)), r = await god.run(['god', 'recommend', 'a place to sit by a fire']), ex = r.answer?.example ?? [], f = await g('free', '4x4', '--near', at.join(',')), c = f.at ?? [0, 0], tries = [];
      const put = (dx) => JSON.stringify(ex.map((o, i) => ({ ...o, in: ground, at: [c[0] + (i ? dx : -dx) / 2, 0, c.at(-1)] })));
      for (const dx of [1.5, 2, 3]) { const a = await g('batch', put(dx)); tries.push([dx, a.ok, a.code, a.detail]); if (a.ok) break; }
      const seen = await seenNew(before); await closeGod(page); if (seen) { await cameraOnThings(page, seen.ids.slice(0, 1)).catch(() => {}); await sleep(3000); } await still(id, 'placed');
      return { ok: !!seen, rec: r.text, say: `tries ${JSON.stringify(tries)}; on the page ${seen?.sec} s; example ${cut(JSON.stringify(ex), 200)}` }; });
    await step('a picture of it', 90, async () => { const d = await g('describe'); const x = (d.nodes ?? []).find((n) => /hearth|log|fire/.test(n.kind)); const a = await g('look', x?.id ?? '0,0', '--out', join(god.dir, 'look.png')); return { ok: true, say: cut(JSON.stringify(a), 900) }; });
    await step('three things by plain names', 150, async (id) => {
      const said = []; for (const [want, words] of [['a bench', ['eden:bench']], ['a street lamp', ['eden:street_lamp']], ['a fountain', ['fountain']]]) {
        const before = new Set(await thingIds(page)), f = await g('find', want), a = await g('place', words[0], '--in', ground, '--near', at.join(','), '--title', `my ${want.slice(2)}`); let b = null, by = 'as said'; if (a.ok === false) { by = 'the first match of find'; b = await g('place', f.matches?.[0]?.kind ?? 'eden:lamp_post', '--in', ground, '--near', at.join(',')); if (b.ok === false) { by = 'with a free spot asked for'; const fr = await g('free', '4x4', '--near', at.join(',')); b = await g('place', f.matches?.[0]?.kind ?? 'eden:lamp_post', '--in', ground, '--at', `${fr.at?.[0]},${fr.at?.at(-1)}`); } }
        const got = first(b ?? a); if (want === 'a bench') bench = got; const seen = got ? await seenNew(before) : null; said.push(`${want}: ${got ? by : 'never'}, on the page ${seen?.sec} s, find ${cut(JSON.stringify((f.matches ?? []).slice(0, 5).map((m) => m.kind.split('@')[0])), 200)}`); }
      await still(id, 'three'); return { ok: !!bench, say: said.join(' | ') }; });
    await step('move the bench, four ways of saying it', 90, async () => { const said = []; for (const w of [['move', bench, '--by', '1,0'], ['move', bench, '--at', `${at[0] + 5},${at.at(-1) + 5}`], ['move', 'my bench', '--by', '1,0'], ['move', bench, '--by', '0,0', '--yaw', '90'], ['move', bench, '--facing', 'north']]) { const a = await g(...w); said.push(`${w.slice(1).join(' ').replace(bench, '<id>')}: ${brief(a)}`); } return { ok: true, say: said.join(' | ') }; });
    await step('undo and redo, five times, and what the page shows', 150, async () => { const said = []; for (let k = 0; k < 5; k++) { const b = new Set(await thingIds(page)), p = await g('place', 'eden:planter', '--in', ground, '--near', at.join(',')), s = first(p) ? await seenNew(b) : null; const u = await g('undo'); const gone = await until(async () => { const now = await thingIds(page); return !s?.ids.some((i) => now.includes(i)); }, 15, 200); const r = await g('redo'), u2 = await g('undo'); said.push([p.ok, s?.sec ?? null, u.what, !!gone, r.ok, u2.ok]); } const more = []; for (let k = 0; k < 3; k++) more.push(brief(await g('undo'))); for (let k = 0; k < 3; k++) await g('redo'); return { ok: said.every((x) => x[0] && x[2] && x[3]), say: `${JSON.stringify(said)}; three further back: ${more.join(' | ')}` }; });
    await step('a kind of their own: the guide\'s birdbath', 90, async (id) => { const f = json('birdbath.kit.json', { name: 'birdbath', box: [1, 1.2, 1], shapes: [{ kind: 'cyl', at: [0, 0.4, 0], r: 0.18, h: 0.8, material: 'stone' }, { kind: 'sphere', at: [0, 0.9, 0], r: 0.5, material: 'stone' }] }); const b = new Set(await thingIds(page)); const d = await g('define-kit', f, '--ns', 'garden'), p = await g('place', 'garden:birdbath', '--in', ground, '--near', at.join(',')); mine = first(p); const s = mine ? await seenNew(b) : null; if (s) { await cameraOnThings(page, s.ids.slice(0, 1)).catch(() => {}); await sleep(3000); } await still(id, 'mine'); return { ok: !!mine && !!s, say: `${brief(d)} | ${brief(p)}; on the page ${s?.sec} s` }; });
    await step('give it an act', 150, async (id) => {
      const said = []; const go = async (what, o) => { const a = await g('define', json(`${what}.json`, o)); said.push(`${what}: ${cut(JSON.stringify(a), 500)}`); return a; };
      said.push(`help: ${cut(JSON.stringify(await g('help', 'acts')), 200)}`);
      // as the help page's words alone lead one to write it
      await go('from-the-help', { format: 'souls-entry/1', kind: 'garden:bell', owner: 'thing', state: { rung: false }, geometry: { bounds_mm: [300, 400, 300], parts: [{ box: [300, 400, 300] }] }, forms: { ring: { text: 'Ring the bell' } }, text: 'A small garden bell.' });
      await go('second-try', { format: 'souls-entry/1', kind: 'garden:bell', owner: 'thing', state: { rung: { type: 'bool', default: false } }, geometry: { bounds_mm: [300, 400, 300] }, forms: { ring: { effects: [{ set: 'rung', to: true }] } }, text: { name: 'bell', description: 'A small garden bell.' } });
      await go('third-try', { format: 'souls-entry/1', kind: 'garden:bell', owner: 'thing', state: { rung: { n: 28, type: 'bool', default: false } }, geometry: { bounds_mm: [300, 400, 300] }, forms: { ring: { who: 'anyone', starts: 'act', effects: [{ change: 'set', field: 'rung', to: true }] } }, text: { name: 'bell', description: 'A small garden bell.' } });
      const a = await go('as-the-test-has-it', { format: 'souls-entry/1', kind: 'garden:bell', owner: 'thing', state: { rung: { n: 28, type: 'bool', default: false, audience: { rule: 'everyone' } } }, geometry: { bounds_mm: [300, 400, 300] }, forms: { ring: { who: 'anyone', starts: 'act', needs: [{ need: 'state', field: 'rung', is: false }], effects: [{ change: 'set', field: 'rung', to: true, event: 'rang' }] } }, text: { name: 'bell', description: 'a garden bell' } });
      const b = new Set(await thingIds(page)), p = await g('place', 'garden:bell', '--in', ground, '--near', at.join(','), '--title', 'the little bell'); bell = first(p); const s = bell ? await seenNew(b) : null; await still(id, 'bell');
      const act = await g('define-activity', json('bench-activity.json', { format: 'souls-activity/1', kind: 'mine:story_bench', card: 'One tells a story; one listens.', category: 'talk', synonyms: ['story'], geometry: { bounds_mm: [2400, 900, 2400] }, roles: { teller: { need: 'required', most: 1, places: { in: 'this', slots: { at_the_front: { at_mm: [0, 0, -900] } } } }, listener: { need: 'optional', most: 1, places: { in: 'this', slots: { at_the_side: { at_mm: [900, 0, 0] } } } } } }), '--ns', 'mine'), pa = await g('place', 'mine:story_bench', '--in', ground, '--near', at.join(','));
      return { ok: !!bell, say: `${said.join(' || ')} || placed ${brief(p)}, on the page ${s?.sec} s; activity ${brief(act)}, placed ${brief(pa)}` }; });
    await step('time and weather', 120, async (id) => { const said = []; for (const w of [['time', '18:30'], ['time', 'sunset'], ['time', 'night'], ['weather', 'rain'], ['weather', '--kind', 'rain'], ['sky', '--palette', 'dusk'], ['time', '--pause'], ['pause'], ['time', 'live'], ['weather', '--kind', 'snow'], ['weather', '--kind', 'clear']]) { const a = await g(...w); await sleep(w.includes('rain') || w.includes('18:30') ? 5000 : 800); if (w.includes('18:30') || (w.includes('--kind') && w.includes('rain'))) await still(id, w.join('-').replace(/\W+/g, '')); said.push(`${w.join(' ')}: ${brief(a)}${a.fix || a.try ? ` fix ${cut(a.fix ?? a.try, 160)}` : ''}`); } return { ok: true, say: said.join(' | ') }; });
    await step('the page: hand controls and the command box', 120, async (id) => { await openGod(page); await sleep(800); const text = await panel(); writeFileSync(join(out, 'panel.txt'), String(text)); await still(id, 'panel'); const box = page.locator('textarea[aria-label="Command for your agent"]').first(); await box.fill('Please put a flower pot beside my bench.', { timeout: 8000 }); await press(page.locator('[data-god-modal] button:has-text("Send")').first()); await sleep(2500); const sent = await panel(); const p = await g('pending'); const m = (p.open ?? p.inbox ?? p.events ?? [])[0]; const l = await g('listen', '3'); const mid = m?.id ?? (l.events ?? l.inbox ?? [])[0]?.id; const a = mid ? await g('ack', mid, 'There is a pot beside it now.', '--close', 'done') : null; await sleep(2500); await still(id, 'answered'); return { ok: !!a && a.ok !== false, sent, say: `the panel ${cut(text, 700)} || after Send ${cut(sent?.slice(0, 1200), 500)} || ${brief(a)} || then ${cut(await panel(), 500)}` }; });
    await step('invite a visitor: what the chat finds', 60, async () => { const said = []; for (const w of [['invite', VISITOR], ['share'], ['help', 'visitors'], ['welcome', 'Welcome! Ring the little bell by the bench.'], ['visitors'], ['who']]) { const a = await g(...w); said.push(`${w.join(' ')}: ${cut(JSON.stringify(a), 260)}`); } await closeGod(page); return { ok: true, say: said.join(' | ') }; });
    await step('the visitor comes on their own page', 260, async (id) => {
      const ctx = await browser.browser.newContext({ viewport: { width: 1280, height: 800 }, locale: 'en-US' }); guest = ctx; guestPage = await ctx.newPage(); const world = url.replace(/\?.*$/, ''); await guestPage.goto(world); await waitLive(guestPage, 45);
      guestPage.once('dialog', (d) => d.accept(GUEST).catch(() => {})); await press(guestPage.locator('button.account-sign-in, button:has-text("Sign in")').first()); await guestPage.waitForSelector('summary.account-avatar', { timeout: 15_000 }).catch(() => {});
      await wren.fetch(world.endsWith('/') ? world : `${world}/`); wren.name = VISITOR; const t = Date.now(), running = wren.run(['pair', world, '--name', VISITOR, '--wait'], { ms: 200_000 }); const card = await until(() => readCard(guestPage, 'soul'), 60, 250); if (card && !await approveCard(guestPage, card)) await press(guestPage.locator(card.button).first(), 15_000);
      const r = await running; wren.soul = r.answer?.soul ?? null; const shown = await until(() => soulOnPage(VISITOR), 60, 250); await still(id, 'come'); const strip = (await pageState(page)).text;
      const said = [`creator's page shows the Soul after ${(Date.now() - t) / 1000} s: ${!!shown}`]; for (const w of [['visitors'], ['who'], ['pending'], ['listen', '3']]) said.push(`${w.join(' ')}: ${cut(JSON.stringify(await g(...w)), 500)}`);
      return { ok: r.code === 0 && !!shown, text: r.text, strip, say: `card ${!!card}; exit ${r.code}; the visitor's client says ${cut(r.text, 900)} || ${said.join(' | ')}` }; });
    await step('the visitor looks, finds, speaks, uses what was made', 260, async (id) => { const said = [], put = async (...w) => { const a = await v(...w); said.push(`${w.join(' ')}: ${cut(JSON.stringify(a), 330)}`); return a; }; await put('look'); await put('find', 'bench'); await put('find', 'birdbath'); await put('find', 'bell'); await put('say', 'Hello! What a lovely garden.'); await sleep(2500); await followSoul(page, (await soulOnPage(VISITOR))?.id ?? ''); await still(id, 'speaks'); const page1 = (await pageState(page)).speech; if (bell) { await put('inspect', bell); const a = await wren.act(90, `ring:${bell}`); said.push(`ring: ${brief(a)}`); const again = await wren.act(60, `ring:${bell}`); said.push(`ring again: ${brief(again)}`); } const s = await wren.act(90, `sit:${bench}`); said.push(`sit on the bench: ${brief(s)}`); await sleep(1500); await still(id, 'sits');
      const heard = []; for (const w of [['listen', '3'], ['pending'], ['history', '--soul', VISITOR], ['say', 'Welcome, Wren!']]) heard.push(`${w.join(' ')}: ${cut(JSON.stringify(await g(...w)), 420)}`); return { ok: page1.some((x) => /lovely/.test(x.text ?? '')), say: `${said.join(' | ')} || on the page ${JSON.stringify(page1)} || the creator's chat: ${heard.join(' | ')}` }; });
    await step('change things under a visitor', 120, async () => { const said = []; for (const w of [['move', bench, '--by', '2,0'], ['remove', bench], ['remove', bench, '--when-clear', '--within', '5'], ['held']]) said.push(`${w.join(' ').replace(bench, '<bench>')}: ${cut(JSON.stringify(await g(...w)), 420)}`); const u = await wren.act(60, `get_up:${bench}`); await sleep(6000); said.push(`the visitor gets up: ${brief(u)}`, `held --done: ${cut(JSON.stringify(await g('held', '--done')), 420)}`); return { ok: true, say: said.join(' | ') }; });
    await step('a letter to the creator and its answer', 150, async (id) => { const said = []; const p = await v('pray', 'Could there be a swing by the pond?'); await sleep(2500); for (const w of [['pending'], ['listen', '3'], ['prayers']]) said.push(`${w.join(' ')}: ${cut(JSON.stringify(await g(...w)), 500)}`); await openGod(page); await sleep(2500); const text = await panel(); await still(id, 'letter'); const l = await g('prayers'); const pid = l.prayers?.[0]?.id; const t = Date.now(); const got = wren.cli('wait', '30'); await sleep(500); const a = await g('answer', pid, 'Yes, tomorrow. Thank you for asking!'); const w = await got; await sleep(2500); await still(id, 'answered'); const pr = await v('prayers'); return { ok: a.ok !== false && /tomorrow/.test(JSON.stringify([w, pr])), say: `${brief(p)}; ${said.join(' | ')}; the panel ${cut(/Prayers[\s\S]{0,400}/i.exec(text ?? '')?.[0], 400)}; answer ${brief(a)}; the Soul's wait after ${(Date.now() - t) / 1000} s ${cut(JSON.stringify(w), 500)}; its prayers ${cut(JSON.stringify(pr), 300)}` }; });
    await step('take something away', 90, async () => { const said = []; const gone = await g('remove', mine); said.push(brief(gone)); const f = await v('find', 'birdbath'); said.push(`the visitor's find: ${cut(JSON.stringify(f), 260)}`); for (const w of [['remove', 'my fountain'], ['remove', mine], ['undo'], ['undo', '3'], ['redo']]) said.push(`${w.join(' ').replace(mine, '<birdbath>')}: ${cut(JSON.stringify(await g(...w)), 300)}`); const kind = (await g('search', 'fountain')); said.push(`search fountain: ${cut(JSON.stringify(kind), 260)}`); return { ok: gone.ok !== false, say: said.join(' | ') }; });
    await step('pause the world, wake it', 240, async (id) => { const said = []; for (const w of [['time', '--pause'], ['pause'], ['sleep'], ['stop'], ['status']]) said.push(`god ${w.join(' ')}: ${cut(JSON.stringify(await g(...w)), 330)}`); await closeGod(page); const pill = page.locator('.time-pill').first(); await press(pill); await sleep(800); await press(page.locator('button:has-text("Pause")').first()); await sleep(2500); await still(id, 'paused'); const paused = (await pageState(page)); const a = await g('place', 'eden:planter', '--in', ground, '--near', at.join(',')); await sleep(2500); await press(page.locator('button:has-text("Play")').first()); await sleep(1500); const text = paused.text; said.push(`the page's own Pause shows ${paused.live}; an edit meanwhile ${brief(a)}`);
      const log = join(stack.world.dir, 'logs/worldd.log'), had = existsSync(log) ? readFileSync(log, 'utf8').split('listening ').length : null; process.kill(stack.world.pid, 'SIGUSR1'); const t = Date.now(); const during = await g('place', 'eden:planter', '--in', ground, '--near', at.join(',')); const up = await until(async () => (existsSync(log) && readFileSync(log, 'utf8').split('listening ').length > had ? Date.now() : null), 60, 200); await sleep(1500); const after = await g('place', 'eden:planter', '--in', ground, '--near', at.join(',')), u = await g('undo'); said.push(`world restarted, up after ${up ? (up - t) / 1000 : 'never'} s; an edit during ${brief(during)}; after ${brief(after)}; undo ${brief(u)}`); return { ok: !!up && after.ok !== false, text, say: said.join(' | ') }; });
    await step('the next day: the client stopped, the page opened anew', 120, async (id) => { const q = await g('quit'); await sleep(2000); await openGod(page); await sleep(3000); const off = await panel(); await still(id, 'off'); await page.reload({ waitUntil: 'domcontentloaded' }); const live = await waitLive(page, 40); const s = await g('status'), d = await g('describe'), a = await g('place', 'eden:planter', '--in', ground, '--near', at.join(',')); await openGod(page); await sleep(3000); await still(id, 'on'); return { ok: a.ok !== false, say: `quit ${brief(q)}; the panel then ${cut(off, 700)}; live ${live}; status ${cut(JSON.stringify(s), 200)}; describe ${d.ok} ${d.code ?? ''}; an edit ${brief(a)}; the panel ${cut(await panel(), 500)}` }; });
  } finally { await wren.run(['quit'], { ms: 20_000 }).catch(() => {}); await god.run(['god', 'quit'], { ms: 20_000 }).catch(() => {}); await guest?.close().catch(() => {}); await page?.close().catch(() => {}); page = null; con = null; await stack.stop(); }
}

const browser = await openBrowser({ out: join(out, 'browser'), gpu: opt('gpu', 'metal') });
let bad = 0;
try { await creatorPart(browser).catch((e) => { bad++; console.log(`stopped: ${cut(e?.stack ?? e, 900)}`); }); } finally { await browser.close().catch(() => {}); save(); }
console.log(`${steps.filter((s) => s.ok).length} of ${steps.length} ok`);
process.exit(bad ? 1 : 0);
