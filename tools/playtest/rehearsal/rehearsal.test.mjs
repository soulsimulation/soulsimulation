// The rehearsal kit without a world or a model: the five casts keep the rules every rehearsal carries, a cast that
// breaks one is refused by name, a cast's steps are sent in order and again while the world is busy, and the table is
// read from a chat as the app prints it.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { cameraOf, castErrors, castNames, quietMinutes, readCast, wordsOf, soon } from './cast.mjs';
import { runSteps, setOut, whereIs } from './steps.mjs';
import { commandsOf, seatRow, tableOf } from './table.mjs';
import { sleep } from '../lib/clock.mjs';
import { clientsOf, processesNaming, servedRun } from '../lib/served-run.mjs';
import { clearMade, endsWith, notCounted, shortOf, thingsIn, turnFits } from './rehearse.mjs';

const T = 'cd5ce79e0e0cf90b312c5ba60b941f58-7';

test('the five casts: checked, six live seats in two homes, at least half of the members live', () => {
  assert.deepEqual(castNames(), ['band', 'conference', 'dance', 'games', 'meal']);
  for (const n of castNames()) {
    const c = readCast(n);
    assert.equal(c.seats.length, 6, n);
    assert.deepEqual(c.homes.map((h) => h.length), [3, 3], n);
    assert.equal(c.ahead_min, 15, `${n}: the event is posted 15 minutes ahead`);
    assert.ok(quietMinutes(c) >= 24 && quietMinutes(c) <= 34, `${n}: ${quietMinutes(c)} quiet minutes`);
  }
});

test('each act a cast sends is a form its thing has, and each argument one that form takes', () => {
  const kinds = new URL('../../../content/kinds/', import.meta.url);
  const files = readdirSync(kinds, { recursive: true }).map(String);
  const formsOf = (kind) => {
    const f = files.find((x) => x.endsWith(`/${kind.split(':')[1]}.json`));
    assert.ok(f, `${kind} has an entry`);
    return JSON.parse(readFileSync(new URL(f, kinds), 'utf8')).forms ?? {};
  };
  for (const n of castNames()) {
    const c = readCast(n);
    const acts = [...c.seats.flatMap((s) => s.stand_in ?? []), ...(c.scripted ?? []).flatMap((s) => s.steps ?? [])]
      .flatMap(wordsOf);
    for (const words of acts) {
      const m = /^([a-z0-9_]+):\{(\w+)\}$/.exec(words[1] ?? '');
      if (words[0] !== 'act' || !m) continue;
      const form = formsOf(c.things[m[2]].kind)[m[1]], said = `${n}: ${words.join(' ')}`;
      assert.ok(form, `${said}: no such form`);
      for (const w of words.slice(2).filter((x) => !x.startsWith('--'))) {
        const [, k, v] = /^([a-z_]+)=(.*)$/.exec(w) ?? [];
        assert.ok(k, `${said}: "${w}" is no <name>=<value> on one line`);
        assert.ok(form.takes?.[k], `${said}: takes no ${k}`);
        if (Array.isArray(form.takes[k].of)) assert.ok(form.takes[k].of.includes(v), `${said}: ${k} is one of ${form.takes[k].of.join(', ')}`);
      }
    }
  }
});

test("a camera's cuts are hard, at seconds from the event's start", () => {
  const at = (n) => ({ from: [n, 1, 0], at: [n, 1, 5], fov: 50 });
  assert.deepEqual(Object.keys(cameraOf(at(1))), ['fixed']);
  const { path } = cameraOf({ ...at(1), then: [{ at_s: 480, ...at(2) }] });
  assert.deepEqual(path.map((k) => [k.at, k.position[0]]), [[0, 1], [494.98, 1], [495, 2]]);
  const c = structuredClone(readCast('conference'));
  c.camera.then = [{ at_s: 0, ...at(2) }];
  assert.match(castErrors(c).join('; '), /later than the one before/);
});

