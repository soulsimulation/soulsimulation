#!/usr/bin/env node
// A group scene rehearsed on a local Eden from its cast file (cast.mjs; casts/ has the meal #9134, the dance #8136,
// chess and cards #8138, the band #8139 and the conference #8137). The world's creator posts the event, each seat's
// owner says its line, and nothing else is sent to a seat: what it does is its own.
//
//   node tools/playtest/rehearsal/rehearse.mjs <cast> [--ahead <min>] [--no-film]              a dry run: no model
//   node tools/playtest/rehearsal/rehearse.mjs <cast> --live --max-usd <n> [--model sonnet]     the counted run
//
// Dry (the default): each seat's chat is `stand-in-chat.mjs`, a fake that carries out its cast's `stand_in` steps
// through the Soul's own client. It takes the real app's place on the same pipes, so a dry run checks the whole of a
// live one: the pairing, two homes of three Souls, the event, each line at its time, the film, the table. It says
// nothing of what an agent would choose.
// Live: each seat is a fresh Claude Code session in the seat's own home with the served skill and the client's
// commands allowed (#8238, `first-day/agent.mjs`; in auto mode the app may allow others), its own work folder outside any checkout, and no wake from the kit.
// A refusal by its own permissions ends it with nothing typed back. It spends the machine owner's subscription, so it
// runs only when a person said so. It does not start at a load average of 8 or more, and a run that reached 8 is
// written `counted: false`, as is one with a seat that its app refused or whose share ran out. A seat gets no new turn
// once its share of --max-usd would not pay for one as dear as its dearest so far. The first turn's cost is not known
// before it and no turn is stopped midway, so a run can pass --max-usd.
// The homes and work folders it makes in the temp folder go as it ends, also after Ctrl-C; `--keep` leaves them, without
// their link to the machine's sign-in. (A run killed outright, SIGKILL, takes nothing away.)
//
// Written to `.local/rehearsal/<cast>-<dry|live>-<time>/` (private: local addresses and chats): run.json, table.md (what the issue
// gets), film.mp4 (one take from the page, real speed, from before the start to after the end), seats/<Soul>.jsonl. A dry
// run's film and chats have `.dry-run-no-agent` in their names, and a chat says it in its first line.
// Needs what eden-showcase/showcase.mjs needs. Loopback only; every world mind is fake.
import { spawn } from 'node:child_process';
import { appendFileSync, mkdirSync, readFileSync, rmSync, unlinkSync, writeFileSync } from 'node:fs';
import { loadavg } from 'node:os';
import { join } from 'node:path';
import { isMain } from '../../lib/is-main.mjs';
import { REPO_ROOT } from '../../lib/paths.mjs';
import { hideSignIn, liveSession, naiveFolder, personEnv, seatSettings, stopAgentProcesses, walkHome } from '../../first-day/agent.mjs';
import { sleep } from '../lib/clock.mjs';
import { processesNaming } from '../lib/served-run.mjs';
import { cameraOf, FILM_BEFORE, quietMinutes, readCast, soon } from './cast.mjs';
import { runSteps, setOut, whereIs } from './steps.mjs';
import { seatRow, tableOf } from './table.mjs';

/** The machine is quiet below this 1-minute load average (#6391): a run that reached it does not count. */
export const QUIET = 8;
/** The app's flags for a seat: its own `~/.claude` (the served skill is there), auto mode, no other server. */
const FLAGS = ['--setting-sources', 'user', '--strict-mcp-config', '--permission-mode', 'auto', '--output-format', 'stream-json', '--verbose'];
const STAND_IN = join(REPO_ROOT, 'tools/playtest/rehearsal/stand-in-chat.mjs');
const MIN = 60_000;

