// A scripted hour on a local world with the page and the client it serves: a Soul is paired on the page and then sent one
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

let page = null, con = null, n = 0, keepWindow = false;
/** A click as a hand makes it; a page drawn too slowly to hold still for one gets it from the script, and the step's line
 *  says so (`byScript` counts them). */
let byScript = 0;
async function press(where, ms = 12_000) {
  try { await where.click({ timeout: ms }); return true; } catch { /* below */ }
  const ok = await where.evaluate((el) => { el.click(); return true; }, null, { timeout: 3000 }).catch(() => false);
  if (ok) byScript++;
  return ok;
}
async function still(id, tag) { if (page && !keepWindow) await shot(page, join(out, 'shots', `${id}-${tag}.png`)); }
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
  if (!by && keepWindow) by = await approveCard(page, card);
  if (!by && !keepWindow) { covered = true; await page.locator('button.bring-agent-close').click({ timeout: 2000 }).catch(() => {}); by = await approveCard(page, card); }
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

async function soulPart(browser) {
  let stack = await startOldPage({ template: 'worlds/templates/eden-2026.json', dir: join(out, 'stack'), pkg: PKG, bin: process.env.V2_BIN });
  const me = home('me'), friend = home('friend');
  try {
    page = await browser.context.newPage(); con = watchConsole(page);
    const world = stack.page, homePage = new URL('/', world).href;
    await step('open the home page', 40, async () => { const r = await openTimed(page, homePage, { sec: 15 }); return { ok: r.sec != null, say: `first change ${r.sec} s, status ${r.response?.status?.()}` }; });
    await step('open the world from the home page', 60, async () => { const link = page.locator('a[href*="/w/"]').first(); const has = await link.isVisible().catch(() => false); if (has) await link.click(); else await page.goto(world); const s = await waitLive(page, 45); await sleep(2500); return { ok: s != null && has, say: `link ${has}, live after ${s} s` }; });
    await step('sign in', 40, async () => { const ok = await signIn(page); await waitLive(page, 20); return { ok, say: ok ? 'the account menu shows' : 'still signed out' }; });
    let prompt = '';
    await step('New Soul, a name, the line to copy', 40, async () => {
      const hand = await press(page.locator('button.bring-agent-open, [data-menu="new-soul"]').first()); if (!hand) return { ok: false, say: 'New Soul could not be pressed' };
      await page.locator('section.bring-agent .bring-agent-name input').first().fill(NAME, { timeout: 10_000 });
      prompt = (await page.locator('p.bring-agent-prompt').first().innerText()).trim(); await still('S04', 'line');
      const text = await page.locator('section.bring-agent').first().innerText().catch(() => '');
      await press(page.locator('section.bring-agent button.primary').first());
      const url = /https?:\/\/\S+instructions\.md\S*/.exec(prompt)?.[0], r = url ? await fetch(url) : null, body = r ? await r.text() : '';
      writeFileSync(join(out, 'instructions.md'), body); writeFileSync(join(out, 'dialog.txt'), `${prompt}\n\n${text}`);
      return { ok: !!url && r.ok && prompt.includes(NAME), say: `${byScript ? `${byScript} clicks by the script; ` : ''}${prompt.length} characters, start page ${r?.status} ${body.length} bytes` };
    });
    await step('pair as the start page says', 240, async () => { const b = await me.fetch(world); const r = await pairOnPage(me, world, NAME); return { ...r, say: `client ${b} bytes; ${r.say}` }; });
    await step('the page after the pairing', 40, async () => { await sleep(4000); const s = await pageState(page), mine = s.souls.find((x) => x.name === NAME); return { ok: !!mine && s.navbar.some((x) => x?.includes(NAME)), say: `navbar ${JSON.stringify(s.navbar)}, card ${JSON.stringify(s.card)}, camera ${JSON.stringify(s.chip)}, ${NAME} ${mine?.state} ${mine?.doing}` }; });
    const first = me.sent.at(-1)?.answer;
    if (!me.soul && first?.ok === false) throw Error('nobody was paired: the rest of this part says nothing');
    await step('the first acts the client proposes', 240, async () => {
      const said = [];
      for (const c of (first?.next ?? []).slice(0, 5)) { const line = typeof c === 'string' ? c : c.act ?? c.try; if (!line) { said.push(cut(JSON.stringify(c), 120)); continue; }
        const words = [...String(line).replace(/^node \S*soul\.mjs /, '').matchAll(/"([^"]*)"|'([^']*)'|(\S+)/g)].map((m) => m[1] ?? m[2] ?? m[3]); const t = Date.now(), a = await me.cli(...words); said.push(`${words.join(' ')} -> ${brief(a)} ${(Date.now() - t) / 1000} s`); await still('S07', `act${said.length}`); }
      return { ok: said.length > 0 && !said.some((x) => /-> refused/.test(x)), say: said.join(' ; ') || `no next in ${cut(JSON.stringify(first), 300)}` };
    });
    await step('look, pending, help skill', 60, async () => { const l = await me.cli('look'), p = await me.cli('pending'), h = await me.run(['help', 'skill']); return { ok: l.ok !== false && p.ok !== false && h.code === 0, look: l, pending: p, say: `look ${brief(l)}; pending ${cut(JSON.stringify(p), 200)}; skill ${h.text.length} characters` }; });
    await step('a look of its own', 60, async () => { const a = await me.cli('look', 'set', 'casual'); await sleep(3000); return { ok: a.ok !== false, answer: a, say: brief(a) }; });
    await step('a first walk', 120, async () => { const b = (await soulOnPage(NAME))?.p; const f = await me.find('fountain'); const id = f.found[0]?.id; const a = await me.act(100, `walk:${id ?? 'fountain'}`); const e = (await soulOnPage(NAME))?.p; return { ok: a.ok !== false && a.phase !== 'refused' && dist(b, e) > 1.5, answer: a, say: `${cut(JSON.stringify(f.found[0]), 160)}; ${brief(a)}; ${dist(b, e)} m on the page` }; });
    await step('a second Soul comes', 240, async () => { await friend.fetch(world); const r = await pairOnPage(friend, world, FRIEND); await friend.cli('stream', 'stop'); return r; });
    await step('the second walks to the first', 180, async () => { const a = await friend.act(170, `walk:${NAME}`); await sleep(1500); const d = dist((await soulOnPage(NAME))?.p, (await soulOnPage(FRIEND))?.p); return { ok: d != null && d < 4, say: `${brief(a)}; ${a.took} s; ${d} m apart` }; });
    await step('speak and be answered', 90, async (id) => {
      const a = await me.cli('say', '--to', FRIEND, `Hello ${FRIEND}, I am new here.`); await sleep(2000); await still(id, 'said');
      const heard = await friend.cli('pending'); const heard2 = await friend.cli('look');
      const b = await friend.cli('say', '--to', NAME, `Welcome, ${NAME}. Shall we sit down?`); await sleep(2500);
      const back = await me.cli('look'); const st = await pageState(page);
      return { ok: a.ok !== false && b.ok !== false && st.speech.some((x) => x.text?.includes('Welcome')) && JSON.stringify(back).includes('Welcome'), heard, heard2, back, say: `${brief(a)}; ${brief(b)}; page heard ${JSON.stringify(st.speech.slice(-3).map((x) => [x.who, x.text]))}; told in its look: ${JSON.stringify(heard2).includes('I am new here')} and ${JSON.stringify(back).includes('Welcome')}` };
    });
    await step('sit on a bench', 150, async () => { const f = await me.find('a', 'free', 'bench'); const ids = f.found.slice(0, 4).map((x) => `sit:${x.id}`); const a = await me.act(130, ...ids); await sleep(1500); const s = await soulOnPage(NAME); return { ok: a.ok !== false && a.phase !== 'refused' && s?.doing === 'sitting', answer: a, say: `${brief(a)}; the page: ${s?.doing} ${s?.state} seat ${s?.seatHeight}` }; });
    await step('the owner writes on the card', 90, async (id) => {
      await followSoul(page, me.soul ?? ''); const s = await pageState(page); const mine = s.souls.find((x) => x.name === NAME); if (mine && !s.card) await followSoul(page, mine.id);
      const box = page.locator('.agent-message-form input').first(); await box.fill('Please wave to Wren.', { timeout: 10_000 }); await box.press('Enter'); await sleep(2000); await still(id, 'sent');
      const p = await until(async () => { const x = await me.cli('pending'); return JSON.stringify(x).includes('wave to Wren') ? x : null; }, 30, 1000);
      const mid = JSON.stringify(p ?? '').match(/"id":"([^"]+)"[^{}]*wave to Wren|wave to Wren[^{}]*"id":"([^"]+)"/); const msg = mid?.[1] ?? mid?.[2];
      const a = msg ? await me.cli('act', 'wave', '--for', msg, '--wait') : null; await sleep(3000);
      const line = await page.locator('.agent-message-receipt').first().innerText().catch(() => null);
      return { ok: !!p && a?.ok !== false && !!a, pending: p, say: `message ${msg}; ${brief(a)}; the card: ${line}` };
    });
    await step('client ended and started again', 120, async (id) => {
      const before = await me.cli('look'); const b = (await soulOnPage(NAME))?.p; const q = await me.cli('quit'); await sleep(6000); await still(id, 'ended'); const gone = await soulOnPage(NAME), card = (await pageState(page)).card;
      const t = Date.now(); const s = await me.cli('look'); const took = (Date.now() - t) / 1000; const e = (await soulOnPage(NAME))?.p;
      return { ok: q.ok !== false && s.ok !== false && dist(b, e) < 1, before, after: s, say: `quit ${brief(q)}; ended the page showed ${gone ? `${gone.doing} ${gone.state}` : 'no Soul'}, card ${JSON.stringify(card)}; again after ${took} s ${brief(s)}; moved ${dist(b, e)} m` };
    });
    let held = null, table = null;
    /** The acts a thing offers now, as inspect gives them, that start with one of `verbs`. */
    const offers = async (h, id, verbs) => { const i = await h.cli('inspect', id); return { i, acts: [...new Set([...JSON.stringify(i.offers ?? i.acts ?? i).matchAll(new RegExp(`"((?:${verbs}):[^"]+)"`, 'g'))].map((m) => m[1]))] }; };
    const went = (a) => a && a.ok !== false && a.phase !== 'refused';
    await step('take something', 260, async () => {
      const f = await me.find('cup'), said = []; let a = null, i = null;
      for (const x of f.found.slice(0, 5)) {
        const o = await offers(me, x.id, 'take|pick_up|drink'); i = o.i; const verb = o.acts.find((w) => /^(take|pick_up):/.test(w)) ?? `pick_up:${x.id}`;
        a = await me.act(120, ...verb.split(' ')); said.push(`${x.name ?? x.kind}: ${o.acts.length ? o.acts.map((w) => w.split(':')[0]).join(',') : 'offers none of them'} -> ${brief(a)} ${a.took} s`); if (went(a)) { held = x; break; }
      }
      const l = await me.cli('look'); await sleep(1000); const s = await soulOnPage(NAME);
      return { ok: !!held && JSON.stringify(l.holding ?? null).length > 6, answer: a, inspect: i, look: l, say: `${f.found.length} found; ${said.join(' ; ')}; holding ${cut(JSON.stringify(l.holding), 200)}; on the page prop ${cut(JSON.stringify(s?.prop), 100)}` };
    });
    await step('set it down on a table', 260, async () => {
      const l0 = await me.cli('look'), id = JSON.stringify(l0.holding ?? null).match(/[0-9a-f]{32}-\d+/)?.[0] ?? held?.id; if (!held) return { ok: false, say: 'nothing held' };
      const f = await me.find('table'), said = [];
      for (const x of f.found.slice(0, 4)) {
        const o = await offers(me, x.id, 'put|put_down|set_down|place'), w = await me.act(90, `walk:${x.id}`); const a = await me.cli('set-down', id, 'next_to', x.id, '--wait'); said.push(`${x.name ?? x.kind} (offers ${o.acts.length ? o.acts.map((q) => q.split(':')[0]).join(',') : 'no putting'}): walk ${brief(w)}; set-down ${brief(a)}`);
        const l = await me.cli('look'); if (JSON.stringify(l.holding ?? null).length <= 6) { table = x; break; }
      }
      const i = await me.cli('inspect', id), on = !!table && JSON.stringify([i.in, i.on, i.where, i.at, i.path]).includes(table.id);
      return { ok: !!table && on, inspect: i, say: `${said.join(' ; ')}; ${table ? `down, ${on ? 'on the table' : 'not on the table'}` : 'still held'}: ${cut(JSON.stringify({ in: i.in, on: i.on, where: i.where, at: i.at, path: i.path }), 260)}` };
    });
    await step('pour', 300, async () => {
      const said = []; let ok = false; const cup = held?.id;
      for (const w of [['--verb', 'pour'], ['--verb', 'fill'], ['kettle'], ['tap']]) {
        const f = await me.find(...(w[0] === '--verb' ? [w[1] === 'pour' ? 'pitcher' : 'cup', ...w] : w)); const x = f.found[0]; if (!x) { said.push(`find ${w.join(' ')}: none, ${cut(f.a.note, 90)}`); continue; }
        const o = await offers(me, x.id, '[a-z_]+'); said.push(`${x.name ?? x.kind} offers ${o.acts.map((q) => q.split(':')[0]).join(',') || 'nothing'}`);
        const act = o.acts.find((q) => /^(pour|fill)/.test(q)); if (!act) continue;
        const a = await me.act(120, ...act.split(' ')); said.push(`${act.split(':')[0]}: ${brief(a)}`); if (went(a)) { ok = true; break; }
      }
      if (!ok && cup) { const t = (await me.find('tap')).found[0]; if (t) { const p = await me.act(100, `pick_up:${cup}`), a = await me.act(100, `fill:${cup}`, t.id); said.push(`cup again ${brief(p)}; fill it at ${t.name ?? t.kind}: ${brief(a)}`); ok = went(a); await me.cli('set-down', cup, 'here'); } }
      return { ok, say: said.join(' ; ') };
    });
    await step('a game with the second Soul: join, begin, leave, take over', 420, async (id) => {
      const f = await me.find('chess', 'table'); const t = f.found.find((x) => /chess/.test(`${x.kind}`)) ?? f.found[0]; if (!t) return { ok: false, say: 'no chess table' };
      const [a, b] = await Promise.all([me.act(200, `play_white:${t.id}`), friend.act(200, `play_black:${t.id}`)]); await sleep(1500); await still(id, 'seated');
      const g = await me.act(30, `begin:${t.id}`); const m = await me.act(40, `move_white:${t.id}`, 'from=52', 'to=36'); await still(id, 'moved');
      const lv = await me.act(40, `leave_white:${t.id}`); const bl = await friend.act(60, `leave_black:${t.id}`); const ov = await friend.act(60, `play_white:${t.id}`); await still(id, 'over'); const bk = await me.act(60, `play_black:${t.id}`); const g2 = await friend.act(30, `begin:${t.id}`);
      const all = { white: a, black: b, begin: g, move: m, leave: lv, otherLeaves: bl, takesOver: ov, back: bk, again: g2 }; await me.act(40, `leave_black:${t.id}`); await friend.act(40, `leave_white:${t.id}`);
      return { ok: Object.values(all).every((x) => x.ok !== false && x.phase !== 'refused'), all, say: Object.entries(all).map(([k, v]) => `${k} ${v.took}s ${brief(v)}`).join(' ; ') };
    });
    await step('a dance: offer, join, the one who opened leaves', 200, async (id) => { const o = await me.cli('together', 'offer', 'dance', FRIEND); await sleep(1500); const ac = await friend.cli('together', 'accept', 'dance'); await sleep(8000); await still(id, 'both'); const l = await me.cli('leave'); await sleep(4000); const fl = await friend.cli('look'); const lf = await friend.cli('leave'); return { ok: o.ok !== false && ac.ok !== false && l.ok !== false, o, ac, l, fl, lf, say: `offer ${brief(o)}; accept ${brief(ac)}; leave ${brief(l)}; the other then ${cut(JSON.stringify(fl.doing), 160)}; ${brief(lf)}` }; });
    await step('through a door and up the stairs', 300, async (id) => { const f = await me.find('Kitchen', 'upstairs'); const g = f.found.length ? f : await me.find('upper', 'floor'); const x = g.found[0]; if (!x) return { ok: false, say: 'nothing upstairs found' }; const y0 = (await soulOnPage(NAME))?.p?.[1]; const w = me.act(280, x.id); for (let k = 1; k < 4; k++) { await sleep(9000); await still(id, `way${k}`); } const a = await w; const p = (await soulOnPage(NAME))?.p; return { ok: a.ok !== false && a.phase !== 'refused' && p?.[1] > (y0 ?? 0) + 2, answer: a, say: `${x.name} ${x.in ?? ''}; ${brief(a)}; ${a.took} s; height ${y0} -> ${p?.[1]}` }; });
    await step('the page closed and opened in the middle of a walk', 240, async (id) => {
      const w = me.act(220, `walk:${FRIEND}`); await sleep(5000); const b = await soulOnPage(NAME); await page.close(); await sleep(5000);
      page = await browser.context.newPage(); con = watchConsole(page); await page.goto(world, { waitUntil: 'domcontentloaded' }); const live = await waitLive(page, 45); const back = await until(() => soulOnPage(NAME), 20); await still(id, 'back'); const s = await pageState(page); const a = await w; await sleep(1500);
      const d = dist((await soulOnPage(NAME))?.p, (await soulOnPage(FRIEND))?.p);
      return { ok: live != null && !!back && s.signedIn && s.navbar.some((x) => x?.includes(NAME)) && d < 4, answer: a, say: `live ${live} s, signed in ${s.signedIn}, navbar ${JSON.stringify(s.navbar)}, then ${back?.doing} ${back?.state} (before ${b?.doing}); ${brief(a)}; ${a.took} s; ${d} m from ${FRIEND}` };
    });
    await step('sleep and wake', 260, async (id) => { const f = await me.find('a', 'free', 'bed'); const a = await me.act(180, ...f.found.slice(0, 4).map((x) => `sleep:${x.id}`)); await sleep(2500); await followSoul(page, (await soulOnPage(NAME))?.id ?? ''); await sleep(2000); await still(id, 'asleep'); const s = await soulOnPage(NAME); const l = await me.cli('look'); const bed = (l.doing && JSON.stringify(l.doing).match(/[0-9a-f]{32}-\d+/)?.[0]) ?? f.found[0]?.id; const u = await me.act(60, `get_up:${bed}`); await sleep(1500); const e = await soulOnPage(NAME);
      return { ok: a.ok !== false && a.phase !== 'refused' && u.ok !== false && u.phase !== 'refused', answer: a, up: u, look: l, say: `${brief(a)}; ${a.took} s; the page: ${s?.doing} ${s?.state} ${s?.activity ?? ''}; up: ${brief(u)}; then ${e?.doing}` }; });
    await step('reload: still mine, still there', 60, async () => { const b = (await soulOnPage(NAME))?.p; await page.reload({ waitUntil: 'domcontentloaded' }); const live = await waitLive(page, 40); const s = await until(() => soulOnPage(NAME), 20); const st = await pageState(page); return { ok: live != null && dist(b, s?.p) < 1 && st.navbar.some((x) => x?.includes(NAME)), say: `live ${live} s; moved ${dist(b, s?.p)} m; navbar ${JSON.stringify(st.navbar)}` }; });
    if (hold) await holdFor(hold, { me, friend });
  } finally { for (const h of [me, friend]) await h.run(['quit'], { ms: 20_000 }).catch(() => {}); await page?.close().catch(() => {}); page = null; con = null; await stack.stop(); }
}

/** After the steps: lines put into <out>/ask.txt are run (`me look`, `friend act …`, `shot <name>`), one at a time. */
async function holdFor(min, seats) {
  const file = join(out, 'ask.txt'); let done = 0; console.log(`holding ${min} min`);
  for (const end = Date.now() + min * 60_000; Date.now() < end; await sleep(500)) {
    const lines = existsSync(file) ? readFileSync(file, 'utf8').split('\n').filter(Boolean) : [];
    for (; done < lines.length; done++) { const [who, ...w] = [...lines[done].matchAll(/"([^"]*)"|(\S+)/g)].map((m) => m[1] ?? m[2]); if (who === 'end') return; const a = who === 'shot' ? await still('hold', w[0]) : await seats[who]?.cli(...w); appendFileSync(join(out, 'told.txt'), `> ${lines[done]}\n${JSON.stringify(a ?? null)}\n`); }
  }
}

async function worldPart(browser) {
  const stack = await startOldPage({ template: 'worlds/templates/hello-hamlet.json', dir: join(out, 'stack-w'), create: true, maker: PERSON.toLowerCase(), pkg: PKG, bin: process.env.V2_BIN });
  const god = home('god');
  try {
    page = await browser.context.newPage(); con = watchConsole(page);
    let line = '', url = '';
    await step('New world from the home page', 220, async () => {
      await page.goto(stack.page, { waitUntil: 'domcontentloaded' }); const b = page.locator('[data-new-world]').first(); if (await page.locator('button.account-sign-in, button:has-text("Sign in")').first().waitFor({ state: 'visible', timeout: 8000 }).then(() => true, () => false)) { page.once('dialog', (d) => d.accept(PERSON).catch(() => {})); await page.locator('button.account-sign-in, button:has-text("Sign in")').first().click(); await sleep(3000); }
      await b.click({ timeout: 15_000 }); await page.locator('[data-world-name]').fill('hour-one'); await still('W', 'dialog'); const t = Date.now(); await page.locator('[data-create]').click({ timeout: 10_000 }); await page.waitForURL(/\/w\//, { timeout: 180_000 }); const live = await waitLive(page, 60); url = page.url().replace(/#.*$/, ''); return { ok: live != null, say: `drawn ${(Date.now() - t) / 1000} s after Create at ${new URL(url).pathname}` };
    });
    await step('the line for the agent', 40, async () => { const g = await openGod(page, { timeout: 10_000 }); line = await page.locator('[data-connect-line]').first().getAttribute('data-connect-line', { timeout: 15_000 }); return { ok: !!line, say: `panel ${g.already ? 'open already' : 'opened by a click'}; ${line.length} characters, ${line.replace(/creator-\S+/g, 'creator-…')}`.slice(0, 400) }; });
    await step('the creator\'s agent pairs', 200, async () => {
      await god.fetch(url); const guide = /https?:\/\/\S+/.exec(line)?.[0]?.replace(/[.,)]$/, ''); const text = guide ? await (await fetch(guide)).text() : ''; writeFileSync(join(out, 'creator.md'), text); const grant = /creator-[\w-]+/.exec(line)?.[0];
      const t = Date.now(), running = god.run(['god', 'pair', url, ...(grant ? ['--creator', grant] : []), '--wait'], { ms: 150_000 }); const card = await until(() => readCard(page, 'creator'), 60, 250), c = Date.now(), was = byScript;
      let by = card && await approveCard(page, card); if (card && !by && await press(page.locator(card.button).first(), 15_000)) by = byScript > was ? 'the script (no click landed)' : 'the card on the page';
      let p = await running; if (p.code === 2) p = await god.run(['god', 'pair', url, ...(grant ? ['--creator', grant] : []), '--wait'], { ms: 100_000 });
      const conn = await until(() => godConnected(page), 60); return { ok: !!card && p.code === 0 && !!conn, answer: p.answer, say: `card ${card ? (c - t) / 1000 : 'never'} s, approved by ${by || 'nobody'}; exit ${p.code} after ${p.ms / 1000} s ${cut(JSON.stringify(p.answer), 420)}; the page says connected: ${!!conn}` }; });
    const g = async (...w) => god.cli('god', ...w); let place = null, made = null, about = null, before = new Set(), look = null;
    const list = async () => { const d = await g('describe'); return Array.isArray(d.nodes) ? d.nodes : Object.entries(d.nodes ?? {}).map(([id, v]) => ({ id, ...v })); };
    let ground = null, spot = [0, 0];
    await step('first edit: what the guide proposes, a place to sit by a fire', 160, async (id) => {
      before = new Set(await thingIds(page)); const said = await god.run(['god', 'recommend', 'a place to sit by a fire']), map = await g('map');
      let ops = said.answer?.example; if (!Array.isArray(ops)) try { ops = JSON.parse(/god batch '(\[.*?\])'/.exec(said.text.replace(/\\"/g, '"'))?.[1]); } catch { ops = null; }
      const all = await list(), up = (x) => x.parent ?? x.in ?? null, root = all.find((x) => !up(x))?.id, held = {}; for (const x of all) held[up(x)] = (held[up(x)] ?? 0) + 1;
      ground = all.filter((x) => up(x) === root && x.id !== root).sort((x, y) => (held[y.id] ?? 0) - (held[x.id] ?? 0))[0]?.id ?? root;
      const ar = JSON.stringify(map.arrives ?? map.arrival ?? null).match(/-?\d+(\.\d+)?/g)?.map(Number) ?? [0, 0], near = ar.length > 2 ? [ar[0], ar[2]] : ar.slice(0, 2);
      const f = await g('free', '4x4', '--near', near.join(',')); if (Array.isArray(f.at)) spot = f.at.length === 3 ? [f.at[0], f.at[2]] : f.at;
      const batch = ops ? JSON.stringify(ops.map((o, i) => ({ ...o, in: ground, at: [spot[0] - 1 + i * 1.6, 0, spot[1]] }))) : null, t = Date.now();
      place = batch ? await g('batch', batch) : { ok: false, code: 'no-example' }; made = Object.values(place.names ?? {})[0] ?? null;
      let single = null; if (!made) { single = await g('place', 'eden:bench', '--in', ground, '--at', spot.join(','), '--title', 'morning bench'); made = single.names?.['1'] ?? Object.values(single.names ?? {})[0] ?? null; }
      const fresh = await until(async () => { const x = (await thingIds(page)).filter((i) => !before.has(i)); return x.length ? x : null; }, 30), seenAt = (Date.now() - t) / 1000; await closeGod(page); if (fresh) { await cameraOnThings(page, fresh.slice(0, 1)).catch(() => {}); await sleep(2500); } await still(id, 'placed');
      return { ok: !!made && !!fresh && !single, rec: said.text, map, free: f, batch, answer: place, single, say: `free ${cut(JSON.stringify(f), 160)}; batch ${cut(JSON.stringify(place), 300)}${single ? `; one bench instead ${cut(JSON.stringify(single), 200)}` : ''}; on the page ${fresh ? `${fresh.length} new after ${seenAt} s` : 'never'}` };
    });
    await step('second edit: a lamp beside it', 90, async (id) => { const b = new Set(await thingIds(page)); let a = null; for (const k of ['eden:lantern', 'eden:street_lamp', 'eden:lamp_post', 'eden:planter', 'eden:bench']) { a = await g('place', k, '--in', ground, '--beside', made, '--dist', '2'); if (a.ok !== false) { a.kind = k; break; } } look = a; const fresh = await until(async () => { const x = (await thingIds(page)).filter((i) => !b.has(i)); return x.length ? x : null; }, 30); await sleep(1500); await still(id, 'placed'); return { ok: a?.ok !== false && !!fresh, answer: a, say: `${a?.kind}: ${cut(JSON.stringify(a), 260)}; on the page ${!!fresh}` }; });
    await step('undo, and the bench given words', 90, async () => { const c = (await thingIds(page)).length; const u = await g('undo'); await sleep(2500); const d = (await thingIds(page)).length; const r = await g('redo'); await sleep(1500); const u2 = await g('undo'); about = await g('about', made, '--what', 'A bench for the first sun of the day.'); return { ok: [u, r, u2, about].every((x) => x.ok !== false) && d < c, say: `undo ${brief(u)} ${c} -> ${d} things; redo ${brief(r)}; undo ${brief(u2)}; words ${cut(JSON.stringify(about), 160)}` }; });
    await step('the world restarted under the open page', 150, async (id) => {
      const nodes = await list(); const log = join(stack.world.dir, 'logs/worldd.log'), had = existsSync(log) ? readFileSync(log, 'utf8').split('listening ').length : null; process.kill(stack.world.pid, 'SIGUSR1'); const t = Date.now();
      const up = await until(async () => (existsSync(log) && readFileSync(log, 'utf8').split('listening ').length > had ? Date.now() : null), 60, 200); const seen = []; for (let k = 0; k < 12; k++) { const s = (await pageState(page)).live; if (seen.at(-1) !== s) seen.push(s); if (k === 1) await still(id, 'during'); await sleep(1000); }
      const after = await until(async () => { const x = await list(); return x.length ? x : null; }, 40, 1000) ?? []; const ids = new Set(after.map((x) => x.id)); const lost = nodes.filter((x) => !ids.has(x.id)); const e = await g('place', 'eden:bench', '--in', ground, '--beside', made, '--dir', 's', '--dist', '3');
      return { ok: !!up && !lost.length && ids.has(made) && e.ok !== false, say: `world up again ${up ? (up - t) / 1000 : 'never'} s; ${nodes.length} -> ${after.length} nodes, lost ${lost.length}; the bench ${ids.has(made)}; the pill ${JSON.stringify(seen)}; an edit after: ${brief(e)}`, status: await g('status') };
    });
    await step('reload: everything still there', 60, async (id) => { const b = (await thingIds(page)).length; await page.reload({ waitUntil: 'domcontentloaded' }); const live = await waitLive(page, 40); await sleep(4000); await closeGod(page); const i = (await thingIds(page)).length; await still(id, 'after'); const s = await pageState(page); const n2 = (await list()).find((x) => x.id === made); return { ok: live != null && Math.abs(i - b) < 3 && !!n2, say: `live ${live} s; things on the page ${b} -> ${i}; signed in ${s.signedIn}; the bench ${cut(JSON.stringify(n2), 160)}` }; });
  } finally { await god.run(['god', 'quit'], { ms: 20_000 }).catch(() => {}); await page?.close().catch(() => {}); page = null; con = null; await stack.stop(); }
}

const browser = await openBrowser({ out: join(out, 'browser'), gpu: opt('gpu', 'metal') });
/** The two page mends (#9959, #9960), in a real browser: the New Soul window as it is before the Soul comes and after, once
 *  taken and once not; then a first own look and a walk, with the camera's button read all the way. */
async function pagePart() {
  keepWindow = true;   // nothing here presses the window's own close button
  const stack = await startOldPage({ template: 'worlds/templates/eden-2026.json', dir: join(out, 'stack-page'), pkg: PKG, bin: process.env.V2_BIN });
  const me = home('me'), friend = home('friend'), box = 'section.bring-agent';
  const open = () => page.locator(box).count().then((c) => c > 0);
  const chip = async () => { const s = await pageState(page), m = s.souls.find((x) => x.name === NAME); return { t: Date.now(), ...s.chip, at: m?.p?.map((v) => Math.round(v * 10) / 10) }; };
  try {
    page = await browser.context.newPage(); con = watchConsole(page);
    const gone = {}; page.on('response', (r) => { if (r.status() === 404) { const k = new URL(r.url()).pathname.replace(/[0-9a-f]{16,}/g, (x) => x.slice(0, 6) + '~'); (gone[k] ??= []).push(Date.now()); } });
    const world = stack.page;
    await step('open the world', 60, async () => { await page.goto(world); const s = await waitLive(page, 45); return { ok: s != null, say: `live after ${s} s` }; });
    await step('sign in', 40, async () => { const ok = await signIn(page); await waitLive(page, 20); return { ok, say: String(ok) }; });
    const window_ = async (name, copy) => { await press(page.locator('button.bring-agent-open, [data-menu="new-soul"]').first()); await page.locator(`${box} .bring-agent-name input`).first().fill(name, { timeout: 10_000 }); if (copy) await press(page.locator(`${box} button.primary`).first()); };
    await step('window: named and copied', 40, async () => { await window_(NAME, true); return { ok: await open(), say: `open ${await open()}` }; });
    await step('window: closes when the Soul has come', 240, async () => { await me.fetch(world); const line = []; let on = true; const watch = (async () => { let was = ''; while (on) { const now = `${await open() ? 'open' : 'closed'}, ${(await soulOnPage(NAME)) ? 'the Soul there' : 'no Soul'}`; if (now !== was) line.push([Date.now(), was = now]); await sleep(150); } })(); const r = await pairOnPage(me, world, NAME); await friend.fetch(world); const shut = await until(async () => !(await open()), 15, 200); await sleep(3000); on = false; await watch; return { ok: r.ok && !!shut, say: `closed ${!!shut}; ${JSON.stringify(line.map(([t, w]) => [(t - line[0][0]) / 1000, w]))}; ${JSON.stringify(await chip())}; ${r.say}` }; });
    await step('a first own look', 60, async () => { const before = await chip(), a = await me.cli('look', 'set', 'casual'), seen = []; for (let i = 0; i < 40; i++) { seen.push(await chip()); await sleep(200); } return { ok: a.ok !== false && seen.every((c) => c.camera === before.camera && c.followSoul === before.followSoul), before, seen, say: `${brief(a)}; before ${JSON.stringify(before)}; after ${JSON.stringify([...new Set(seen.map((c) => `${c.camera} ${c.followSoul}`))])}` }; });
    await step('it walks off', 120, async (id) => { const b = await chip(), f = await me.find('fountain'), seen = []; let on = true; const watch = (async () => { for (let i = 0; on; i++) { seen.push(await chip()); await sleep(500); } })(); const a = await me.act(90, `walk:${f.found[0]?.id ?? 'fountain'}`); on = false; await watch; const e = await chip(); return { ok: a.phase === 'done' && dist(b.at, e.at) > 1.5 && seen.every((c) => c.camera === 'follow'), seen, say: `${brief(a)}; ${dist(b.at, e.at)} m; ${JSON.stringify([...new Set(seen.map((c) => `${c.camera} ${c.followSoul}`))])}` }; });
    await step('window: another name, not copied; it stays', 240, async () => { await window_(FRIEND, false); await page.setViewportSize({ width: 375, height: 812 }); const r = await pairOnPage(friend, world, FRIEND); const text = await until(async () => { const t = await page.locator('.bring-agent-arrived').first().innerText({ timeout: 500 }); return t || null; }, 20); return { ok: r.ok && !!text && await open(), say: `open ${await open()}, says ${JSON.stringify(text)}; ${r.say}` }; });
    await step('its button goes to the Soul', 40, async () => { await press(page.locator('.bring-agent-arrived button').first()); await sleep(4000); return { ok: !(await open()) && (await pageState(page)).chip?.camera === 'follow', say: `open ${await open()}; ${JSON.stringify((await pageState(page)).chip)}; friend ${friend.soul}` }; });
    await step('how far the page is behind at the end of a walk', 200, async () => { const a = await friend.act(170, `walk:${NAME}`), t0 = Date.now(), seen = []; for (let i = 0; i < 24; i++) { const d = dist((await soulOnPage(NAME))?.p, (await soulOnPage(FRIEND))?.p); seen.push([Math.round((Date.now() - t0) / 100) / 10, d]); await sleep(500); } return { ok: seen.at(-1)[1] < 4, seen, say: `${brief(a)}; seconds after the client's answer, metres on the page: ${JSON.stringify(seen)}; ticks ${JSON.stringify((await pageState(page)).ticks)}` }; });
    for (const [k, v] of Object.entries(gone)) console.log(`404 x${v.length} over ${Math.round((v.at(-1) - v[0]) / 1000)} s ${k}`);
  } finally { for (const h of [me, friend]) await h.cli('quit').catch(() => {}); await stack.stop?.(); }
}

let bad = 0;
try { for (const [k, f] of [['soul', soulPart], ['world', worldPart], ['page', pagePart]]) if ((part === 'all' && k !== 'page') || part === k) await f(browser).catch((e) => { bad++; console.log(`${k}: stopped: ${cut(e?.stack ?? e, 900)}`); }); } finally { await browser.close().catch(() => {}); save(); }
console.log(`${steps.filter((s) => s.ok).length} of ${steps.length} ok`);
process.exit(bad ? 1 : 0);