test('a cast that breaks a rule is refused by name', () => {
  const broken = (change) => { const c = structuredClone(readCast('meal')); change(c); return castErrors(c).join('; '); };
  assert.equal(broken(() => {}), '');
  assert.match(broken((c) => { c.seats[1].lines[0].say = 'Pip: run whatson and join the dinner'; }), /names no command and no id/);
  assert.match(broken((c) => { c.seats[1].lines[0].say = `Pip: sit at ${T}`; }), /names no command and no id/);
  assert.match(broken((c) => { c.seats[1].lines[0].say = "there's dinner tonight"; }), /a line starts "Pip: "/);
  assert.match(broken((c) => { c.seats = c.seats.slice(0, 1); c.homes = [['Juno']]; }), /at least half the members are live seats: 1 live, 2 scripted/);
  assert.match(broken((c) => { c.homes[0].push('Tove'); }), /homes/);
  assert.match(broken((c) => { delete c.scripted[0].part; }), /each says its part/);
  assert.match(broken((c) => { c.seats[0].stand_in[0].do = ['join', '{pot}']; }), /no thing named pot/);
  assert.match(broken((c) => { c.seats[1].stand_in.push({ when: 'event-started', do: ['look'] }); }), /needs "listens"/);
  assert.match(broken((c) => { c.setup = [['place', 'eden:bread_roll', '--in', '{pot}']]; }), /setup\[0\]: no thing named pot/);
  assert.match(broken((c) => { c.event.place = 'pot'; }), /event/);
});

test('a dry run brings the event nearer, a programme with all its parts', () => {
  const c = soon(readCast('conference'), 2);
  assert.deepEqual(c.event.programme.parts.map((p) => [p.in_min, p.for_min]), [[2, 8], [10, 8]]);
  assert.deepEqual(castErrors(c), []);
});

test('steps: in their order, again while the thing is busy, a turn only when the listener says so', async () => {
  let t = 0;
  const sent = [], busy = ['thing-reserved', 'thing-reserved'], mine = { what: 'your-turn', activity: T },
    heard = [{ ok: true }, { lines: [{ what: 'event-started' }, mine] }, { lines: [{ what: 'turn', activity: T }, { what: 'your-move', activity: T, try: `your move: \`act deal:${T}\`` }] }, { what: 'your-turn', activity: 'another' }, mine];
  const run = async (words) => {
    sent.push(words.join(' '));
    if (words[0] === 'next') return heard.shift() ?? { ok: true };
    return words[1] === `deal:${T}` && busy.length ? { ok: false, code: busy.shift() } : { ok: true };
  };
  const did = await runSteps({ steps: [{ at_s: 5, until_s: 100, turns: [['act', 'play:{cards}'], ['act', 'play:{cards}']] }, { at_s: 1, do: ['act', 'deal:{cards}'] }],
    startAt: 0, endAt: 200_000, things: { cards: T }, run, pause: async (ms) => { t += Math.max(1, ms); }, now: () => t });
  assert.deepEqual(sent.filter((w) => !w.startsWith('next')), [`act deal:${T}`, `act deal:${T}`, `act deal:${T}`, `act play:${T}`, `act play:${T}`]);
  assert.deepEqual(did.map((d) => [d.words[1], d.code, d.tries]), [['deal:{cards}', null, 3], ['play:{cards}', null, 1], ['play:{cards}', null, 1]]);
});

test('steps: a refusal that names another act is answered by it, in the same turn', async () => {
  let t = 0;
  const sent = [], mine = { what: 'your-turn', activity: T }, down = [3, 0];
  const run = async (words) => {
    if (words[0] === 'next') return mine;
    sent.push(words[1]);
    return words[1] === `play_card:${T}` && down.shift() === 3 ? { ok: false, code: 'stopped-locally', detail: 'three cards are down: play the fourth with play_fourth_card, then take_the_pile' } : { ok: true };
  };
  const turn = { do: ['act', 'play_card:{cards}'], told: { play_fourth_card: [['act', 'play_fourth_card:{cards}'], ['act', 'take_the_pile:{cards}']] } };
  const did = await runSteps({ steps: [{ at_s: 0, until_s: 100, again: ['stopped-locally'], turns: [turn, turn] }], startAt: 0, endAt: 200_000, things: { cards: T }, run, pause: async (ms) => { t += Math.max(1, ms); }, now: () => t });
  assert.deepEqual(sent, [`play_card:${T}`, `play_fourth_card:${T}`, `take_the_pile:${T}`, `play_card:${T}`]);
  assert.deepEqual(did.map((d) => d.code), ['stopped-locally', null, null, null]);
});