/** One owner's home with its Souls paired as a person pairs them: the client the world serves, one approval each. */
async function homeOf({ eden, names, index, live, made, log }) {
  const home = walkHome(REPO_ROOT, undefined, live ? {} : { keychains: null });
  made.push(home);
  const at = join(home, '.souls'), page = eden.world.page.replace(/\/*$/, '/');
  const env = { ...personEnv(process.env, { home }), BRAIN_MODE: 'fake' };
  // (a home with one Soul knows no name put first, so the kit's own commands name the Soul by the flag)
  const cli = (...words) => {
    if (words[0] === 'quit') return ask(words);
    if (eden.run.signal.aborted) return Promise.resolve({ ok: false, code: 'run-stopping' });   // it would start a client that has quit again
    return eden.run.starting(ask(words));   // the stop waits for one on its way before it asks any client to quit
  };
  const ask = (words) => new Promise((ok) => {
    const sent = Date.now();
    const p = spawn(process.execPath, [join(at, 'soul.mjs'), ...words], { cwd: home, env, stdio: ['ignore', 'pipe', 'pipe'] });
    let out = '';
    const t = setTimeout(() => p.kill('SIGKILL'), 150_000);
    for (const s of [p.stdout, p.stderr]) s.on('data', (d) => { out += d; });
    p.on('close', () => { clearTimeout(t); if (Date.now() - sent > 20_000) log(`"${words[0]}" took ${Math.round((Date.now() - sent) / 1000)} s`); for (const l of out.trim().split('\n').reverse()) { try { return ok(JSON.parse(l)); } catch { /* not an answer */ } } ok({ ok: false, code: 'no-json', raw: out.slice(-300) }); });
  });
  mkdirSync(at, { recursive: true, mode: 0o700 });
  writeFileSync(join(at, 'soul.mjs'), Buffer.from(await (await fetch(`${page}soul.mjs`)).arrayBuffer()));
  eden.run.home(at, () => Promise.all(names.map((n) => cli('quit', '--soul', n))));   // each Soul has a client of its own
  for (const [k, name] of names.entries()) {
    const asked = await cli('pair', page, '--name', name, ...(k ? ['--another'] : []));
    if (asked.step === 'approve') {
      const res = await fetch(new URL('/v1/pair/approve', eden.world.world.directory), { method: 'POST', headers: { 'content-type': 'application/json' },
        body: JSON.stringify({ code: asked.code, confirm: true, test_person: `rehearsal-owner-${index}` }) });
      if (res.status !== 200) throw Error(`${name}: the approval answered ${res.status}`);
    } else if (asked.ok === false) throw Error(`${name}: pair answered ${JSON.stringify(asked).slice(0, 300)}`);
    await cli('start', '--soul', name);
    let here = false, last = null;
    for (let until = Date.now() + 120_000; !here && Date.now() < until; await sleep(1000)) { const s = last = await cli('status', '--soul', name); here = !!s.connected && !s.syncing && !!s.body; }
    if (!here) throw Error(`${name}: the paired Soul did not arrive: ${JSON.stringify(last).slice(0, 500)}`);
    log(`${name} is in the world`);
  }
  const skill = live || index === 0 ? await cli('skill', 'install') : null;
  if (skill?.ok === false) throw Error(`the served skill: ${JSON.stringify(skill).slice(0, 300)}`);
  if (live) seatSettings({ home, world: page });
  return { home, env, cli };
}

/** The cast's things in this world: name → id, each the one of its kind nearest to its `near` in the town (a thing's own
 *  place counts from the room it is in). */
export function thingsIn(nodes, things) {
  const out = {};
  for (const [name, t] of Object.entries(things)) {
    const far = (n) => { const [x, z] = whereIs(nodes, n.id); return t.near ? Math.hypot(x - t.near[0], z - t.near[1]) : 0; };
    const n = nodes.filter((x) => String(x.kind).split('@')[0] === t.kind).map((x) => [far(x), x]).sort((a, b) => a[0] - b[0])[0]?.[1];
    if (!n) throw Error(`no ${t.kind} in this world`);
    out[name] = String(n.id);
  }
  return out;
}

/** Posts the cast's event. → its start (this machine's clock) */
async function post({ eden, cast, things, dir }) {
  const from = Date.now(), p = cast.event.programme;
  let a;
  if (p) {
    const file = join(dir, 'programme.json');
    writeFileSync(file, JSON.stringify({ title: p.title, parts: p.parts.map((x) => ({ ...x, place: things[x.place] })) }));
    a = await eden.god('event', '--programme', file);
  } else {
    const st = await eden.god('status'), us = Number.isSafeInteger(st?.worldUs) ? st.worldUs : from * 1000;
    a = await eden.god('event', things[cast.event.place], cast.event.text, '--when', `${us + cast.ahead_min * 60_000_000}us`, '--for', String(cast.lasts_min), ...(cast.event.at ? ['--at', cast.event.at.join(',')] : []));
  }
  if (a?.ok === false) throw Error(`the event was refused: ${JSON.stringify(a).slice(0, 400)}`);
  return from + cast.ahead_min * MIN;
}

/** Whether a seat's share pays for one more turn, taken to cost as much as its dearest so far. */
export const turnFits = ({ usd, dearest, capUsd }) => usd + dearest < capUsd;

/** The dearest seat written so far, $ for its whole run: Sonnet, 14 to 16 December 2026 (#8136 to #8139). Most cost a third
 *  of it, but one spent $0.35 in a single turn, so a share that is sure to last is twice this. */
export const SEAT_USD = 0.39;
/** What to say before the first seat starts when `maxUsd` may not carry one evening, or null. */
export function shortOf({ maxUsd, seats }) {
  const need = Math.ceil(2 * SEAT_USD * seats);
  return maxUsd >= 2 * SEAT_USD * seats ? null
    : `--max-usd ${maxUsd} is $${(maxUsd / seats).toFixed(2)} a seat and may not carry one evening: a seat has cost up to $${SEAT_USD} (Sonnet), once $0.35 of it in one turn. A seat whose share runs out ends, and the run then does not count. $${need} would carry ${seats} seats at those costs.`;
}

/** What a dry run's film and chats say of themselves, and what their names say. */
const DRY = 'dry run, no agent: a fake chat follows a script', DRY_NAME = '.dry-run-no-agent';

/** Takes away the folders a run made, each by the path it had when made; with `keep` they stay. A home's link to the
 *  machine's sign-in goes in every case: the link, never what it points to. */
export function clearMade(made, { keep = false, log = () => {} } = {}) {
  for (const f of made.splice(0)) {
    try { unlinkSync(join(f, 'Library/Keychains')); } catch (e) { if (e.code !== 'ENOENT') log(`the sign-in link in ${f} stays: ${e.message}`); }
    if (keep) { log(`kept: ${f}`); continue; }
    try { rmSync(f, { recursive: true, force: true, maxRetries: 10, retryDelay: 300 }); } catch (e) { log(`a folder of the run stays, ${f}: ${e.message}`); }
  }
}