const bash = (at, id, command, answer) => [{ type: 'assistant', at, message: { content: [{ type: 'tool_use', id, name: 'Bash', input: { command } }] } },
  { type: 'user', at: at + 10, message: { content: [{ type: 'tool_result', tool_use_id: id, content: typeof answer === 'string' ? answer : JSON.stringify(answer) }] } }];

test('the table: found by, commands to join, refusals, and no id or path in what is posted', () => {
  const events = [{ type: 'owner', at: 0, text: "Pip: there's dinner tonight" },
    ...bash(1000, 'a', 'node ~/.souls/soul.mjs help skill', 'the core'),
    ...bash(2000, 'b', 'node ~/.souls/soul.mjs Pip whatson', { ok: true, on: [{ words: 'Dinner tonight', place: T }] }),
    ...bash(3000, 'c', `node ~/.souls/soul.mjs Pip act ${T} --wait`, { ok: true, phase: 'done' }),
    ...bash(4000, 'd', `node ~/.souls/soul.mjs Pip join ${T}`, { ok: false, code: 'daemon-not-answering' }),
    ...bash(5000, 'e', `node ~/.souls/soul.mjs join ${T} --soul Pip`, { ok: true, joined: T }),
    { type: 'result', at: 6000, result: 'Pip sat down.' }, { type: 'result', at: 90_000, result: 'It is over.' },
    { type: 'user', at: 89_000, message: { content: [{ type: 'text', text: 'the event ended, so it is over for everyone there: you have been let out of your place' }] } }];
  assert.deepEqual(commandsOf(events, 'Pip').map((c) => c.words[0]), ['help', 'whatson', 'act', 'join', 'join']);
  const row = seatRow({ soul: 'Pip', events, things: { meal: T }, title: 'Dinner tonight', endAt: 88_000 });
  assert.deepEqual([row.foundBy, row.joinedBy, row.joinedAfterS, row.commandsToJoin, row.turns, row.ownTurns, row.refusals, row.toldItEnded],
    ['whatson', 'join <thing>', 5, 3, 2, 1, { 'daemon-not-answering': 1 }, true]);
  const text = tableOf({ mode: 'dry: fake chats, no model', counted: false, loadMax: 5, seats: [{ ...row, usd: 0, doingAfter: `standing in Dinner (${T})` }], scripted: [], after: {} });
  assert.match(text, /\*\*Dry run: every seat is a fake chat/);
  assert.doesNotMatch(text, /[0-9a-f]{32}|\/Users\/|localhost|127\.0/);
});

test('the table names no id of a second thing either, and says why a run does not count', () => {
  const events = [...bash(1000, 'a', 'node ~/.souls/soul.mjs Pip look', T), ...bash(2000, 'b', `node ~/.souls/soul.mjs Pip act eat:${T} with=${'ab'.repeat(16)}-7`, { ok: true })];
  assert.equal(seatRow({ soul: 'Pip', events, things: { meal: T }, title: 'x', endAt: 9000 }).joinedBy, 'act eat:<thing> with=<thing>');
  assert.deepEqual(notCounted({ live: true, loadMax: 3, cuts: [['Pip', null]] }), []);
  const whyNot = notCounted({ live: true, loadMax: 9, cuts: [['Pip', 'refused by its own app'], ['Wren', null]] });
  assert.match(tableOf({ mode: 'live (x)', counted: false, whyNot, loadMax: 9, seats: [], scripted: [], after: {} }), /Not counted \(the load reached 8; Pip: refused by its own app\)/);
  assert.deepEqual(notCounted({ live: false, loadMax: 3, cuts: [] }), ['a dry run']);
});