/** One seat's chat: every event it prints kept with its time, its lines sent at theirs. */
function chatOf({ seat, home, startAt, endAt, live, model, capUsd, things, where, dir, made, log }) {
  const file = join(dir, 'seats', `${seat.soul}${live ? '' : DRY_NAME}.jsonl`), events = [], cwd = naiveFolder(REPO_ROOT);
  made.push(cwd);
  if (!live) appendFileSync(file, JSON.stringify({ type: 'note', note: DRY }) + '\n');
  const keep = (e) => { const row = JSON.parse(hideSignIn(JSON.stringify({ ...e, at: Date.now() }))); events.push(row); appendFileSync(file, JSON.stringify(row) + '\n'); };
  let usd = 0, dearest = 0, cut = null;
  // before each turn: a line of its owner's, and, as its listener starts a turn by itself, each turn's end
  const mayGoOn = () => {
    if (!live || turnFits({ usd, dearest, capUsd })) return true;
    if (!cut) { cut = 'its share would not pay for another turn'; log(`${seat.soul}: $${usd.toFixed(2)} of its $${capUsd.toFixed(2)} are spent and one turn took $${dearest.toFixed(2)}; its chat ends`); chat.close(); }
    return false;
  };
  const seen = (e) => {
    keep(e);
    if (e.type === 'result' && Number.isFinite(e.total_cost_usd)) { dearest = Math.max(dearest, e.total_cost_usd - usd); usd = e.total_cost_usd; mayGoOn(); }
  };
  let env = home.env, bin = 'claude';
  if (!live) {
    const brief = join(dir, 'seats', `${seat.soul}.stand-in.json`);
    writeFileSync(brief, JSON.stringify({ soul: seat.soul, startAt, endAt, things, steps: setOut(seat.stand_in, where), listens: seat.listens === true }));
    bin = STAND_IN; env = { ...env, REHEARSAL_STAND_IN: brief };
  }
  let app = null, ended = Promise.resolve();
  const chat = liveSession({ cwd, model: live ? model : null, bin, env, flags: FLAGS, onBetween: seen, onSpawn: (p) => { app = p; ended = new Promise((ok) => p.once('exit', ok)); } });
  const lines = (async () => {
    for (const l of seat.lines) {
      await sleep(Math.max(0, (l.at_min === undefined ? 0 : startAt + l.at_min * MIN - Date.now())));
      if (!mayGoOn()) return;
      keep({ type: 'owner', text: l.say });
      log(`${seat.soul}'s owner: ${l.say}`);
      const r = await chat.say(l.say, { onEvent: (e) => { seen(e); }, maxSec: Math.max(60, Math.round((endAt - Date.now()) / 1000) + 120) });
      if (r.refused) { cut = 'refused by its own app'; keep({ type: 'refused', refused: r.refused }); log(`${seat.soul}: refused by its own app; the seat ends`); return; }
    }
  })();
  return { seat, events, lines, usd: () => usd, cut: () => cut, close: () => chat.close(), ended, kill: () => app?.kill('SIGKILL') };
}

const isClient = (p) => p.command.includes('daemon.mjs');
/** Ends the chats, then the commands they left running in the run's folders (a chat's listener outlives it). The Souls'
 *  own clients are left to their `quit`. */
async function endChats(chats, made) {
  for (const c of chats) c.close();
  const all = Promise.all(chats.map((c) => c.ended));
  if (await Promise.race([all.then(() => false), sleep(10_000).then(() => true)])) { for (const c of chats) c.kill(); await Promise.race([all, sleep(2000)]); }
  for (const until = Date.now() + 5000; Date.now() < until; await sleep(100)) {
    const left = made.flatMap((f) => processesNaming(f)).filter((p) => !isClient(p));
    if (!left.length) break;
    for (const { pid } of left) { try { process.kill(pid); } catch { /* gone */ } }
  }
}

/** Nothing of the run runs in its folders any more: whatever still names one is stopped, by its pid. */
async function emptied(made, log) {
  for (const until = Date.now() + 10_000; Date.now() < until; await sleep(250)) if (!made.reduce((n, f) => n + stopAgentProcesses(f), 0)) return;
  for (const { pid, command } of made.flatMap((f) => processesNaming(f))) { log(`still running after 10 s, killed: ${command.slice(0, 120)}`); try { process.kill(pid, 'SIGKILL'); } catch { /* gone */ } }
}

/** How the kit's own part of a run ends. As the stop begins, before any client is asked to quit: its timers, its chats and
 *  what the chats left running, for a command sent to a client that has quit starts it again. Once the clients have ended:
 *  whatever still runs in the folders the run made, then the folders. */
export function endsWith(run, { timers, chats, made = [], keep = false, log = () => {} }) {
  run.signal.addEventListener('abort', () => { for (const t of timers) clearInterval(t); run.starting(endChats(chats, made)); }, { once: true });
  run.onStop(async () => { await emptied(made, log); clearMade(made, { keep, log }); });
  // the process ends without that stop: after the run's own handler, which has ended the clients
  process.once('exit', () => { for (const f of made) stopAgentProcesses(f); clearMade(made, { keep, log }); });
}

/** Why a run does not count, in words (none: it counts): a dry one, a busy machine, a seat its app or its share ended. */
export const notCounted = ({ live, loadMax, cuts }) => [...(live ? [] : ['a dry run']), ...(loadMax >= QUIET ? [`the load reached ${QUIET}`] : []),
  ...cuts.filter(([, why]) => why).map(([soul, why]) => `${soul}: ${why}`)];

const PAGE_TICK_MS = 50;   // apps/web/src/v2-engine/tick.ts: a world time is the page's tick times this
/** How far, ms, the world's stream and the page are behind the clock (a world's time is the wall's), every 10 s of the
 *  film: the world's own word in its health file, the newest world time the page has, and the one it draws. */
async function readClocks(page, health) {
  const p = await page.evaluate(() => ({ now: Date.now(), newest: window.__soulsV2?.newestTo ?? null, tick: window.__soulsShot?.tick?.() ?? null }));
  const w = JSON.parse(readFileSync(health, 'utf8'));
  return { worldWroteAgo: Date.now() - w.at_unix_ms, streamBehind: w.stream_behind_ms ?? null,
    pageHas: p.newest === null ? null : Math.round(p.now - p.newest / 1000), pageDraws: p.tick === null ? null : Math.round(p.now - p.tick * PAGE_TICK_MS) };
}