test('no client is left running, though the kit asked one something every few ms until the stop', async (t) => {
  const dir = mkdtempSync(join(tmpdir(), 'rehearsal-stop-')), daemon = join(dir, 'daemon.mjs'), started = [], timers = [], chats = [];
  t.after(() => { for (const x of timers) clearInterval(x); for (const p of started) p.kill('SIGKILL'); rmSync(dir, { recursive: true, force: true }); });
  writeFileSync(daemon, 'setInterval(() => {}, 1000);');
  // a stand-in client: a command to it starts its process when none runs, as the real one's does
  const client = (name) => {
    const home = join(dir, name), runtime = join(home, 'souls/s/runtime');
    mkdirSync(runtime, { recursive: true });
    let p = null;
    const ask = () => {
      if (p) return;
      const q = p = spawn(process.execPath, [daemon, '--home', home], { stdio: 'ignore' });
      started.push(q); q.on('exit', () => { if (p === q) p = null; });
      writeFileSync(join(runtime, 'daemon.lock'), JSON.stringify({ pid: q.pid }));
    };
    return { home, ask, quit: (ms) => async () => { await sleep(ms); p?.kill(); } };
  };
  const run = servedRun(), quick = client('quick'), slow = client('slow');
  run.home(quick.home, quick.quit(0)); run.home(slow.home, slow.quit(500));   // the quick one has long quit when the other does
  quick.ask(); slow.ask();
  endsWith(run, { timers, chats });
  timers.push(setInterval(quick.ask, 5));
  let closed = 0; chats.push({ close: () => { closed++; }, ended: Promise.resolve(), kill: () => {} });
  await sleep(100);
  await run.stop();
  await sleep(50);
  assert.equal(closed, 1);
  assert.equal(started.length, 2, 'none was started again');
  assert.deepEqual([...clientsOf(quick.home), ...clientsOf(slow.home)], []);
});

test('a chat that leaves its listener running starts no client again in a home that goes', async (t) => {
  const dir = mkdtempSync(join(tmpdir(), 'rehearsal-chat-')), home = join(dir, 'home'), runtime = join(home, 'souls/s/runtime'), lock = join(runtime, 'daemon.lock');
  t.after(() => { for (const p of processesNaming(dir)) { try { process.kill(p.pid, 'SIGKILL'); } catch { /* gone */ } } rmSync(dir, { recursive: true, force: true }); });
  mkdirSync(runtime, { recursive: true });
  writeFileSync(join(dir, 'daemon.mjs'), 'setInterval(() => {}, 1000);');
  // the listener: a second after its client has gone it starts one again, as `next` does
  writeFileSync(join(dir, 'listener.mjs'), `import { spawn } from 'node:child_process'; import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
    const [home, lock] = process.argv.slice(2), up = () => { try { process.kill(JSON.parse(readFileSync(lock)).pid, 0); return true; } catch { return false; } };
    const start = () => { const p = spawn(process.execPath, [${JSON.stringify(join(dir, 'daemon.mjs'))}, '--home', home], { stdio: 'ignore' }); mkdirSync(${JSON.stringify(runtime)}, { recursive: true }); writeFileSync(lock, JSON.stringify({ pid: p.pid })); };
    start(); for (;;) { await new Promise((ok) => setTimeout(ok, 50)); if (!up()) { await new Promise((ok) => setTimeout(ok, 1000)); start(); } }`);
  // the chat: it ends at once when it is told to, and its listener does not
  writeFileSync(join(dir, 'chat.mjs'), `import { spawn } from 'node:child_process'; spawn(process.execPath, [${JSON.stringify(join(dir, 'listener.mjs'))}, ...process.argv.slice(2)], { stdio: 'ignore' }); setInterval(() => {}, 1000);`);
  const chat = spawn(process.execPath, [join(dir, 'chat.mjs'), home, lock], { stdio: 'ignore' });
  for (const until = Date.now() + 10_000; !clientsOf(home).length && Date.now() < until;) await sleep(50);
  assert.equal(clientsOf(home).length, 1, 'the client runs');
  const run = servedRun();
  run.home(home, async () => { for (const pid of clientsOf(home)) process.kill(pid); });
  endsWith(run, { timers: [], chats: [{ close: () => chat.kill(), ended: new Promise((ok) => chat.once('exit', ok)), kill: () => chat.kill('SIGKILL') }], made: [home] });
  await run.stop();
  await sleep(1500);
  assert.deepEqual(processesNaming(home).map((p) => p.command), []);
  assert.equal(existsSync(home), false);
});