export async function rehearse({ cast, live = false, model = 'sonnet', maxUsd = 0, film = true, keep = false, log = (s) => console.error(s) }) {
  const quiet = quietMinutes(cast), dir = join(REPO_ROOT, '.local/rehearsal', `${cast.name}-${live ? 'live' : 'dry'}-${new Date().toISOString().replace(/[:.]/g, '-')}`);
  mkdirSync(join(dir, 'seats'), { recursive: true });
  const t0 = Date.now(), say = (s) => log(`${cast.name}: [${Math.round((Date.now() - t0) / 1000)} s] ${s}`);
  const run = { cast: cast.name, issue: cast.issue, mode: live ? `live (${model})` : 'dry: fake chats, no model', startedAt: new Date(t0).toISOString(), quietMinutes: quiet, load: [], clocks: [], scripted: [], answers: [], watched: [], after: {}, seats: [] };
  const save = () => writeFileSync(join(dir, 'run.json'), JSON.stringify(run, null, 1));
  const { startEden } = await import('../activities/measure.mjs');
  const eden = await startEden({ dir, n: 0, dress: false, log: say });
  const chats = [], timers = [], made = [];
  endsWith(eden.run, { timers, chats, made, keep, log: say });
  try {
    run.client = eden.release.version ?? null;
    const nodes = (await eden.god('describe')).nodes ?? [], things = thingsIn(nodes, cast.things), first = Object.keys(cast.things)[0];
    run.things = things;
    writeFileSync(join(dir, 'nodes.json'), JSON.stringify(nodes));   // the town as it stood, to place a camera or a thing by
    const where = run.where = Object.fromEntries(Object.entries(things).map(([name, id]) => [name, whereIs(nodes, id)]));
    const homes = [], homeFor = {};
    for (const names of cast.homes) { const h = await homeOf({ eden, names, index: homes.length, live, made, log: say }); homes.push(h); for (const n of names) homeFor[n] = h; }
    const theirs = ['Looker', ...(cast.scripted ?? []).map((s) => s.soul)];   // the kit's own Souls: one that only looks
    for (let k = 0; k < theirs.length; k += 3) { const names = theirs.slice(k, k + 3), h = await homeOf({ eden, names, index: homes.length, live: false, made, log: say }); homes.push(h); for (const n of names) homeFor[n] = h; }
    const load = () => run.load.push({ at: Date.now(), one: Math.round(loadavg()[0] * 100) / 100 });
    // the count starts once the world is up: its own start is the busiest minute of the run
    for (let until = Date.now() + 10 * MIN; live && loadavg()[0] >= QUIET && Date.now() < until;) await sleep(5000);
    load();
    if (live && run.load[0].one >= QUIET) throw Error(`the machine is busy (load average ${run.load[0].one}; under ${QUIET} for ${quiet} minutes): no seat was started`);
    timers.push(setInterval(load, 15_000));

    // the scene's own set-up, by the world's creator, before the event is posted
    for (const words of cast.setup ?? []) {
      const a = await eden.god(...words.map((w) => w.replace(/\{(\w+)\}/g, (_, k) => things[k] ?? String(nodes.find((n) => String(n.id) === things[k.replace(/_in$/, '')]).parent))));
      if (a?.ok !== true) throw Error(`set-up "${words.join(' ')}": ${JSON.stringify(a).slice(0, 400)}`);
    }
    const startAt = await post({ eden, cast, things, dir }), endAt = startAt + cast.lasts_min * MIN;
    Object.assign(run, { startAt, endAt });
    say(`the event is posted; it starts in ${cast.ahead_min} min and lasts ${cast.lasts_min}`);
    const looker = (id) => homeFor.Looker.cli('inspect', id, '--soul', 'Looker');
    // a thing's state and who holds what there, by name
    const stateOf = async (id) => { const a = await looker(id); return { ...(a?.ok === true ? {} : { unread: a?.code ?? 'no answer' }), state: a.state ?? null, held: Object.fromEntries(Object.entries(a.linked ?? {}).map(([k, l]) => [k, l.map((x) => x.name ?? 'someone')])) }; };
    let looking = false, was = '';
    timers.push(setInterval(async () => {
      if (looking || eden.run.signal.aborted) return;
      looking = true;
      try {
        const state = {};
        for (const [name, id] of Object.entries(things)) state[name] = await stateOf(id);
        if (!eden.run.signal.aborted && JSON.stringify(state) !== was) { was = JSON.stringify(state); run.watched.push({ s: Math.round((Date.now() - startAt) / 1000), ...state }); save(); }
      } finally { looking = false; }
    }, 5000));

    const capUsd = live ? maxUsd / cast.seats.length : 0;
    for (const seat of cast.seats) chats.push(chatOf({ seat, home: homeFor[seat.soul], startAt, endAt, live, model, capUsd, things, where, dir, made, log: say }));
    const scripted = (s) => runSteps({ steps: setOut(s.steps, where), startAt: s.after ? endAt + cast.after_min * MIN : startAt, endAt: s.after ? Infinity : endAt, things, run: (words) => homeFor[s.soul].cli(...words, '--soul', s.soul).then((a) => { run.answers.push({ s: Math.round((Date.now() - startAt) / 1000), soul: s.soul, sent: words.join(' '), said: JSON.stringify(a).slice(0, 1500) }); return a; }), over: () => eden.run.signal.aborted })
      .then((did) => { run.scripted.push({ soul: s.soul, part: s.part, did: did.map((d) => ({ s: Math.round((d.at - startAt) / 1000), did: d.words.map((w) => w.replace(/\{(\w+)\}/, '$1')).join(' '), code: d.code, tries: d.tries })) }); save(); });
    const members = Promise.all((cast.scripted ?? []).filter((s) => !s.after).map(scripted));
    const clocked = (page) => timers.push(setInterval(() => {
      readClocks(page, join(dir, 'world/world/world/health.json')).then((c) => { run.clocks.push({ s: Math.round((Date.now() - startAt) / 1000), ...c }); }, () => {});
    }, 10_000));
    const filming = film ? (async () => {
      await sleep(Math.max(0, startAt - 90_000 - Date.now()));   // the page takes up to a minute to load
      const { capture } = await import('../../film/launch-video/capture.mjs'), { cameraShot } = await import('../../film/launch-video/scene.mjs');
      const seconds = cast.lasts_min * 60 + 45, shot = cameraShot(cameraOf(cast.camera), seconds, 16 / 9);
      const side = await capture({ url: eden.world.page, music: true, out: join(dir, `film${live ? '' : DRY_NAME}.mp4`), seconds, size: '1280x720', fps: 30, mbps: 8, hour: '12:00', shot, preset: 'veryfast', onReady: () => startAt - FILM_BEFORE * 1000, onPlay: clocked, log: say });
      const { slowBySecond: _each, ...pacing } = side.pacing ?? {};
      run.film = { seconds, pacing, volume: side.volume ?? null };
    })().catch((e) => { run.film = { failed: String(e.message).split('\n')[0] }; say(`the film: ${run.film.failed}`); }) : null;

    await sleep(Math.max(0, endAt + cast.after_min * MIN - Date.now()));
    for (const { soul } of [...cast.seats, ...(cast.scripted ?? []).filter((s) => !s.after)]) {
      const l = await homeFor[soul].cli('look', '--soul', soul);
      run.after[soul] = { doing: l.doing ?? l.code ?? null, holding: l.holding ?? null };
    }
    run.left = {};
    for (const [name, id] of Object.entries(things)) run.left[name] = await stateOf(id);
    run.loadMax = Math.max(...run.load.map((x) => x.one));
    run.whyNot = notCounted({ live, loadMax: run.loadMax, cuts: chats.map((c) => [c.seat.soul, c.cut()]) });
    run.counted = !run.whyNot.length;
    for (const c of chats) c.close();
    await members;
    for (const c of chats) run.seats.push({ ...seatRow({ soul: c.seat.soul, events: c.events, things, title: cast.event.text ?? cast.event.programme.title, endAt, startAt, listens: live || c.seat.listens === true }), usd: Math.round(c.usd() * 1000) / 1000, doingAfter: run.after[c.seat.soul]?.doing });
    save();
    await Promise.all((cast.scripted ?? []).filter((s) => s.after).map(scripted));
    if (cast.scripted?.some((s) => s.after)) { const state = {}; for (const [name, id] of Object.entries(things)) state[name] = await stateOf(id); run.afterCheck = state; }
    await filming;
    save();
    const late = run.clocks.map((c) => c.pageDraws).filter(Number.isFinite);
    const table = tableOf(run, { member: first }) + (late.length ? `\nThe page drew the world at most ${(Math.max(...late) / 1000).toFixed(1)} s late.` : '');
    writeFileSync(join(dir, 'table.md'), table + '\n');
    return { dir, run, table };
  } finally { save(); await eden.stop(); }
}

const USAGE = `usage: rehearse.mjs <cast> [--ahead <min>] [--no-film] [--keep] [--live --max-usd <n> [--model <m>]]
  --max-usd  shared out among the seats. A seat gets no new turn once its share would not pay for one as dear as its
             dearest so far. No turn is stopped midway and the first one's cost is not known, so a run can pass it.
  --keep     leaves the homes and work folders the run made in the temp folder, without their link to the sign-in`;

async function main() {
  const argv = process.argv.slice(2), opt = (k) => { const i = argv.indexOf(`--${k}`); return i >= 0 ? argv[i + 1] : undefined; };
  const known = ['--ahead', '--live', '--max-usd', '--model', '--no-film', '--keep'], odd = argv.filter((w) => w.startsWith('--') && !known.includes(w));
  if (!argv[0] || argv[0].startsWith('--') || odd.length) { console.error(USAGE); return 2; }
  const live = argv.includes('--live'), maxUsd = Number(opt('max-usd') ?? 0);
  if (live && !(maxUsd > 0)) { console.error('--live needs --max-usd: what the seats may spend together'); return 2; }
  if (live && opt('ahead')) { console.error('--ahead is for a dry run: a counted run posts the event as long ahead as its cast says'); return 2; }
  const cast = opt('ahead') ? soon(readCast(argv[0]), Number(opt('ahead'))) : readCast(argv[0]);
  const short = live ? shortOf({ maxUsd, seats: cast.seats.length }) : null;
  if (short) console.error(short);
  const { dir, table } = await rehearse({ cast, live, maxUsd, model: opt('model') ?? 'sonnet', film: !argv.includes('--no-film'), keep: argv.includes('--keep') });
  console.log(table);
  console.error(`run ${dir}`);
  return 0;
}
if (isMain(import.meta.url)) main().then((c) => process.exit(c), (e) => { console.error(`rehearse: ${e.stack ?? e.message}`); process.exit(1); });