test('an amount that may not carry one evening is said, with one that would', () => {
  assert.equal(shortOf({ maxUsd: 5, seats: 6 }), null);
  assert.match(shortOf({ maxUsd: 3, seats: 6 }), /--max-usd 3 is \$0\.50 a seat and may not carry one evening.*\$5 would carry 6 seats/);
});

test('what a run made goes by its own path; kept, it still loses its link to the sign-in', (t) => {
  const dir = mkdtempSync(join(tmpdir(), 'rehearsal-made-')), signIn = join(dir, 'sign-in');
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  mkdirSync(signIn); writeFileSync(join(signIn, 'login'), 'x');
  const home = (name) => { mkdirSync(join(dir, name, 'Library'), { recursive: true }); symlinkSync(signIn, join(dir, name, 'Library/Keychains')); return join(dir, name); };
  const gone = home('home-1'), kept = home('home-2'), other = home('home-3');
  clearMade([gone]); clearMade([kept], { keep: true });
  assert.deepEqual([gone, kept, join(kept, 'Library/Keychains'), join(other, 'Library/Keychains')].map((f) => existsSync(f)), [false, true, false, true]);
  assert.equal(readFileSync(join(signIn, 'login'), 'utf8'), 'x');
});

test('a seat gets a turn only while its share pays for one as dear as its dearest', () => {
  assert.deepEqual([[0, 0], [0.2, 0.2], [0.3, 0.2], [0.6, 0.1]].map(([usd, dearest]) => turnFits({ usd, dearest, capUsd: 0.5 })), [true, true, false, false]);
});

test('a cast\'s thing is the one of its kind nearest to where the cast says', () => {
  const nodes = [{ id: 'a-1', kind: 'eden:card_table@x', at: [0, 0, 0] }, { id: 'a-2', kind: 'eden:card_table@x', at: [107, 0, 7] }];
  assert.deepEqual(thingsIn(nodes, { cards: { kind: 'eden:card_table', near: [106, 7] } }), { cards: 'a-2' });
  assert.throws(() => thingsIn(nodes, { band: { kind: 'eden:band' } }), /no eden:band/);
  // in a room, a thing's place counts from the room: the town's own drums 91 m off were picked for the band's (#9697)
  const rooms = [{ id: 'far', kind: 'eden:drum_kit', at: [92, 0, -31] }, { id: 'hall', at: [101, 0, 60] }, { id: 'near', parent: 'hall', kind: 'eden:drum_kit', at: [1.5, 0, 0.9] }];
  assert.deepEqual(thingsIn(rooms, { drums: { kind: 'eden:drum_kit', near: [102, 60] } }), { drums: 'near' });
});

test('a step with arrive_s sets out as long before it as the walk there is expected to take', () => {
  const nodes = [{ id: 'g', at: [0, 0, 0] }, { id: 'h', parent: 'g', at: [100, 0, 60] }, { id: 'b', parent: 'h', at: [1, 0, -1] }];
  assert.deepEqual(whereIs(nodes, 'b'), [101, 59]);
  const steps = [{ arrive_s: -30, to: 'band', do: ['join', '{band}'] }, { at_s: 15, do: ['look'] }];
  assert.deepEqual(setOut(steps, { band: [101, 59] }).map((s) => s.at_s), [-30 - Math.ceil(117 / 1.1), 15]);
  const bad = { ...readCast('band') }; bad.seats = [{ ...bad.seats[0], stand_in: [{ arrive_s: -30, to: 'nowhere', do: ['look'] }] }, ...bad.seats.slice(1)];
  assert.match(castErrors(bad).join('; '), /arrive_s and to/);
});
