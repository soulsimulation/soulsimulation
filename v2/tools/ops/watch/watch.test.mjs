// The watcher (Engine v2 O15, #2808): node --test v2/tools/ops/watch/watch.test.mjs
// Real look servers on temporary worlds roots, real requests, the waits between looks skipped.
import assert from 'node:assert/strict';
import { execFile, spawnSync } from 'node:child_process';
import { promisify } from 'node:util';
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync, utimesSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { readWorlds } from '../health/read.mjs';
import { PRICES, money, unitPrices, utcDay } from '../cost/cost.mjs';
import { DAY_MS, GATEWAY, KEPT_LINES, SERVICES, TOLD_OTHERWISE, daily, look, report, serve, services } from './look.mjs';
import { ISSUE_TITLE, TEST_LINE, dailyMarkdown, facts, factsMarkdown, lateParts, lookAt, openState, publicNames, publicText, readState, reportSince, room, run, runWithState, scrubAddresses, sealState, sinceMarkdown, sink, standing, stateKey, tickShare, worldList } from './watch.mjs';

const W = (n) => `00aa${n}-01-0`;

/** A worlds root with fake worlds: `set(world, {state, ticks, written, ageMs, oldestUs, stream, backup, shipping, archive, stream_backup, kept_words})` writes its files as O1 and O4 would. */
function machine() {
  const root = mkdtempSync(join(tmpdir(), 'o15-'));
  for (const d of ['health', 'worlds', 'cache', 'directory/alarms', 'cgroup']) mkdirSync(join(root, d), { recursive: true });
  const worlds = {}, units = {}, calls = [], fs = { free: 50, total: 100 * 2 ** 30 };
  const write = (w) => {
    const s = worlds[w];
    writeFileSync(join(root, 'health', `${w}.json`), JSON.stringify({ state: s.state, count: s.starts ?? 1, failures: 0, last_exit: s.lastExit ?? null }));
    if (s.health === false) return;
    mkdirSync(join(root, 'worlds', w), { recursive: true });
    writeFileSync(join(root, 'worlds', w, 'health.json'), JSON.stringify({
      at_unix_ms: Date.now() - (s.ageMs ?? 0), written: s.written, budget_us: 50_000, ticks: { count: s.ticks }, over_budget: s.over ?? 0,
      queues: { arrivals: { items: s.oldestUs ? 1 : 0, oldest_us: s.oldestUs ?? 0 } },
      ...(s.memory ? { memory: s.memory } : {}),
      ...(s.stream ? { stream: s.stream } : {}),
      ...(s.parts ? { stream_named: s.parts } : {}),
      ...(s.backup ? { backup: s.backup } : {}),
      ...(s.shipping ? { shipping: s.shipping } : {}),
      ...(s.archive ? { archive: s.archive } : {}),
      ...(s.stream_backup ? { stream_backup: s.stream_backup } : {}),
      ...(s.kept_words ? { kept_words: s.kept_words } : {}),
    }));
  };
  return {
    root,
    alarms: join(root, 'directory', 'alarms', 'local'),
    directoryFile: join(root, 'directory.json'),
    /** What the directory writes of its own copies (#9853), `ageMs` ago. */
    directory(backup, ageMs = 0) { writeFileSync(this.directoryFile, JSON.stringify({ at_unix_ms: Date.now() - ageMs, backup })); },
    cgroup: join(root, 'cgroup'),
    routes: join(root, 'routes.json'),
    /** The slice's files as the kernel writes them (M10). */
    slice({ anon, max = 'max', kills = 0 }) {
      writeFileSync(join(root, 'cgroup', 'memory.stat'), `anon ${Math.round(anon)}\nfile 4096\n`);
      writeFileSync(join(root, 'cgroup', 'memory.max'), `${max}\n`);
      writeFileSync(join(root, 'cgroup', 'memory.events'), `low 0\nhigh 0\nmax 9\noom 3\noom_kill ${kills}\noom_group_kill 0\n`);
    },
    /** One world's own cgroup kill counter. */
    worldKills(w, n) {
      mkdirSync(join(root, 'cgroup', `worldd@${w}.service`), { recursive: true });
      writeFileSync(join(root, 'cgroup', `worldd@${w}.service`, 'memory.events'), `oom 0\noom_kill ${n}\n`);
    },
    /** A unit's own folder under the slice, as the kernel writes it (#6526): `peak` null leaves `memory.peak` out (an older kernel). */
    unitFiles(unit, { anon, current, peak = null, max = 'max', tasks, usec }) {
      const dir = join(root, 'cgroup', `${unit}.service`);
      mkdirSync(dir, { recursive: true });
      writeFileSync(join(dir, 'memory.stat'), `anon ${anon}\nfile 4096\n`);
      writeFileSync(join(dir, 'memory.current'), `${current}\n`);
      if (peak != null) writeFileSync(join(dir, 'memory.peak'), `${peak}\n`);
      writeFileSync(join(dir, 'memory.max'), `${max}\n`);
      writeFileSync(join(dir, 'pids.current'), `${tasks}\n`);
      writeFileSync(join(dir, 'cpu.stat'), `usage_usec ${usec}\nuser_usec ${usec - 1}\nsystem_usec 1\n`);
    },
    /** A line of the supervisor's restart record, as O1 writes it. */
    log(w, line) { writeFileSync(join(root, 'health', `${w}.log`), `${line}\n`, { flag: 'a' }); },
    set(w, s) { worlds[w] = { written: 1, ticks: 1, ...worlds[w], ...s }; write(w); },
    /** One health write, as O4's thread does every 2 s; a ticking world counts 40 ticks meanwhile. */
    beat() {
      for (const [w, s] of Object.entries(worlds)) {
        if (s.health === false || s.frozen) continue;
        s.written += 1;
        if (!s.stalled) s.ticks += 40;
        write(w);
      }
    },
    sleep(w) { writeFileSync(this.alarms, `${w} 1900000000000000\n`); },
    /** A unit as systemd knows it (#6378): `{file, active, sub, restarts}`; a unit never set is one it does not know. */
    unit(name, u) { units[`${name}.service`] = { file: 'enabled', active: 'active', sub: 'running', restarts: 0, ...units[`${name}.service`], ...u }; },
    calls,
    /** A stand-in for `systemctl show <units> -p ...`: its blank-line blocks, in systemd's own order of keys. */
    systemctl(ids) {
      calls.push(ids);
      return ids.map((id) => {
        const u = units[id];
        return u ? `Id=${id}\nNRestarts=${u.restarts}\nLoadState=loaded\nActiveState=${u.active}\nSubState=${u.sub}\nUnitFileState=${u.file}\n`
          : `Id=${id}\nNRestarts=0\nLoadState=not-found\nActiveState=inactive\nSubState=dead\nUnitFileState=\n`;
      }).join('\n');
    },
    /** The worlds root's file system: `free` percent of `total` bytes. */
    disk(free, total = fs.total) { Object.assign(fs, { free, total }); },
    statfs: () => ({ bsize: 4096, blocks: fs.total / 4096, bavail: Math.round((fs.total * fs.free) / 100 / 4096) }),
    /** The slice's task counter and cap. */
    pids(current, max = 'max') {
      writeFileSync(join(root, 'cgroup', 'pids.current'), `${current}\n`);
      writeFileSync(join(root, 'cgroup', 'pids.max'), `${max}\n`);
    },
  };
}

async function instance(name, m) {
  const server = serve({ root: m.root, alarms: m.alarms, directory: m.directoryFile, cgroup: m.cgroup, routes: m.routes, token: 'look-token', pause: async () => m.beat(), systemctl: (ids) => m.systemctl(ids), statfs: m.statfs });
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  const port = server.address().port;
  return { server, port, inst: { name, url: `http://127.0.0.1:${port}/ops/watch`, token_env: 'LOOK_TOKEN' } };
}

const env = { LOOK_TOKEN: 'look-token' };

test('a look: down, stalled, lag, restart-loop; asleep and stopped are healthy; the last look reaches the page (A4)', async () => {
  const m = machine();
  m.set(W(1), { state: 'running' });
  m.set(W(2), { state: 'running', frozen: true, ageMs: 30_000 });          // killed and held down: no health written
  m.set(W(3), { state: 'running', stalled: true });                       // its clock stuck, its health thread alive
  m.set(W(4), { state: 'running', oldestUs: 9_000_000 });                  // an act waiting 9 s
  m.set(W(5), { state: 'restart-loop', starts: 5, lastExit: 'oom-kill', health: false });
  m.set(W(6), { state: 'stopped', frozen: true, ageMs: 600_000 });         // a planned stop
  m.set(W(7), { state: 'running', frozen: true, ageMs: 600_000 });         // gone to sleep: the directory says so
  m.sleep(W(7));
  m.set(W(8), { state: 'asleep', frozen: true, ageMs: 600_000 });          // gone to sleep: its health record says so (#6377)
  m.set(W(9), { state: 'held', lastExit: 'held: pin.missing: record-missing: w/x', frozen: true, ageMs: 600_000 }); // #7783
  const t = Date.now();
  const r = await look(m.root, { alarms: m.alarms, now: () => t, pause: async () => m.beat() });
  const trouble = Object.fromEntries(r.worlds.map((w) => [w.world, w.trouble]));
  assert.deepEqual(trouble, { [W(1)]: null, [W(2)]: 'down', [W(3)]: 'stalled', [W(4)]: 'lag', [W(5)]: 'restart-loop', [W(6)]: null, [W(7)]: null, [W(8)]: null, [W(9)]: 'held' });
  assert.equal(r.worlds.find((w) => w.world === W(9)).detail, 'held: pin.missing: record-missing: w/x', 'a held world is listed with its reason');
  assert.equal(r.worlds.find((w) => w.world === W(7)).state, 'asleep');
  assert.equal(r.worlds.find((w) => w.world === W(8)).state, 'asleep');
  assert.ok(readWorlds(m.root, t).every((row) => row.watcher === t), 'every row shows the last look');
});

test('a world asked for that does not come up is told after a minute, until it does (#9931)', async () => {
  const m = machine(), t = Date.now();
  for (const i of [1, 2, 3, 4]) { m.set(W(i), { state: i === 4 ? 'running' : 'asleep', ...(i === 4 ? {} : { frozen: true, ageMs: 600_000 }) }); if (i !== 4) m.sleep(W(i)); }
  const troubles = async () => Object.fromEntries((await look(m.root, { alarms: m.alarms, now: () => t, pause: async () => m.beat() })).worlds.map((w) => [w.world, w.trouble]));
  const none = { [W(1)]: null, [W(2)]: null, [W(3)]: null, [W(4)]: null };
  assert.deepEqual(await troubles(), none, 'no such file, as before the daemon that writes it');
  // Asked for 5 minutes ago; 40 s ago; never; and one that is up, whatever an old file says.
  writeFileSync(join(m.root, 'not-up.json'), JSON.stringify({ [W(1)]: t - 300_000, [W(2)]: t - 40_000, [W(4)]: t - 300_000 }));
  assert.deepEqual(await troubles(), { ...none, [W(1)]: 'not-waking' });
  // Up, though the daemon did not hear it say so: its line and its entry stay, its health record says it serves.
  m.set(W(1), { state: 'running', frozen: false, ageMs: 0 }); m.sleep(W(1));
  assert.deepEqual(await troubles(), none, 'a world that serves is never told as not waking');
  m.set(W(1), { state: 'asleep', frozen: true, ageMs: 600_000 }); m.sleep(W(1));
  assert.deepEqual(await troubles(), { ...none, [W(1)]: 'not-waking' });
  writeFileSync(join(m.root, 'not-up.json'), '{}\n');
  assert.deepEqual(await troubles(), none, 'told as well again');
  writeFileSync(join(m.root, 'not-up.json'), '{"cut');
  assert.deepEqual(await troubles(), none, 'an unreadable file says nothing');
});

test('a world asleep that nothing wakes is told after a minute, a stopped one never', async () => {
  const m = machine(), t = Date.now();
  for (const i of [1, 2, 3, 4]) m.set(W(i), { state: i === 3 ? 'stopped' : 'asleep', frozen: true, ageMs: 600_000 });
  m.sleep(W(4));
  const troubles = async () => Object.fromEntries((await look(m.root, { alarms: m.alarms, now: () => t, pause: async () => m.beat() })).worlds.map((w) => [w.world, w.trouble]));
  const none = { [W(1)]: null, [W(2)]: null, [W(3)]: null, [W(4)]: null };
  assert.deepEqual(await troubles(), none, 'no such file, as before the daemon that writes it');
  // Seen 5 minutes ago; 40 s ago; stopped since; asleep anew since.
  writeFileSync(join(m.root, 'no-alarm.json'), JSON.stringify({ [W(1)]: t - 300_000, [W(2)]: t - 40_000, [W(3)]: t - 300_000, [W(4)]: t - 300_000 }));
  assert.deepEqual(await troubles(), { ...none, [W(1)]: 'no-alarm' });
  writeFileSync(join(m.root, 'no-alarm.json'), '{"cut');
  assert.deepEqual(await troubles(), none, 'an unreadable file says nothing');
});

test('no look wakes a world: no request is made and a sleeping world\'s files are left as they are (A3)', async () => {
  const m = machine();
  m.set(W(1), { state: 'stopped', frozen: true, ageMs: 600_000 });
  m.sleep(W(1));
  const dir = join(m.root, 'worlds', W(1));
  const before = readdirSync(dir).map((f) => [f, statSync(join(dir, f)).mtimeMs, readFileSync(join(dir, f), 'utf8')]);
  const realFetch = globalThis.fetch;
  globalThis.fetch = () => { throw new Error('a look made a request'); };
  try {
    for (let i = 0; i < 3; i++) await look(m.root, { alarms: m.alarms, pause: async () => {} });
  } finally { globalThis.fetch = realFetch; }
  assert.deepEqual(readdirSync(dir).map((f) => [f, statSync(join(dir, f)).mtimeMs, readFileSync(join(dir, f), 'utf8')]), before);
  assert.equal(JSON.parse(readFileSync(join(m.root, 'health', `${W(1)}.json`), 'utf8')).state, 'stopped');
});

test('one message when a world is killed, its clock stalls or a machine is gone, one on recovery, none while down (A1)', async () => {
  const a = machine(), b = machine();
  a.set(W(1), { state: 'running' }); a.set(W(2), { state: 'running' }); b.set(W(3), { state: 'running' });
  const A = await instance('a', a), B = await instance('b', b);
  const sent = [], send = async (text) => (sent.push(text), true);
  const io = { sleep: async () => {}, env };
  let state = await run([A.inst, B.inst], {}, send, io);
  assert.deepEqual(sent, []);
  a.set(W(1), { frozen: true, ageMs: 30_000 });                 // killed and held down
  a.set(W(2), { stalled: true });                               // stalled clock
  B.server.close(); B.server.closeAllConnections();             // the whole instance unreachable
  state = await run([A.inst, B.inst], state, send, io);
  assert.equal(sent.length, 1);
  assert.match(sent[0], /world 00aa1-01-0 on a: down: no health written for 3\d s/);   // 30 s and the looks' own time
  assert.match(sent[0], /world 00aa2-01-0 on a: stalled/);
  assert.match(sent[0], /instance b: unreachable/);
  state = await run([A.inst, B.inst], state, send, io);
  assert.equal(sent.length, 1, 'nothing while it stays down');
  a.set(W(1), { frozen: false, ageMs: 0 }); a.set(W(2), { stalled: false });
  const B2 = serve({ root: b.root, alarms: b.alarms, cgroup: b.cgroup, routes: b.routes, token: 'look-token', pause: async () => b.beat(), systemctl: (ids) => b.systemctl(ids), statfs: b.statfs });
  await new Promise((r) => B2.listen(B.port, '127.0.0.1', r));
  state = await run([A.inst, B.inst], state, send, io);
  assert.equal(sent.length, 2);
  assert.match(sent[1], /^Souls recovered:/);
  for (const c of ['world 00aa1-01-0 on a', 'world 00aa2-01-0 on a', 'instance b']) assert.ok(sent[1].includes(`- ${c} (down since`), c);
  assert.deepEqual(state.checks, {});
  A.server.close(); B2.close();
});

test('#8431 a public stream that stopped, or still recovers 5 min after the start, is one alert; serving again is one recovery', async () => {
  const a = machine(), t = Date.now();
  for (const w of [W(1), W(2), W(3), W(4)]) a.set(w, { state: 'running', stream: { state: 'serving' } });
  write(a, W(1), t - 60 * MIN, ['start', 'ready']);
  write(a, W(2), t - 6 * MIN, ['start', 'ready']);      // recovering for 6 min: trouble
  write(a, W(3), t - 4 * MIN, ['start', 'ready']);      // recovering for 4 min: not yet
  write(a, W(4), t - 60 * MIN, ['start', 'ready']);     // degraded (the store refuses, it tries again): not judged here
  const A = await instance('a', a);
  const sent = [], send = async (text) => (sent.push(text), true);
  const io = { sleep: async () => {}, env };
  let state = await run([A.inst], {}, send, io);
  assert.deepEqual(sent, [], 'every stream serving');
  a.set(W(1), { stream: { state: 'stopped', fault: 'disk full' } });
  a.set(W(2), { stream: { state: 'recovering' } });
  a.set(W(3), { stream: { state: 'recovering' } });
  a.set(W(4), { stream: { state: 'degraded', fault: 'store refused', tries: 3, next_try_ms: 4000 } });
  state = await run([A.inst], state, send, io);
  assert.equal(sent.length, 1);
  assert.match(sent[0], /^Souls alert: a world or machine is in trouble\n/);
  assert.match(sent[0], /- world 00aa1-01-0 on a: stream: its public stream stopped: disk full/);
  assert.match(sent[0], /- world 00aa2-01-0 on a: stream: its public stream has not served since the world started, 6 min ago/);
  assert.doesNotMatch(sent[0], /00aa3-01-0|00aa4-01-0/);
  state = await run([A.inst], state, send, io);
  assert.equal(sent.length, 1, 'nothing while it stays so');
  for (const w of [W(1), W(2), W(3)]) a.set(w, { stream: { state: 'serving' } });
  state = await run([A.inst], state, send, io);
  assert.equal(sent.length, 2);
  assert.match(sent[1], /^Souls recovered:/);
  for (const w of [W(1), W(2)]) assert.ok(sent[1].includes(`- world ${w} on a (down since`), w);
  assert.deepEqual(state.checks, {});
  A.server.close();
});

test("#9923 kept words that cannot be read yet: one line with how many Souls' they are, asleep or awake, and one when none is left", async () => {
  const a = machine();
  a.set(W(1), { state: 'running' }); a.set(W(2), { state: 'asleep' }); a.set(W(3), { state: 'running' });
  const inbox = join(a.root, 'worlds', W(2), 'inbox'), file = (n) => join(inbox, `${String(n).repeat(64)}.json`);
  mkdirSync(inbox, { recursive: true });
  for (const f of [file(1), `${file(1)}.pending`, join(inbox, 'heard')]) writeFileSync(f, 'said to one Soul');
  const A = await instance('a', a), key = `words of world ${W(2)} on a`;
  const aside = async () => Object.fromEntries((await (await fetch(A.inst.url, { headers: { authorization: 'Bearer look-token' } })).json()).worlds.map((w) => [w.world, w.words_aside]));
  assert.deepEqual(await aside(), { [W(1)]: null, [W(2)]: 0, [W(3)]: null }, 'no folder is not known');
  const sent = [], send = async (text) => (sent.push(text), true), anyones = [], open = Object.assign(async (text) => (anyones.push(text), true), { public: true });
  const io = { sleep: async () => {}, env };
  let state = await run([A.inst], {}, send, io);
  assert.deepEqual(sent, []);
  // Two files of one Soul and one of another; the gateway wrote the first Soul's inbox afresh since.
  for (const f of [`${file(1)}.unread`, `${file(1)}.unread.2`, `${file(2)}.unread`]) writeFileSync(f, 'said to one Soul');
  assert.equal((await aside())[W(2)], 2);
  state = await run([A.inst], state, send, io);
  assert.deepEqual(sent, [`Souls alert: a world or machine is in trouble\n- ${key}: kept words of 2 Souls cannot be read yet`]);
  await run([A.inst], {}, open, io);
  assert.equal(anyones.length, 1);
  assert.match(anyones[0], /cannot be read yet$/);
  for (const secret of [W(2), '1111', 'json', 'said']) assert.ok(!anyones[0].includes(secret), secret);
  const now = async () => { state = await run([A.inst], state, send, io); return sent.splice(0); };
  sent.length = 0;
  rmSync(`${file(2)}.unread`);
  assert.deepEqual(await now(), [], 'fewer: not told');
  for (const n of [2, 3]) writeFileSync(`${file(n)}.unread`, '');
  assert.deepEqual(await now(), [], 'one more than was told: not told');
  const trouble = `Souls alert: a world or machine is in trouble\n- ${key}: `;
  writeFileSync(`${file(4)}.unread`, '');
  assert.deepEqual(await now(), [`${trouble}kept words of 4 Souls cannot be read yet`], 'twice as many as were told');
  assert.deepEqual(await now(), []);
  // A folder that is there and cannot be opened (here it is no folder) is told in its own words, and no folder says nothing.
  rmSync(inbox, { recursive: true });
  assert.deepEqual(await now(), [], 'what was told stays');
  writeFileSync(inbox, '');
  assert.equal((await aside())[W(2)], 'closed');
  assert.deepEqual(await now(), [`${trouble}the folder of its kept words cannot be opened`]);
  assert.deepEqual(await now(), []);
  rmSync(inbox); mkdirSync(inbox); writeFileSync(`${file(1)}.unread`, '');
  assert.deepEqual(await now(), [`${trouble}kept words of 1 Soul cannot be read yet`]);
  rmSync(`${file(1)}.unread`);
  state = await run([A.inst], state, send, io);
  assert.match(sent[0], new RegExp(`^Souls recovered:\n- ${key}: no file stands aside any more, each taken back or let go \\(down since`));
  assert.deepEqual(state.checks, {});
  A.server.close();
});

test('#8431 a stream degraded for over 15 min is one alert, timed from the run that first saw it; serving is one recovery', async () => {
  const a = machine();
  a.set(W(1), { state: 'running', stream: { state: 'serving' } });
  a.set(W(2), { state: 'running', stream: { state: 'serving' } });
  const A = await instance('a', a);
  const sent = [], send = async (text) => (sent.push(text), true);
  let clock = Date.now();
  const io = { sleep: async () => {}, env, now: () => clock };
  let state = await run([A.inst], {}, send, io);
  a.set(W(1), { stream: { state: 'degraded', fault: 'store refused', tries: 3, next_try_ms: 4000 } });
  const first = clock += 5 * MIN;
  state = await run([A.inst], state, send, io);
  assert.equal(state.degraded['stream of world 00aa1-01-0 on a'], first, 'first seen degraded');
  for (const step of [5, 5]) { clock += step * MIN; state = await run([A.inst], state, send, io); }
  assert.deepEqual(sent, [], '10 min degraded: not yet');
  clock += 6 * MIN;                                       // 16 min since first seen
  state = await run([A.inst], state, send, io);
  assert.equal(sent.length, 1);
  assert.match(sent[0], /- stream of world 00aa1-01-0 on a: stream: its public stream has been degraded for 16 min, 3 tries refused: store refused/);
  assert.doesNotMatch(sent[0], /00aa2-01-0/);
  clock += 5 * MIN; state = await run([A.inst], state, send, io);
  assert.equal(sent.length, 1, 'nothing while it stays degraded');
  a.set(W(1), { stream: { state: 'serving' } });
  clock += 5 * MIN; state = await run([A.inst], state, send, io);
  assert.equal(sent.length, 2);
  assert.match(sent[1], /^Souls recovered:\n- stream of world 00aa1-01-0 on a \(down since/);
  assert.deepEqual(state.checks, {}); assert.equal(state.degraded, undefined, 'forgotten once serving');
  // Degraded again later is timed afresh.
  a.set(W(1), { stream: { state: 'degraded', fault: 'store refused', tries: 1, next_try_ms: 1000 } });
  clock += 5 * MIN; state = await run([A.inst], state, send, io);
  clock += 10 * MIN; state = await run([A.inst], state, send, io);
  assert.equal(sent.length, 2, 'a new spell of 10 min is not yet trouble');
  A.server.close();
});

// #9769: a world's copies off the machine. `off(n worlds)`: a machine whose worlds all ship well, but for `rows` {n: what
// its health file says instead}, and runs 5 min apart.
const WELL = { state: 'running', backup: { state: 'current' }, shipping: { state: 'current', waiting: 0, behind_s: 0 }, archive: { state: 'current', queued: 0 } };
async function off(t, n, rows = {}) {
  const a = machine();
  for (let i = 1; i <= n; i++) a.set(W(i), { ...WELL, ...rows[i] });
  const A = await instance('a', a), sent = [];
  t.after(() => { A.server.close(); A.server.closeAllConnections(); });
  let clock = Date.now(), state = {}, key = stateKey([A.inst], env);
  // `between`: what happens after each of the run's first two looks.
  const go = async (min = 5, between = async () => {}) => { clock += min * MIN; state = await run([A.inst], openState(JSON.parse(JSON.stringify(sealState(state, state.last && key))), key), async (text) => (sent.push(text), true), { sleep: between, env, now: () => clock }); return sent.length; };
  await go(0);
  return { a, inst: A.inst, sent, go, state: () => state };
}

test('#9769 one world whose backup or history is behind for 15 min is one alert, and one recovery', async (t) => {
  const m = await off(t, 5);
  // An older build gives no age of its history: the time since it was first seen counts.
  m.a.set(W(1), { archive: { state: 'behind', tries: 4, queued: 2 } });
  for (const min of [5, 5, 4]) assert.equal(await m.go(min), 0, 'under 15 min since first seen');
  // This world counts by itself, and is over the bar at the first look.
  m.a.set(W(2), { shipping: { state: 'current', waiting: 40, behind_s: 901 } });
  assert.equal(await m.go(0), 1);
  assert.match(m.sent[0], /^Souls alert: a world or machine is in trouble\n- backup of world 00aa2-01-0 on a: backup: its log is behind, for 15 min$/);
  assert.equal(await m.go(6), 2, 'and the first one by the time since it was first seen');
  assert.match(m.sent[1], /- backup of world 00aa1-01-0 on a: backup: its history is behind, for 15 min$/);
  for (let i = 0; i < 4; i++) assert.equal(await m.go(), 2, 'nothing while it stays so');
  // It stops while it is behind: nothing says that it is well, so no recovery is told.
  m.a.set(W(1), { state: 'stopped', frozen: true, ageMs: 600_000 });
  m.a.set(W(2), WELL);
  assert.equal(await m.go(), 3);
  assert.match(m.sent[2], /^Souls recovered:\n- backup of world 00aa2-01-0 on a \(down since .*\)$/);
  assert.equal(await m.go(), 3);
  m.a.set(W(1), { ...WELL, frozen: false, ageMs: 0 });
  assert.equal(await m.go(), 4);
  assert.match(m.sent[3], /^Souls recovered:\n- backup of world 00aa1-01-0 on a /);
  assert.deepEqual(m.state().checks, {});
  assert.equal(m.state().behind, undefined, 'and a new spell is timed afresh');
});

test('#9769 a claim that another process holds is told at once, whatever else is', async (t) => {
  const m = await off(t, 3);
  m.a.set(W(1), { backup: { state: 'claim-taken', stores_behind: 1, behind_s: 2 } });
  assert.equal(await m.go(), 1);
  assert.match(m.sent[0], /- claim of world 00aa1-01-0 on a: claim: another process holds the claim of world 00aa1-01-0, so what this one writes is not in its backup$/);
  assert.equal(await m.go(20), 1);
  // Only a write that went through shows that it holds the claim: not a silent store, not a start, not a bucket that fails.
  for (const backup of [{ state: 'claim-unread', stores_behind: 1, behind_s: 9 }, undefined, { state: 'behind', stores_behind: 1, behind_s: 9 }, { state: 'claim-taken', stores_behind: 1, behind_s: 2 }]) {
    m.a.set(W(1), { backup });
    assert.equal(await m.go(), 1, `${backup?.state}: neither recovered nor told again`);
  }
  m.a.set(W(1), WELL);
  assert.equal(await m.go(), 2);
  assert.match(m.sent[1], /^Souls recovered:\n- claim of world 00aa1-01-0 on a /);
});

test('#9769 a told backup is over when a look has seen it well, never when a start or a log that catches up says nothing', async (t) => {
  const m = await off(t, 4);
  m.a.set(W(1), { backup: { state: 'behind', stores_behind: 1, behind_s: 1000 }, shipping: { state: 'current', waiting: 80, behind_s: 1000 } });
  assert.equal(await m.go(), 1);
  assert.match(m.sent[0], /- backup of world 00aa1-01-0 on a: backup: its backup is behind \(1 of its stores\), its log is behind, for 17 min$/);
  // It starts again: no `backup` yet, then a log that still catches up.
  m.a.set(W(1), { backup: undefined, shipping: { state: 'recovering' }, archive: { state: 'recovering' } });
  assert.equal(await m.go(), 1);
  m.a.set(W(1), { ...WELL, shipping: { state: 'current', waiting: 60, behind_s: 400 } });
  assert.equal(await m.go(), 1);
  m.a.set(W(1), WELL);
  assert.equal(await m.go(), 2);
  assert.match(m.sent[1], /^Souls recovered:\n- backup of world 00aa1-01-0 on a /);
  assert.equal(m.state().behind, undefined);
});

test('#9769 short spells with everything shipped between them never add up, and a run without an answer forgets nothing', async (t) => {
  const m = await off(t, 5);
  const short = [{ backup: { state: 'behind', stores_behind: 1, behind_s: 3 } }, { backup: { state: 'claim-unread', stores_behind: 2, behind_s: 3 } },
    { archive: { state: 'behind', tries: 1, behind_s: 3 } }, { shipping: { state: 'current', waiting: 9, behind_s: 70 } }];
  // Each run finds a new spell of 3 s: of one kind five times, then of each in turn.
  for (let i = 0; i < 28; i++) {
    m.a.set(W(1), { ...WELL, ...short[i < 20 ? Math.floor(i / 5) : i % 4] });
    assert.equal(await m.go(), 0, `spell ${i}`);
  }
  // A start that waits for its store is timed by the watcher: from the first look, and anew once a look has seen it well.
  const waits = { ...WELL, shipping: { state: 'degraded', tries: 3, behind_s: 2 } };
  m.a.set(W(1), waits);
  for (const min of [5, 5]) assert.equal(await m.go(min), 0);
  let look = 0;
  assert.equal(await m.go(5, async () => m.a.set(W(1), look++ ? waits : WELL)), 0, 'well on the second look');
  for (const min of [5, 5]) assert.equal(await m.go(min), 0, 'under 15 min since then');
  // The machine gives no answer on one run: that is told, and the time goes on.
  const url = m.inst.url;
  m.inst.url = Object.assign(new URL(url), { port: 9 }).href;   // nothing answers there
  assert.equal(await m.go(3), 1);
  assert.match(m.sent[0], /- instance a: /);
  m.inst.url = url;
  assert.equal(await m.go(2), 3);
  assert.match(m.sent[1], /- backup of world 00aa1-01-0 on a: backup: its store gives no answer, for 15 min$/);
  assert.match(m.sent[2], /^Souls recovered:\n- instance a /);
});

test('#9769 a backup whose thread hangs or has ended is told after 15 min, whatever its last word says', async (t) => {
  const m = await off(t, 4), says = (state, last_pass_s) => m.a.set(W(1), { ...WELL, backup: { state, last_pass_s } });
  for (const [state, age] of [['current', 1], ['starting', 400], ['current', 899]]) {
    says(state, age);
    assert.equal(await m.go(), 0, `${state}, ${age} s`);
  }
  says('current', 901);
  assert.equal(await m.go(), 1);
  assert.match(m.sent[0], /- backup of world 00aa1-01-0 on a: backup: its backup has stopped looking at its stores, for 15 min$/);
  // Started again: its first look is under way, and until it has ended nothing has been seen well.
  for (const age of [2, 20, 300]) {
    says('starting', age);
    assert.equal(await m.go(), 1, `starting, ${age} s`);
  }
  says('current', 0);
  assert.equal(await m.go(), 2);
  assert.match(m.sent[1], /^Souls recovered:\n- backup of world 00aa1-01-0 on a /);
  says('starting', 1000);
  assert.equal(await m.go(), 3, 'one whose first look never ends');
});

test("#9769 a public stream's copy that is behind is told after 15 min, one that another process writes at once", async (t) => {
  const m = await off(t, 4), says = (stream_backup) => m.a.set(W(1), { ...WELL, stream_backup });
  says({ state: 'degraded', tries: 4, behind: 90, behind_s: 890 });
  assert.equal(await m.go(), 0);
  says({ state: 'degraded', tries: 5, behind: 95, behind_s: 1190 });
  assert.equal(await m.go(), 1);
  assert.match(m.sent[0], /- backup of world 00aa1-01-0 on a: backup: its public stream's copy is behind, for 20 min$/);
  says({ state: 'current' });
  assert.equal(await m.go(), 2);
  says({ state: 'fenced', fault: 'stream-fenced' });
  assert.equal(await m.go(), 3);
  assert.match(m.sent[2], /- claim of world 00aa1-01-0 on a: claim: another process has written the copy of the public stream of world 00aa1-01-0 in the store, so this one no longer writes it$/);
  // Its claim is held all the while, and a stream that starts again says nothing: neither ends it.
  for (const s of [undefined, { state: 'degraded', tries: 1, behind: 3, behind_s: 2 }]) {
    says(s);
    assert.equal(await m.go(), 3);
  }
  says({ state: 'current' });
  assert.equal(await m.go(), 4);
  assert.match(m.sent[3], /^Souls recovered:\n- claim of world 00aa1-01-0 on a /);
});

test('#9986 words held back are told after 15 min, once, and beside a backup that is behind; a word that is lost for good is not', async (t) => {
  const m = await off(t, 4), says = (kept_words, more = {}) => m.a.set(W(1), { ...WELL, kept_words, ...more });
  says({ lost: 1, held_back: 0, damaged: 0 });
  for (let i = 0; i < 5; i++) assert.equal(await m.go(), 0, 'nothing to be done');
  // A save mends them before it is told.
  says({ lost: 0, held_back: 7, damaged: 0 });
  assert.equal(await m.go(), 0);
  says({ lost: 0, held_back: 0, damaged: 0 });
  assert.equal(await m.go(), 0);
  says({ lost: 1, held_back: 7, damaged: 0 });
  for (let i = 0; i < 3; i++) assert.equal(await m.go(), 0, `${i * 5} min`);
  assert.equal(await m.go(), 1);
  assert.match(m.sent[0], /- word store of world 00aa1-01-0 on a: word store: its files are damaged \(7 words held back, 1 lost\), for 15 min$/);
  says({ lost: 1, held_back: 9, damaged: 0 }, { backup: { state: 'behind', stores_behind: 1, behind_s: 1000 } });
  assert.equal(await m.go(), 2);
  assert.match(m.sent[1], /- backup of world 00aa1-01-0 on a: backup: its backup is behind/);
  says({ lost: 1, held_back: 0, damaged: 0 });
  assert.equal(await m.go(), 3);
  assert.match(m.sent[2], /^Souls recovered:\n/);
  assert.match(m.sent[2], /- word store of world 00aa1-01-0 on a /);
  // Damaged under a running world, which costs it nothing yet.
  says({ lost: 0, held_back: 0, damaged: 2 });
  for (let i = 0; i < 4; i++) await m.go();
  assert.match(m.sent[3], /word store: its files are damaged \(0 words held back, 0 lost\), for 15 min$/);
});

test('#9769 a bucket setting that is lost is told at once, one that was never there is not', async (t) => {
  const m = await off(t, 4), none = { backup: { state: 'off' } };
  m.a.set(W(4), none);
  assert.equal(await m.go(), 1, 'the one that had a bucket');
  assert.match(m.sent[0], /- backup setting of world 00aa4-01-0 on a: backup: the setting of its bucket is gone, so nothing of world 00aa4-01-0 is copied off the machine any more; it was there until 2\d\d\d-.* UTC$/);
  m.a.set(W(4), { backup: undefined });
  assert.equal(await m.go(), 1, 'a start that has not said yet');
  m.a.set(W(4), WELL);
  assert.equal(await m.go(), 2);
  assert.match(m.sent[1], /^Souls recovered:\n- backup setting of world 00aa4-01-0 on a /);
  // A release that loses it stops every world's.
  for (let i = 1; i <= 4; i++) m.a.set(W(i), none);
  assert.equal(await m.go(), 3);
  assert.match(m.sent[2], /in trouble\n- backup settings on a: backup: the setting of the bucket is gone, so nothing of 4 of 4 worlds is copied off the machine any more$/);
  assert.equal(await m.go(), 3);
  for (let i = 1; i <= 4; i++) m.a.set(W(i), WELL);
  assert.equal(await m.go(), 4);
  assert.deepEqual(m.state().checks, {});
  // A machine that never had one.
  const n = await off(t, 3, { 1: none, 2: none, 3: none });
  for (let i = 0; i < 3; i++) assert.equal(await n.go(), 0);
});

test('#9769 a store that is silent for every world is one message for the machine, and one recovery', async (t) => {
  const m = await off(t, 6), silent = (s) => ({ backup: { state: 'claim-unread', stores_behind: 3, behind_s: s }, shipping: { state: 'current', waiting: 9, behind_s: s } });
  // A world started while the store is silent never had its claim; one has no change of its own yet.
  for (let i = 1; i <= 4; i++) m.a.set(W(i), silent(60 * i));
  m.a.set(W(5), { backup: { state: 'current' }, shipping: { state: 'degraded', fault: 'store-unreachable', tries: 9 } });
  for (const min of [5, 5]) assert.equal(await m.go(min), 0);
  m.a.set(W(4), silent(16 * 60));
  assert.equal(await m.go(4), 1);
  assert.match(m.sent[0], /^Souls alert: a world or machine is in trouble\n- backups on a: backup: 5 of 6 worlds are behind, the longest for 16 min; most of them: its store gives no answer$/);
  assert.doesNotMatch(m.sent[0], /store-unreachable/, 'states and ages only');
  for (let i = 0; i < 5; i++) assert.equal(await m.go(), 1, 'nothing more while it lasts, for no world');
  // The store answers again: all but one ship, and that one is told by itself.
  for (const i of [1, 2, 3, 5]) m.a.set(W(i), WELL);
  m.a.set(W(4), { backup: { state: 'behind', stores_behind: 1, behind_s: 45 * 60 }, shipping: WELL.shipping });
  assert.equal(await m.go(), 3);
  assert.match(m.sent[1], /- backup of world 00aa4-01-0 on a: backup: its backup is behind \(1 of its stores\), for 45 min$/);
  assert.match(m.sent[2], /^Souls recovered:\n- backups on a \(down since .*\)$/);
  m.a.set(W(4), WELL);
  assert.equal(await m.go(), 4);
  assert.deepEqual(m.state().checks, {});
});

test('#9769 an archive that ended for good is told at once, one that is behind after 15 min, and one message when it is all of them', async (t) => {
  const m = await off(t, 5), ended = { archive: { state: 'stopped', fault: 'archive-missing: h/w/bundles/7' } };
  m.a.set(W(1), ended);
  assert.equal(await m.go(), 1, 'at once');
  assert.match(m.sent[0], /- archive of world 00aa1-01-0 on a: archive: the history of world 00aa1-01-0 is no longer written, and its log on the disk is no longer cut\. A restart may not mend it, and the world may not come up again: read archive\.fault in its health\.json first$/);
  assert.doesNotMatch(m.sent[0], /archive-missing|bundles/, 'the fault stays on the machine');
  assert.equal(await m.go(20), 1);
  // Its next start waits for the store first: that is no recovery yet.
  m.a.set(W(1), { archive: { state: 'recovering' } });
  assert.equal(await m.go(), 1);
  m.a.set(W(1), WELL);
  assert.equal(await m.go(), 2);
  assert.match(m.sent[1], /^Souls recovered:\n- archive of world 00aa1-01-0 on a /);
  // Behind heals by itself: only after 15 min.
  m.a.set(W(2), { archive: { state: 'behind', tries: 4, queued: 2 } });
  for (const min of [5, 5, 5]) assert.equal(await m.go(min), 2);
  assert.equal(await m.go(), 3);
  assert.match(m.sent[2], /- backup of world 00aa2-01-0 on a: backup: its history is behind, for 15 min$/);
  m.a.set(W(2), WELL);
  assert.equal(await m.go(), 4);
  // What ends them all.
  for (let i = 1; i <= 5; i++) m.a.set(W(i), ended);
  assert.equal(await m.go(), 5);
  assert.match(m.sent[4], /in trouble\n- archives on a: archive: the history of 5 of 5 worlds is no longer written, and their logs on the disk are no longer cut\. A restart may not mend it, and a world may not come up again: read archive\.fault in each health\.json first$/);
  // They all start again, and wait for the store: none has written anything yet, nor when the first has.
  for (let i = 1; i <= 5; i++) m.a.set(W(i), { archive: { state: 'recovering' } });
  assert.equal(await m.go(), 5);
  m.a.set(W(1), WELL);
  assert.equal(await m.go(), 5);
  for (let i = 1; i <= 5; i++) m.a.set(W(i), WELL);
  assert.equal(await m.go(), 6);
  assert.match(m.sent[5], /^Souls recovered:\n- archives on a \(down since .*\)$/);
  assert.deepEqual(m.state().checks, {});
});

test('#9769 worlds that go to sleep while the store is silent are no recovery of the machine', async (t) => {
  const m = await off(t, 3), silent = { backup: { state: 'claim-unread', stores_behind: 3, behind_s: 1200 } }, asleep = { state: 'stopped', frozen: true, ageMs: 600_000 };
  for (const i of [1, 2, 3]) m.a.set(W(i), silent);
  assert.equal(await m.go(), 1);
  assert.match(m.sent[0], /- backups on a: backup: 3 of 3 worlds are behind, the longest for 20 min; /);
  for (const i of [1, 2, 3]) {
    m.a.set(W(i), asleep);
    assert.equal(await m.go(), 1, `${i} asleep`);
  }
  m.a.set(W(1), { ...WELL, frozen: false, ageMs: 0 });
  assert.equal(await m.go(), 2);
  assert.match(m.sent[1], /^Souls recovered:\n- backups on a /);
});

// #9853: the directory's own copies. Its file says how they stand; `souls-directory` runs on this machine.
test("#9853 the directory's own backup that is behind, hangs or has ended is told, and its recovery only once it is seen well", async (t) => {
  const m = await off(t, 1), on = (s) => m.a.directory({ last_pass_s: 1, other_writer: false, ...s }), alert = (text) => `Souls alert: a world or machine is in trouble\n- ${text}`;
  m.a.unit('souls-directory', {});
  assert.equal(await m.go(), 0, 'a build that writes nothing');
  on({ state: 'current' });
  assert.equal(await m.go(), 0);
  assert.equal(await m.go(), 0);
  on({ state: 'behind', stores_behind: 2, behind_s: 14 * 60 });
  assert.equal(await m.go(), 0);
  on({ state: 'behind', stores_behind: 2, behind_s: 16 * 60 });
  assert.equal(await m.go(), 1);
  assert.equal(m.sent[0], alert("backup of the directory on a: backup: the copies of the directory's own files are behind, for 16 min"));
  // A start, no file, a directory that does not run: none of them is a recovery, nor another alert.
  for (const go of [() => on({ state: 'starting' }), () => rmSync(m.a.directoryFile), () => (on({ state: 'current' }), m.a.unit('souls-directory', { active: 'activating' }))]) {
    go();
    await m.go();
    assert.equal(m.sent.filter((s) => s.includes('of the directory')).length, 1);
  }
  m.a.unit('souls-directory', { active: 'active' });
  const n = m.sent.length;
  await m.go();
  assert.match(m.sent.slice(n).join('\n'), /- backup of the directory on a \(down since /);
  // Its thread hangs: its last word is old. The file itself may be the old one.
  let sent = m.sent.length;
  on({ state: 'current', last_pass_s: 16 * 60 });
  assert.equal(await m.go(), sent + 1);
  assert.equal(m.sent.at(-1), alert("backup of the directory on a: backup: the directory's own files are no longer looked at for a copy, for 16 min"));
  on({ state: 'current' });
  assert.equal(await m.go(), sent += 2);
  m.a.directory({ state: 'current', last_pass_s: 1, other_writer: false }, 16 * 60_000);
  assert.equal(await m.go(), sent += 1);
  assert.match(m.sent.at(-1), /no longer looked at for a copy, for 16 min$/);
  on({ state: 'current' });
  assert.equal(await m.go(), sent += 1);
  on({ state: 'stopped' });
  assert.equal(await m.go(), sent += 1);
  assert.equal(m.sent.at(-1), alert("backup of the directory on a: backup: the directory's own files are no longer copied off the machine: the thread that does it has ended"));
  assert.equal(await m.go(), sent, 'told once');
  // The directory moves to another machine: its unit is not this one's any more.
  m.a.unit('souls-directory', { file: 'disabled', active: 'inactive' });
  assert.equal(await m.go(), sent += 1);
  assert.match(m.sent.at(-1), /^Souls recovered:\n- backup of the directory on a \(no longer on the machine\)$/);
  assert.deepEqual(m.state().checks, {});
});

test('#9853 a second directory on the bucket, or a bucket setting that is gone, is told at once', async (t) => {
  const m = await off(t, 1), on = (s) => m.a.directory({ last_pass_s: 1, other_writer: false, ...s });
  m.a.unit('souls-directory', {});
  // One that never had a bucket has chosen so.
  m.a.directory({ state: 'off' });
  assert.equal(await m.go(), 0);
  on({ state: 'current' });
  assert.equal(await m.go(), 0);
  on({ state: 'current', other_writer: true });
  assert.equal(await m.go(), 1);
  assert.match(m.sent[0], /in trouble\n- claim of the directory on a: claim: a copy of the directory's own files in the bucket is not the one it put there: another directory writes to the same bucket, or somebody changed or removed the copy$/);
  assert.equal(await m.go(), 1);
  for (const state of ['starting', 'current']) {
    on({ state, other_writer: null });
    assert.equal(await m.go(), 1, `started again, ${state}: its copies put, and none looked at since`);
  }
  on({ state: 'current' });
  assert.equal(await m.go(), 2);
  assert.match(m.sent[1], /^Souls recovered:\n- claim of the directory on a /);
  m.a.directory({ state: 'off' });
  assert.equal(await m.go(), 3);
  assert.match(m.sent[2], /in trouble\n- backup setting of the directory on a: backup: the setting of its bucket is gone, so nothing of the directory's own files is copied off the machine any more; it was there until 2\d\d\d-.* UTC$/);
  on({ state: 'current' });
  assert.equal(await m.go(), 4);
  assert.deepEqual(m.state().checks, {});
});

test("#9853 the look says how the directory's copies stand only where a token guards it, and only what the watcher needs", async (c) => {
  const m = machine(), t = Date.now(), at = { alarms: m.alarms, cgroup: m.cgroup, routes: m.routes, directory: m.directoryFile, mark: false, now: () => t, pause: async () => {}, statfs: m.statfs };
  writeFileSync(m.directoryFile, JSON.stringify({ at_unix_ms: t - 30_000, backup: { state: 'behind', stores_behind: 1, behind_s: 60, last_pass_s: 2, other_writer: false, accounts: 7 }, more: 'x' }));
  const kept = { state: 'behind', stores_behind: 1, behind_s: 90, last_pass_s: 32, other_writer: false };
  assert.deepEqual((await look(m.root, { ...at, systemctl: null })).directory, kept);
  const other = await instance('a', m), url = new URL(other.inst.url);   // for its address alone
  c.after(() => { other.server.close(); other.server.closeAllConnections(); });
  for (const [token, want] of [['look-token', kept], ['', null]]) {
    const server = serve({ root: m.root, ...at, systemctl: null, token });
    c.after(() => { server.close(); server.closeAllConnections(); });
    await new Promise((r) => server.listen(0, url.hostname, r));
    url.port = server.address().port;
    const r = await fetch(url, { headers: { authorization: `Bearer ${token}` } });
    assert.deepEqual((await r.json()).directory, want, token || 'no token');
  }
  // Not where `souls-directory` does not run: what its file says is of another time.
  const units = (ids) => m.systemctl(ids);
  assert.equal((await look(m.root, { ...at, systemctl: units })).directory, null);
  m.unit('souls-directory', {});
  assert.deepEqual((await look(m.root, { ...at, systemctl: units })).directory, kept);
  for (const bad of ['', '{"backup":{"state":"current"}}', '{"at_unix_ms":1}', 'null']) {
    writeFileSync(m.directoryFile, bad);
    assert.equal((await look(m.root, { ...at, systemctl: null })).directory, null, bad);
  }
});

test("#9769 a world that slept through the machine's silent store is not told of it in its next start", async (t) => {
  const m = await off(t, 4), asleep = { state: 'stopped', frozen: true, ageMs: 600_000 };
  const silent = { backup: { state: 'claim-unread', stores_behind: 3, behind_s: 1200 } }, start = { state: 'running', backup: { state: 'claim-unread' }, shipping: { state: 'degraded' }, frozen: false, ageMs: 0 };
  m.a.set(W(1), start);
  for (const i of [2, 3, 4]) m.a.set(W(i), silent);
  assert.equal(await m.go(), 1);
  assert.match(m.sent[0], /- backups on a: backup: 4 of 4 worlds are behind, /);
  m.a.set(W(1), asleep);
  for (let i = 0; i < 8; i++) assert.equal(await m.go(), 1, 'asleep while the line is told');
  for (const i of [2, 3, 4]) m.a.set(W(i), WELL);
  assert.equal(await m.go(), 2);
  assert.match(m.sent[1], /^Souls recovered:\n- backups on a /);
  m.a.set(W(1), start);
  assert.equal(await m.go(), 2, 'the few seconds of a start');
  m.a.set(W(1), { ...WELL, frozen: false, ageMs: 0 });
  assert.equal(await m.go(), 2);
  assert.deepEqual(m.state().checks, {});
});

// The two channels a run may send to: the owner's own, and the open issue anybody reads. One watcher for each, at one machine.
test("#9769 the public issue says only that a world's saved copies need a look; the owner's channel says what is wrong", async (t) => {
  const a = machine(), own = [], open = [], say = (list, more) => Object.assign(async (text) => (list.push(text), true), more);
  for (let i = 1; i <= 5; i++) a.set(W(i), WELL);
  writeFileSync(a.routes, JSON.stringify({ schema: 'souls/world-routes/1', worlds: { eden: { gateway: 'http://127.0.0.1:1', stream: `/s/w/${W(1)}/views/x/` }, 'quiet-garden': { gateway: 'http://127.0.0.1:1', stream: `/s/w/${W(2)}/views/x/` } } }));
  const A = await instance('a', a);
  t.after(() => { A.server.close(); A.server.closeAllConnections(); });
  let clock = Date.parse('2026-12-08T09:00:00Z'), states = [{}, {}];
  // What each channel was sent by this run.
  const go = async (min = 5) => {
    clock += min * MIN;
    const io = { sleep: async () => {}, env, slugs: new Set(['eden']), now: () => clock }, n = [own.length, open.length];
    states = [await run([A.inst], states[0], say(own), io), await run([A.inst], states[1], say(open, { public: true }), io)];
    return [own.slice(n[0]), open.slice(n[1])];
  };
  const trouble = 'Souls alert: a world or machine is in trouble\n';
  assert.deepEqual(await go(0), [[], []]);
  // Every kind of trouble, each at one world alone: one sentence for all of them.
  const kinds = { 'another process holds the claim of eden': { backup: { state: 'claim-taken' } }, 'another process has written the copy': { stream_backup: { state: 'fenced' } }, 'the setting of its bucket is gone': { backup: { state: 'off' } },
    'the history of eden .* is no longer written': { archive: { state: 'stopped' } }, 'its history is behind': { archive: { state: 'behind', behind_s: 1000 } }, 'its log is behind': { shipping: { state: 'current', behind_s: 1000 } },
    'its backup is behind': { backup: { state: 'behind', stores_behind: 1, behind_s: 1000 } }, 'its store gives no answer': { backup: { state: 'claim-unread', stores_behind: 1, behind_s: 1000 } },
    'its backup has stopped looking at its stores': { backup: { state: 'current', last_pass_s: 1000 } }, "its public stream's copy is behind": { stream_backup: { state: 'degraded', behind_s: 1000 } } };
  const well = { ...WELL, backup: { state: 'current', last_pass_s: 1 }, stream_backup: { state: 'current' } };
  for (const [full, row] of Object.entries(kinds)) {
    a.set(W(1), row);
    const [mine, anyones] = await go();
    assert.equal(mine.length, 1);
    assert.match(mine[0], new RegExp(full));
    assert.deepEqual(anyones, [`${trouble}- eden on a: its saved copies need a look, since ${new Date(clock).toISOString().slice(0, 16).replace('T', ' ')} UTC`], full);
    a.set(W(1), well);
    assert.deepEqual((await go())[1], ['Souls recovered:\n- eden on a: its saved copies are in order again'], full);
  }
  // A second trouble of the same world, and the end of only one, are told to the owner alone.
  a.set(W(2), { backup: { state: 'claim-taken' } });
  assert.match((await go())[1][0], /\n- unlisted-1 on a: its saved copies need a look, since /);
  a.set(W(2), { archive: { state: 'stopped' } });
  let [mine, anyones] = await go();
  assert.match(mine[0], /- archive of world /);
  assert.deepEqual([mine.length, anyones], [1, []]);
  a.set(W(2), { backup: WELL.backup });
  [mine, anyones] = await go();
  assert.match(mine[0], /^Souls recovered:\n- claim of world /);
  assert.deepEqual([mine.length, anyones], [1, []]);
  a.set(W(2), WELL);
  assert.deepEqual((await go())[1], ['Souls recovered:\n- unlisted-1 on a: its saved copies are in order again']);
  // The whole machine; a world that stands still is told as ever, in the same message.
  for (let i = 1; i <= 5; i++) a.set(W(i), { backup: { state: 'off' } });
  a.set(W(3), { stalled: true });
  [mine, anyones] = await go();
  assert.match(mine[0], /- backup settings on a: backup: the setting of the bucket is gone, so nothing of 5 of 5 worlds is copied off the machine any more/);
  assert.match(anyones[0], /\n- unlisted-2 on a: stalled/);
  assert.match(anyones[0], /\n- half or more of the worlds on a: their saved copies need a look, since 2026-12-08 \d\d:\d\d UTC$/);
  for (let i = 1; i <= 5; i++) a.set(W(i), { ...WELL, stalled: false });
  assert.match((await go())[1][0], /\n- half or more of the worlds on a: their saved copies are in order again/);
  // One told by itself, then the machine with it among them: the end of its own is not the end of all.
  a.set(W(2), { archive: { state: 'behind', behind_s: 1000 } });
  assert.match((await go())[1][0], /\n- unlisted-1 on a: its saved copies need a look, since /);
  for (let i = 1; i <= 4; i++) a.set(W(i), { ...(i === 2 && { archive: { state: 'behind', behind_s: 1000 } }), backup: { state: 'claim-taken' } });
  assert.match((await go())[1][0], /\n- half or more of the worlds on a: their saved copies need a look, since /);
  a.set(W(2), { ...WELL, backup: { state: 'claim-taken' } });
  [mine, anyones] = await go();
  assert.match(mine[0], /^Souls recovered:\n- backup of world |^Souls recovered:\n- archive of world /);
  assert.deepEqual([mine.length, anyones], [1, []]);
  for (let i = 1; i <= 4; i++) a.set(W(i), WELL);
  assert.deepEqual((await go())[1], ['Souls recovered:\n- half or more of the worlds on a: their saved copies are in order again']);
  // The directory: not even its machine.
  a.unit('souls-directory', {});
  for (const own of [{ state: 'behind', behind_s: 1000 }, { state: 'stopped' }, { state: 'current', last_pass_s: 1000 }, { state: 'current', other_writer: true }, { state: 'off' }]) {
    a.directory(own);
    [mine, anyones] = await go();
    assert.match(mine[0], /- (backup|claim|backup setting) of the directory on a: .*the directory's own files/);
    assert.deepEqual(anyones.map((x) => x.replace(/\d{4}-.* UTC/, 'then')), [`${trouble}- the directory: its saved copies need a look, since then`]);
    a.directory({ state: 'current', last_pass_s: 1, other_writer: false });
    assert.deepEqual((await go())[1], ['Souls recovered:\n- the directory: its saved copies are in order again']);
  }
  for (const text of open) assert.doesNotMatch(text, /backup|claim|archive|history|bucket|store|process|behind|setting|quiet-garden|00aa/);
  assert.deepEqual(states.map((s) => s.checks), [{}, {}]);
});

test('#9769 the state between runs has no names of the checks of saved copies, and the next run knows them', async (t) => {
  const m = await off(t, 5), key = stateKey([m.inst], env), names = /backup|claim|archive|history|bucket|behind/;
  m.a.set(W(1), { backup: { state: 'claim-taken' }, archive: { state: 'behind', behind_s: 600 }, stalled: true });
  assert.equal(await m.go(), 1);
  const kept = sealState(m.state(), key), text = JSON.stringify(kept);
  assert.match(m.sent[0], names);
  assert.doesNotMatch(text, names);
  assert.deepEqual(Object.keys(kept.checks), [`world ${W(1)} on a`], 'every other check as ever');
  assert.deepEqual([kept.last.sent.length, kept.last.sent[0].split('\n').length], [1, 2]);
  assert.deepEqual(sealState({ ...m.state(), last: { ...m.state().last, sent: ['Souls recovered:\n- backups on a (down)', 'test'] } }, key).last.sent, ['test']);
  // Its length does not tell either.
  assert.equal(kept.sealed.length, sealState({ ...m.state(), checks: {}, behind: undefined, buckets: undefined }, key).sealed.length);
  assert.notEqual(kept.sealed, sealState(m.state(), key).sealed);
  const back = openState(JSON.parse(text), key);
  for (const k of ['checks', 'behind', 'buckets', 'kills', 'runs']) assert.deepEqual(back[k], JSON.parse(JSON.stringify(m.state()))[k], k);
  assert.ok(back.behind && back.buckets);
  // Another token, or none: what it knew of them is left out, and the rest stands.
  for (const other of [stateKey([m.inst], { LOOK_TOKEN: 'another' }), null]) {
    const { checks, behind, buckets, sealed } = openState(JSON.parse(text), other);
    assert.deepEqual([Object.keys(checks), behind, buckets, sealed], [[`world ${W(1)} on a`], undefined, undefined, undefined]);
  }
  // A state from before, and one of a run that has no token.
  assert.deepEqual(openState(m.state(), key), m.state());
  assert.equal(stateKey([{ name: 'a', url: 'x' }], env), null);
  assert.equal(sealState(m.state(), null), m.state());
});

test('#9769 a command on the machine says in full what is wrong with its copies, and changes nothing', async (t) => {
  const a = machine(), files = () => readdirSync(a.root, { recursive: true }).sort().map((f) => [f, statSync(join(a.root, f)).mtimeMs]);
  t.after(() => rmSync(a.root, { recursive: true, force: true }));
  a.set(W(1), { ...WELL, backup: { state: 'claim-taken' }, archive: { state: 'behind', behind_s: 65 * 60 } });
  a.set(W(2), { ...WELL, backup: { state: 'off' }, shipping: { state: 'recovering' } });
  a.set(W(3), WELL);
  a.set(W(4), { ...WELL, ageMs: 60_000 });
  a.set(W(5), { ...WELL, state: 'stopped', backup: { state: 'claim-taken' } });
  writeFileSync(a.routes, JSON.stringify({ schema: 'souls/world-routes/1', worlds: { eden: { gateway: 'http://127.0.0.1:1', stream: `/s/w/${W(1)}/views/x/` } } }));
  const before = files(), ask = (root) => spawnSync(process.execPath, ['v2/tools/ops/watch/watch.mjs', '--copies', '--root', root, '--routes', a.routes, '--directory-backup', a.directoryFile], { cwd: new URL('../../../..', import.meta.url), encoding: 'utf8' });
  const said = ask(a.root);
  assert.equal(said.status, 0, said.stderr);
  assert.deepEqual(said.stdout.trim().split('\n').map((l) => l.replace(/for \d+ s/, 'for N s')), [
    `- eden (world ${W(1)}): backup: its history is behind, for 1 h 5 min`,
    `- eden (world ${W(1)}): claim: another process holds the claim of eden (world ${W(1)}), so what this one writes is not in its backup`,
    `- world ${W(2)}: backup: its store gives no answer, since when is not known here`,
    `- world ${W(2)}: backup: no bucket is set, so nothing of it is copied off the machine`,
    `- world ${W(4)}: no health written for N s, so what it says of its copies is old`,
    '4 awake worlds asked, 5 troubles', 'the directory says nothing of its own copies here (it runs elsewhere, or is an older build)']);
  assert.deepEqual(files(), before);
  const own = () => ask(a.root).stdout.trim().split('\n').slice(5);
  a.directory({ state: 'behind', stores_behind: 1, behind_s: 300, last_pass_s: 1, other_writer: true });
  assert.deepEqual(own(), ["- the directory: backup: the copies of the directory's own files are behind, for 5 min",
    "- the directory: claim: a copy of the directory's own files in the bucket is not the one it put there: another directory writes to the same bucket, or somebody changed or removed the copy",
    '4 awake worlds and the directory asked, 7 troubles']);
  a.directory({ state: 'off' });
  assert.deepEqual(own(), ["- the directory: backup: no bucket is set, so nothing of the directory's own files is copied off the machine", '4 awake worlds and the directory asked, 6 troubles']);
  a.directory({ state: 'current', last_pass_s: 1, other_writer: false });
  assert.deepEqual(own(), ['4 awake worlds and the directory asked, 5 troubles']);
  assert.equal(ask(join(a.root, 'health')).status, 2, 'no worlds there');
});

test('#9769 a short spell, a world with no store or no bucket, and an older build send nothing', async (t) => {
  const no = { shipping: undefined, archive: undefined };
  const m = await off(t, 5, { 2: { backup: { state: 'no-store' }, ...no }, 3: { backup: { state: 'off' }, ...no }, 4: { backup: undefined, ...no }, 5: { backup: { state: 'off' } } });
  for (let i = 0; i < 6; i++) {
    m.a.set(W(1), i % 2 ? WELL : { backup: { state: 'behind', stores_behind: 1, behind_s: 200 }, shipping: { state: 'current', waiting: 2, behind_s: 14 } });
    assert.equal(await m.go(10), 0);
  }
  assert.deepEqual(standing({ backup: null, log: { state: 'current' } }).backup.log, { bad: null, ms: null, well: true }, 'a build that gives no age of its log');
});

test('a deploy\'s restart, a planned stop and a sleeping world send nothing (A2)', async () => {
  const a = machine();
  a.set(W(1), { state: 'running' }); a.set(W(2), { state: 'running' }); a.set(W(3), { state: 'running' });
  const A = await instance('a', a);
  const sent = [], send = async (text) => (sent.push(text), true);
  let state = await run([A.inst], {}, send, { sleep: async () => {}, env });
  // A deploy restarts the world: its old health file is stale and the supervisor says restarting for the first look,
  // then the new process writes with its count from zero.
  a.set(W(1), { state: 'restarting', frozen: true, ageMs: 15_000 });
  let gap = 0;
  const restartAfterFirstLook = async () => { if (gap++ === 0) a.set(W(1), { state: 'running', frozen: false, ageMs: 0, ticks: 0, written: 1 }); };
  a.set(W(2), { state: 'stopped', frozen: true, ageMs: 120_000 });                  // a planned stop
  a.set(W(3), { state: 'stopped', frozen: true, ageMs: 120_000 }); a.sleep(W(3));   // gone to sleep
  state = await run([A.inst], state, send, { sleep: restartAfterFirstLook, env });
  assert.deepEqual(state.last.seen[`world ${W(1)} on a`].map((v) => v && v.split(':')[0]), ['down', null, null]);
  state = await run([A.inst], state, send, { sleep: async () => {}, env });
  assert.deepEqual(sent, []);
  assert.deepEqual(state.checks, {});
  A.server.close();
});

test('a message that is not delivered is sent again next run', async () => {
  const a = machine();
  a.set(W(1), { state: 'running', frozen: true, ageMs: 30_000 });
  const A = await instance('a', a);
  const tries = [];
  let state = await run([A.inst], {}, async (t) => (tries.push(t), false), { sleep: async () => {}, env });
  assert.deepEqual(state.checks, {});
  state = await run([A.inst], state, async (t) => (tries.push(t), true), { sleep: async () => {}, env });
  const age = (t) => t.replace(/for \d+ s/, 'for N s');   // the second run sees the world down a little longer
  assert.equal(tries.length, 2); assert.equal(age(tries[0]), age(tries[1]));
  assert.ok(state.checks[`world ${W(1)} on a`]);
  A.server.close();
});

test('a look without the watcher\'s token is refused', async () => {
  const A = await instance('a', machine());
  assert.equal((await fetch(A.inst.url)).status, 401);
  A.server.close();
});

const GiB = 2 ** 30;

test('M10.1 a look reports the slice\'s anonymous memory against its cap and every kill counter, from files only', async () => {
  const m = machine();
  m.set(W(1), { state: 'running' }); m.set(W(2), { state: 'running' });
  m.slice({ anon: 20 * GiB, max: 24 * GiB, kills: 1403 });
  m.worldKills(W(1), 0); m.worldKills(W(2), 2);
  const t = Date.now();
  m.log(W(1), `${t - 20 * 60_000} start`);                         // outside the 15 minutes
  m.log(W(1), `${t - 10 * 60_000} start`); m.log(W(1), `${t - 9 * 60_000} exit oom-kill (killed KILL)`);
  m.log(W(1), `${t - 9 * 60_000} start`); m.log(W(1), `${t - 8 * 60_000} ready`);
  writeFileSync(m.routes, JSON.stringify({ schema: 'souls/world-routes/1', worlds: { eden: { gateway: 'http://127.0.0.1:1', stream: `/s/w/${W(1)}/views/x/` } } }));
  const before = readdirSync(m.cgroup, { recursive: true }).map((f) => [f, statSync(join(m.cgroup, f)).mtimeMs]);
  const r = await look(m.root, { alarms: m.alarms, cgroup: m.cgroup, routes: m.routes, now: () => t, pause: async () => m.beat() });
  assert.deepEqual(r.memory, { anon_bytes: 20 * GiB, cap_bytes: 24 * GiB, oom_kill: 1403 });
  const [a, b] = r.worlds;
  assert.deepEqual([a.name, a.oom_kill, a.starts_15m, a.last_oom_ms], ['eden', 0, 2, t - 9 * 60_000]);
  assert.deepEqual([b.name, b.oom_kill, b.starts_15m, b.last_oom_ms], [null, 2, 0, null]);
  assert.deepEqual(readdirSync(m.cgroup, { recursive: true }).map((f) => [f, statSync(join(m.cgroup, f)).mtimeMs]), before, 'nothing written under the cgroup');
  m.slice({ anon: 1, max: 'max' });
  assert.equal((await look(m.root, { alarms: m.alarms, cgroup: m.cgroup, routes: m.routes, mark: false, pause: async () => {} })).memory.cap_bytes, null, 'no cap: nothing to judge');
});

// Memory alone: at 84 % of the cap the machine is already `full` by the directory's rule (#6378), so these runs hold
// `full` off with a reserve no machine reaches.
const memoryOnly = { reserveGb: -Infinity };

test('M10.2 memory: one message at 85 % of the cap on all three looks, none below or on fewer looks, one recovery', async () => {
  const m = machine();
  m.set(W(1), { state: 'running' });
  m.slice({ anon: 0.84 * 24 * GiB, max: 24 * GiB });
  const A = await instance('a', m);
  const sent = [], send = async (text) => (sent.push(text), true);
  let state = await run([A.inst], {}, send, { sleep: async () => {}, env, ...memoryOnly });
  assert.deepEqual(sent, [], '84 %: nothing');
  let k = 0;
  state = await run([A.inst], state, send, { sleep: async () => { if (k++ === 0) m.slice({ anon: 0.9 * 24 * GiB, max: 24 * GiB }); }, env, ...memoryOnly });
  assert.deepEqual(sent, [], 'over on two looks of three: nothing');
  state = await run([A.inst], state, send, { sleep: async () => {}, env, ...memoryOnly });
  assert.equal(sent.length, 1);
  assert.match(sent[0], /^Souls alert: a world or machine is in trouble\n- memory on a: memory: 90 % of the cap \(21\.6 of 24\.0 GB\), alert at 85 %/);
  state = await run([A.inst], state, send, { sleep: async () => {}, env, ...memoryOnly });
  assert.equal(sent.length, 1, 'nothing while it stays over');
  m.slice({ anon: 12 * GiB, max: 24 * GiB });
  state = await run([A.inst], state, send, { sleep: async () => {}, env, ...memoryOnly });
  assert.equal(sent.length, 2);
  assert.match(sent[1], /^Souls recovered:\n- memory on a \(down since/);
  assert.equal((await run([A.inst], {}, async () => true, { sleep: async () => {}, env, memoryPct: 40, ...memoryOnly })).checks['memory on a'].reason.split(':')[0], 'memory', 'the threshold is the watcher\'s, lowered for a drill');
  A.server.close();
});

test('the routes table and its lock: a damaged file, a bad row and an old lock are told once each, and their end; a writer\'s moment is not', async () => {
  const m = machine();
  m.set(W(1), { state: 'running' });
  const good = JSON.stringify({ schema: 'souls/world-routes/1', worlds: { eden: { gateway: 'http://127.0.0.1:1', stream: `/s/w/${W(1)}/views/x/` } } });
  writeFileSync(m.routes, good); mkdirSync(`${m.routes}.lock`);
  const A = await instance('a', m), sent = [], send = async (text) => (sent.push(text), true);
  let state = {}; const go = async () => { sent.length = 0; state = await run([A.inst], state, send, { sleep: async () => {}, env }); return sent.join('\n'); };
  assert.equal(await go(), '', 'a lock just taken');
  const old = new Date(Date.now() - 4 * 60_000); utimesSync(`${m.routes}.lock`, old, old);
  assert.match(await go(), /- routes lock on a: routes lock: held for 4 min: no world can be made, archived or restored/);
  assert.equal(await go(), '', 'once');
  rmSync(`${m.routes}.lock`, { recursive: true }); writeFileSync(m.routes, good.slice(0, 40));
  const cut = await go(); assert.match(cut, /- routes on a: routes: the table the worlds are reached by is cut or damaged/); assert.match(cut, /- routes lock on a \(down since/);
  writeFileSync(m.routes, JSON.stringify({ schema: 'souls/world-routes/1', worlds: { eden: JSON.parse(good).worlds.eden, secret: 7 } }));
  await go(); assert.equal(state.checks?.['routes on a'] === undefined, false, 'still down, by its bad row'); assert.doesNotMatch(JSON.stringify(state), /secret/);
  writeFileSync(m.routes, good); assert.match(await go(), /- routes on a \(down since/);
  A.server.close();
});

test('M10.2 killed: said once, with the world\'s name, when a kill counter rose or a new oom exit is recorded', async () => {
  const m = machine();
  m.set(W(1), { state: 'running' }); m.set(W(2), { state: 'running' });
  m.slice({ anon: GiB, max: 24 * GiB, kills: 1390 });
  m.log(W(1), `${Date.now() - 3_600_000} exit oom-kill (killed KILL)`);   // an old kill: the first run only learns it
  writeFileSync(m.routes, JSON.stringify({ schema: 'souls/world-routes/1', worlds: { eden: { gateway: 'http://127.0.0.1:1', stream: `/s/w/${W(1)}/views/x/` } } }));
  const A = await instance('a', m);
  const sent = [], send = async (text) => (sent.push(text), true);
  let state = await run([A.inst], {}, send, { sleep: async () => {}, env });
  assert.deepEqual(sent, [], 'the first run learns the counters');
  m.slice({ anon: GiB, max: 24 * GiB, kills: 1391 });
  m.log(W(1), `${Date.now()} exit oom-kill (killed KILL)`); m.log(W(1), `${Date.now()} start`);
  state = await run([A.inst], state, send, { sleep: async () => {}, env });
  assert.equal(sent.length, 1);
  assert.match(sent[0], /^Souls alert: the kernel ended a world for memory\n- killed: eden \(world 00aa1-01-0\) on a, ended by the kernel for memory at \d\d:\d\d UTC\n- killed: 1 kill on a since the last run \(slice counter 1390 -> 1391\)$/);
  state = await run([A.inst], state, send, { sleep: async () => {}, env });
  assert.equal(sent.length, 1, 'said once');
  m.worldKills(W(2), 1); m.slice({ anon: GiB, max: 24 * GiB, kills: 1392 });         // a world's own counter, not yet restarted
  state = await run([A.inst], state, async () => false, { sleep: async () => {}, env });
  state = await run([A.inst], state, send, { sleep: async () => {}, env });
  assert.equal(sent.length, 2, 'not delivered: sent again on the next run');
  assert.match(sent[1], /- killed: world 00aa2-01-0 on a, ended by the kernel for memory\n- killed: 1 kill on a since the last run \(slice counter 1391 -> 1392\)$/);
  A.server.close();
});

test('M10.2 restarting: one message when a world started three times in 15 minutes, one when it settles', async () => {
  const m = machine();
  m.set(W(1), { state: 'running' });
  const A = await instance('a', m);
  const sent = [], send = async (text) => (sent.push(text), true);
  const t = Date.now();
  m.log(W(1), `${t - 6 * 60_000} start`); m.log(W(1), `${t - 3 * 60_000} start`);
  let state = await run([A.inst], {}, send, { sleep: async () => {}, env });
  assert.deepEqual(sent, [], 'two starts: nothing (the supervisor\'s restart-loop needs five in five minutes)');
  m.log(W(1), `${t} start`);
  state = await run([A.inst], state, send, { sleep: async () => {}, env });
  assert.equal(sent.length, 1);
  assert.match(sent[0], /- restarts of world 00aa1-01-0 on a: restarting: world 00aa1-01-0 started 3 times in 15 min/);
  writeFileSync(join(m.root, 'health', `${W(1)}.log`), `${t - 16 * 60_000} start\n`);
  state = await run([A.inst], state, send, { sleep: async () => {}, env });
  assert.equal(sent.length, 2);
  assert.match(sent[1], /^Souls recovered:\n- restarts of world 00aa1-01-0 on a \(down since/);
  A.server.close();
});

const MIN = 60_000;
/** How a run ends and what follows, as the supervisor writes each (health.rs `exit_name`, systemd's exit variables). */
const PLANNED = {
  'a planned stop, a deploy or a wake': ['start', 'ready', 'stop', 'start', 'ready'],
  'a sleep (exit 75) and its wake (#6377)': ['start', 'ready', 'asleep', 'start', 'ready'],
  'a deploy while the world is starting': ['start', 'stop', 'start', 'ready'],
  'a planned stop that took too long and was killed': ['start', 'ready', 'exit timeout (killed KILL)', 'start', 'ready'],
  'a first start': ['start', 'ready'],
};
const UNPLANNED = {
  'a crash': 'exit-code (exited 101)',
  'a crash by a signal': 'signal (dumped SEGV)',
  'exit 86, a wedged clock': 'tick-stalled (exited 86)',
  'exit 87, a failed disk': 'disk-failed (exited 87)',
  'a memory kill': 'oom-kill (killed KILL)',
  'a frozen process': 'watchdog (dumped ABRT)',
};
/** Writes `lines` to `w`'s restart record, the first at `from` and a second apart; returns each line's time. */
function write(m, w, from, lines) { return lines.map((l, k) => (m.log(w, `${from + k * 1000} ${l}`), from + k * 1000)); }

test('#5640 a look tells each unplanned start by how the world ended, and no planned stop, deploy or wake is one', async () => {
  const m = machine(), t = Date.now(), from = t - 60 * MIN, rows = [];
  const add = (what, lines, want) => { const w = W(10 + rows.length); m.set(w, { state: 'running' }); write(m, w, from, lines); rows.push([w, what, want]); };
  for (const [what, lines] of Object.entries(PLANNED)) add(what, lines, []);
  for (const [what, how] of Object.entries(UNPLANNED)) add(what, ['start', 'ready', `exit ${how}`, 'start', 'ready'], [{ ended_ms: from + 2000, started_ms: from + 3000, how }]);
  add('a start that ran out of time', ['start', 'exit timeout (killed KILL)', 'start'], [{ ended_ms: from + 1000, started_ms: from + 2000, how: 'timeout (killed KILL)' }]);
  add('the machine stopped', ['start', 'ready', 'start'], [{ ended_ms: null, started_ms: from + 2000, how: 'no end recorded' }]);
  add('a deploy whose new build crashed', ['start', 'ready', 'stop', 'start', 'exit exit-code (exited 1)', 'start', 'stop', 'start', 'ready'], [{ ended_ms: from + 4000, started_ms: from + 5000, how: 'exit-code (exited 1)' }]);
  const none = W(99); m.set(none, { state: 'running' });
  const r = await look(m.root, { alarms: m.alarms, cgroup: m.cgroup, routes: m.routes, mark: false, now: () => t, pause: async () => m.beat() });
  const got = Object.fromEntries(r.worlds.map((w) => [w.world, w.unplanned]));
  for (const [w, what, want] of rows) assert.deepEqual(got[w], want, what);
  assert.equal(got[none], null, 'no record: not known, never "none"');
});

/** A watched machine with one world, its first start an hour old: `tick()` is one run and gives what it sent. Its
 *  look server closes when the test `t` ends, however it ends. */
async function watched(t) {
  const m = machine(), sent = [];
  m.set(W(1), { state: 'running' });
  writeFileSync(m.routes, JSON.stringify({ schema: 'souls/world-routes/1', worlds: { eden: { gateway: 'http://127.0.0.1:1', stream: `/s/w/${W(1)}/views/x/` } } }));
  const A = await instance('a', m);
  t.after(() => { A.server.close(); A.server.closeAllConnections(); });
  const it = { m, A, state: {}, send: async (text) => (sent.push(text), true),
    async tick(io = {}) { this.state = await run([A.inst], this.state, this.send, { sleep: async () => {}, env, ...io }); return sent.splice(0); } };
  write(m, W(1), Date.now() - 60 * MIN, ['start', 'ready']);
  return it;
}

test('#5640 one unplanned restart sends one message with its reason; a planned stop, a deploy and a wake send none', async (t) => {
  for (const [what, how] of Object.entries(UNPLANNED)) {
    const it = await watched(t);
    write(it.m, W(1), Date.now() - 50 * MIN, ['exit tick-stalled (exited 86)', 'start', 'ready']);
    assert.deepEqual(await it.tick(), [], `${what}: the first run only learns an old restart`);
    write(it.m, W(1), Date.now(), [`exit ${how}`, 'start', 'ready']);
    const sent = await it.tick();
    assert.equal(sent.length, 1, what);
    if (how.startsWith('oom-kill')) assert.match(sent[0], /^Souls alert: the kernel ended a world for memory\n- killed: eden [^\n]*$/, 'a memory kill: the message it has now, and no other');
    else {
      assert.match(sent[0], /^Souls alert: a world restarted and nobody planned it\n- unplanned restart: eden \(world 00aa1-01-0\) on a, [^\n]+, ended at \d\d:\d\d UTC, started again at \d\d:\d\d UTC$/);
      assert.ok(sent[0].includes(` on a, ${how}, ended`), what);
    }
    assert.deepEqual(await it.tick(), [], `${what}: said once`);
  }
  for (const end of ['stop', 'exit timeout (killed KILL)']) {   // a stop, a deploy's or a sleep's; a stop that took too long
    const it = await watched(t);
    await it.tick();
    write(it.m, W(1), Date.now(), [end, 'start', 'ready']);
    assert.deepEqual(await it.tick(), [], end);
  }
  // Not delivered: sent again. Three planned starts in 15 minutes are `restarting`, as now, and hide no crash.
  const it = await watched(t);
  await it.tick();
  write(it.m, W(1), Date.now() - 5000, ['stop', 'start', 'stop', 'start', 'stop', 'start']);
  assert.match((await it.tick()).join(), /^Souls alert: a world or machine is in trouble\n- restarts of world/);
  write(it.m, W(1), Date.now() + 1000, ['exit disk-failed (exited 87)', 'start']);
  it.state = await run([it.A.inst], it.state, async () => false, { sleep: async () => {}, env });
  assert.match((await it.tick()).join(), /^Souls alert: a world restarted and nobody planned it\n[^\n]*disk-failed \(exited 87\)[^\n]*$/);
  assert.deepEqual(await it.tick(), []);
});

test('#5640 a loop sends only `restarting`; its restarts wait for that message, and are said if it never comes', async (t) => {
  const crash = ['exit exit-code (exited 101)', 'start'], loop = [...crash, ...crash, ...crash];
  const it = await watched(t);
  await it.tick();
  write(it.m, W(1), Date.now() - 5000, loop);
  const sent = await it.tick();
  assert.equal(sent.length, 1);
  assert.match(sent[0], /^Souls alert: a world or machine is in trouble\n- restarts of world 00aa1-01-0 on a: restarting: [^\n]*$/);
  write(it.m, W(1), Date.now() + 1000, crash);
  assert.deepEqual(await it.tick(), [], 'nothing while it loops');
  // It becomes a loop on the third look only: `restarting` needs all three, so it comes on the next run, alone.
  const late = await watched(t);
  await late.tick();
  let k = 0;
  assert.deepEqual(await late.tick({ sleep: async () => { if (k++) write(late.m, W(1), Date.now() - 5000, loop); } }), [], 'held');
  assert.match((await late.tick()).join('|'), /^Souls alert: a world or machine is in trouble\n- restarts of world[^|]*$/);
  assert.deepEqual(await late.tick(), []);
  // Held, then a start leaves the 15 minutes before the next run: `restarting` never comes, so both are said.
  const two = await watched(t);
  await two.tick();
  let j = 0;
  const now = Date.now(), old = join(two.m.root, 'health', `${W(1)}.log`);
  assert.deepEqual(await two.tick({ sleep: async () => { if (j++) write(two.m, W(1), now - 1000, ['stop', 'start', ...crash, ...crash]); } }), [], 'held');
  writeFileSync(old, readFileSync(old, 'utf8').replace(`${now - 1000} stop\n${now} start`, `${now - 16 * MIN} stop\n${now - 15 * MIN - 1} start`));
  const said = await two.tick();
  assert.equal(said.length, 1);
  assert.equal(said[0].match(/- unplanned restart: eden/g).length, 2);
});

test('#5640 a look or a state from before the change tells no old restart, and a new one once the look is updated', async (t) => {
  const it = await watched(t);
  write(it.m, W(1), Date.now() - 50 * MIN, ['exit disk-failed (exited 87)', 'start', 'ready']);
  const oldLook = async (...a) => { const r = await fetch(...a), body = await r.json(); for (const w of body.worlds) delete w.unplanned; return { ok: true, json: async () => body }; };
  await it.tick({ fetchImpl: oldLook });
  delete it.state.kills.a.told;                                 // the watcher's state as it was before #5640
  it.state = JSON.parse(JSON.stringify(it.state));
  assert.deepEqual(await it.tick({ fetchImpl: oldLook }), []);
  assert.deepEqual(await it.tick(), [], 'the updated look shows the old restart: nothing');
  write(it.m, W(1), Date.now() + 1000, ['exit disk-failed (exited 87)', 'start']);
  assert.deepEqual(await it.tick({ fetchImpl: oldLook, now: () => Date.now() + 5000 }), [], 'a later look without the list loses nothing');
  assert.match((await it.tick()).join(), /^Souls alert: a world restarted and nobody planned it\n[^\n]*$/);
});

test('#5640 --restarts gives each world\'s unplanned starts since a time, with the reasons, and only reads', () => {
  const m = machine(), release = Date.parse('2026-11-30T12:00:00Z'), LOOK = join(import.meta.dirname, 'look.mjs');
  for (const n of [1, 2, 3, 4]) m.set(W(n), { state: 'running' });
  writeFileSync(m.routes, JSON.stringify({ schema: 'souls/world-routes/1', worlds: { eden: { gateway: 'http://127.0.0.1:1', stream: `/s/w/${W(1)}/views/x/` } } }));
  write(m, W(1), release - 10 * MIN, ['start', 'ready', 'exit tick-stalled (exited 86)', 'start', 'ready']);   // before the release
  write(m, W(1), release, ['stop', 'start', 'ready']);                                                          // the release
  write(m, W(1), release + 10 * MIN, ['exit tick-stalled (exited 86)', 'start', 'exit disk-failed (exited 87)', 'start', 'exit tick-stalled (exited 86)', 'start', 'ready', 'stop', 'start', 'ready']);
  write(m, W(2), release, ['start', 'ready', 'stop', 'start']);
  write(m, W(3), release + MIN, Array.from({ length: KEPT_LINES }, (_, k) => (k % 2 ? 'start' : 'exit oom-kill (killed KILL)')));  // full: older lines are gone
  const files = () => readdirSync(m.root, { recursive: true }).sort().map((f) => [f, statSync(join(m.root, f)).mtimeMs]);
  const before = files();
  const cli = (...args) => spawnSync(process.execPath, [LOOK, '--restarts', '--root', m.root, '--routes', m.routes, ...args], { encoding: 'utf8' });
  const r = cli('--since', '2026-11-30T12:00:00Z');
  assert.equal(r.status, 0, r.stderr);
  const told = JSON.parse(r.stdout), [eden, calm, full, none] = told.worlds;
  assert.deepEqual([eden.name, eden.unplanned, eden.reasons, eden.complete], ['eden', 3, { 'tick-stalled (exited 86)': 2, 'disk-failed (exited 87)': 1 }, true]);
  assert.deepEqual(eden.restarts[0], { ended: '2026-11-30T12:10:00.000Z', started: '2026-11-30T12:10:01.000Z', how: 'tick-stalled (exited 86)' });
  assert.deepEqual([calm.unplanned, calm.complete], [0, true]);
  assert.deepEqual([full.unplanned, full.complete], [KEPT_LINES / 2, false], 'at least');
  assert.deepEqual([none.unplanned, none.complete], [null, false], 'no record: not known, never 0');
  assert.deepEqual([told.since, told.total, told.complete], ['2026-11-30T12:00:00.000Z', 3 + KEPT_LINES / 2, false]);
  assert.equal(JSON.parse(cli().stdout).worlds[0].unplanned, 4, 'without --since: the whole record');
  assert.equal(report(m.root, { since: release + 2 * MIN, routes: m.routes }).worlds[2].complete, true, 'a full record that begins before the time asked about is complete');
  assert.equal(cli('--since', 'yesterday').status, 2);
  assert.equal(cli('--since').status, 2, 'a time must be given');
  assert.equal(spawnSync(process.execPath, [LOOK, '--restarts', '--root', join(m.root, 'nowhere')]).status, 2, 'no worlds: a failure, never 0 restarts');
  assert.deepEqual(files(), before, 'nothing is written');
});

test('the Discord webhook sink posts to the URL in its file and never says it; the dry sink only prints', async () => {
  const dir = mkdtempSync(join(tmpdir(), 'o15-sink-')), file = join(dir, 'souls.url');
  const url = 'https://discord.com/api/webhooks/123/not-a-real-token';
  writeFileSync(file, `${url}\n`);
  const calls = [], errors = [], realError = console.error;
  console.error = (...a) => errors.push(a.join(' '));
  try {
    const ok = sink('discord-webhook', { env: { DISCORD_WEBHOOK_FILE: file }, fetchImpl: async (to, init) => (calls.push([to, JSON.parse(init.body)]), { ok: true }) });
    assert.equal(await ok('Souls alert: test'), true);
    assert.deepEqual(calls, [[url, { username: 'Souls watcher', content: 'Souls alert: test', allowed_mentions: { parse: [] } }]]);
    const refused = sink('discord-webhook', { env: { DISCORD_WEBHOOK_FILE: file }, fetchImpl: async () => ({ ok: false, status: 404 }) });
    assert.equal(await refused('x'), false);
    assert.equal(await sink('discord-webhook', { env: {} })('x'), false, 'no webhook: not delivered');
    assert.ok(errors.length === 2 && errors.every((e) => !e.includes('not-a-real-token')), 'the URL is never printed');
  } finally { console.error = realError; }
  const printed = [];
  assert.equal(await sink('dry', { log: (t) => printed.push(t) })('Souls alert: test'), true);
  assert.deepEqual(printed, ['dry run, would send:\nSouls alert: test']);
});

// ── #6582: the watcher as a scheduled workflow, and its read-only modes whose text is public.

const WATCH = join(import.meta.dirname, 'watch.mjs');
const cliAsync = (args, env) => promisify(execFile)(process.execPath, [WATCH, ...args], { env: { ...process.env, ...env } }).then((r) => ({ ...r, code: 0 }), (e) => ({ stdout: e.stdout, stderr: e.stderr, code: e.code }));

test('#6582 a world is named by its slug only when the public list has it; an unlisted world\'s id and slug are in no text', async () => {
  const m = machine(), t = Date.now(), hidden = W(2), listed = W(1);
  m.set(listed, { state: 'running' }); m.set(hidden, { state: 'running' }); m.set(W(3), { state: 'stopped', frozen: true, ageMs: 600_000 });
  m.slice({ anon: 6 * GiB, max: 24 * GiB, kills: 4 });
  writeFileSync(m.routes, JSON.stringify({ schema: 'souls/world-routes/1', worlds: { eden: { gateway: 'http://127.0.0.1:1', stream: `/s/w/${listed}/views/x/` }, 'quiet-garden': { gateway: 'http://127.0.0.1:1', stream: `/s/w/${hidden}/views/x/` } } }));
  write(m, hidden, t - 30 * MIN, ['start', 'ready', 'exit tick-stalled (exited 86)', 'start', 'ready']);
  const body = await look(m.root, { alarms: m.alarms, cgroup: m.cgroup, routes: m.routes, mark: false, now: () => t, pause: async () => m.beat() });
  const names = publicNames(body, new Set(['eden']));
  assert.deepEqual([...names.entries()], [[listed, 'eden'], [hidden, 'unlisted-1'], [W(3), 'unlisted-2']]);
  assert.deepEqual([...publicNames(body, null).values()], ['world-1', 'world-2', 'world-3'], 'no list: no slug at all');
  const f = facts(body, names);
  assert.deepEqual(f.memory, { anon_bytes: 6 * GiB, cap_bytes: 24 * GiB, oom_kill: 4 });
  assert.deepEqual(f.worlds.map((w) => [w.world, w.state, w.unplanned]), [['eden', 'running', null], ['unlisted-1', 'running', 1], ['unlisted-2', 'stopped', null]]);
  const texts = [factsMarkdown('m1', f), sinceMarkdown('m1', t - 60 * MIN, reportSince(body, t - 60 * MIN, names)), JSON.stringify(f)];
  assert.match(texts[0], /\| 6\.0 GB \| 24\.0 GB \| 25 % \| 4 \|/);
  assert.match(texts[1], /\| unlisted-1 \| 1 \| tick-stalled \(exited 86\) x1 \| yes \|/);
  for (const text of texts) for (const secret of [hidden, 'quiet-garden', W(3)]) assert.ok(!text.includes(secret), `${secret} in ${text}`);
});

test('#6582 restarts since a time: a planned stop is none, a crash and a kill are counted by reason; a full record is "at least"', async () => {
  const m = machine(), t = Date.now(), since = t - 30 * MIN;
  for (const n of [1, 2, 3, 4]) m.set(W(n), { state: 'running' });
  write(m, W(1), since - 10 * MIN, ['start', 'ready', 'exit exit-code (exited 101)', 'start', 'ready']);           // before the time
  write(m, W(1), since + MIN, ['stop', 'start', 'ready', 'exit exit-code (exited 101)', 'start', 'exit oom-kill (killed KILL)', 'start', 'ready']);
  write(m, W(2), since + MIN, ['start', 'ready', 'stop', 'start', 'ready']);                                         // a planned stop
  write(m, W(3), since + MIN, Array.from({ length: KEPT_LINES }, (_, k) => (k % 2 ? 'start' : 'exit oom-kill (killed KILL)')));
  const body = await look(m.root, { alarms: m.alarms, cgroup: m.cgroup, routes: m.routes, mark: false, now: () => t, pause: async () => m.beat() });
  const names = publicNames(body, new Set()), rows = reportSince(body, since, names);
  assert.deepEqual(rows.map((r) => [r.world, r.unplanned, r.reasons, r.complete]), [
    ['unlisted-1', 2, { 'exit-code (exited 101)': 1, 'oom-kill (killed KILL)': 1 }, true],
    ['unlisted-2', 0, {}, true],
    ['unlisted-3', KEPT_LINES / 2, { 'oom-kill (killed KILL)': KEPT_LINES / 2 }, false],
    ['unlisted-4', null, {}, false],
  ]);
  const old = structuredClone(body);
  for (const w of old.worlds) { delete w.record_lines; delete w.record_from_ms; }
  assert.deepEqual(reportSince(old, since, names).map((r) => r.complete), [false, false, false, false], 'a look from before #6582 cannot say');
  assert.match(sinceMarkdown('m1', since, rows), /at least \d+ in all/);
});

test('#6582 --facts and --report-since look once and print markdown; no answer exits 2; --test sends the one line', async (t) => {
  const m = machine(), dir = mkdtempSync(join(tmpdir(), 'o15-cli-'));
  m.set(W(1), { state: 'running' });
  m.slice({ anon: 2 * GiB, max: 24 * GiB });
  const A = await instance('m1', m);
  t.after(() => { A.server.close(); A.server.closeAllConnections(); });
  const inst = join(dir, 'instances.json');
  writeFileSync(inst, JSON.stringify({ instances: [A.inst] }));
  const f = await cliAsync(['--instances', inst, '--facts'], env);
  assert.equal(f.code, 0, f.stderr);
  assert.match(f.stdout, /## m1: the look's numbers[\s\S]*\| 2\.0 GB \| 24\.0 GB \| 8 % \|[\s\S]*\| world-1 \| running \|/);
  const r = await cliAsync(['--instances', inst, '--report-since', '2026-11-30T12:00:00Z'], env);
  assert.equal(r.code, 0, r.stderr);
  assert.match(r.stdout, /unplanned restarts since 2026-11-30T12:00:00\.000Z/);
  assert.equal((await cliAsync(['--instances', inst, '--report-since', 'yesterday'], env)).code, 2);
  assert.equal((await cliAsync(['--instances', inst, '--facts'], {})).code, 2, 'refused without the token: the look did not answer');
  const out = join(dir, 'sent.jsonl'), sent = await cliAsync(['--test', '--sink', `file:${out}`], {});
  assert.deepEqual([sent.code, sent.stdout.trim()], [0, '{"sent":1}']);
  assert.equal(JSON.parse(readFileSync(out, 'utf8')).text, TEST_LINE);
  assert.equal((await cliAsync(['--test', '--sink', 'discord-webhook'], { DISCORD_WEBHOOK_URL: '', DISCORD_WEBHOOK_FILE: '' })).code, 1, 'not delivered: red');
});

test('#6582 two runs in a row with the same check down, the state saved between them, send one message', async () => {
  const m = machine(), dir = mkdtempSync(join(tmpdir(), 'o15-state-')), file = join(dir, 'state.json');
  m.set(W(1), { state: 'running', frozen: true, ageMs: 30_000 });
  const A = await instance('m1', m), sent = [], send = async (text) => (sent.push(text), true), io = { sleep: async () => {}, env };
  writeFileSync(file, JSON.stringify(await run([A.inst], {}, send, io)));
  assert.equal(sent.length, 1);
  const second = await run([A.inst], JSON.parse(readFileSync(file, 'utf8')), send, io);   // restored, as the cache does
  assert.deepEqual([sent.length, second.last.sent.length, Object.keys(second.checks).length], [1, 0, 1]);
  assert.ok(!readFileSync(file, 'utf8').includes('look-token'), 'nothing secret in the state');
  A.server.close();
});

test('#10050 notes that cannot be read: told once, the copy from the run before used, the damaged file kept; a missing file is a first run', async (t) => {
  const m = machine(), dir = mkdtempSync(join(tmpdir(), 'o15-lost-')), file = join(dir, 'state.json');
  m.set(W(1), { state: 'running', frozen: true, ageMs: 30_000 });
  const A = await instance('m1', m);
  t.after(() => { A.server.close(); A.server.closeAllConnections(); });
  // What a run sent (its first lines), and how many checks it leaves as down.
  const go = async () => {
    const sent = [], state = await runWithState(file, stateKey([A.inst], env), [A.inst], async (text) => (sent.push(text.split('\n')[0]), true), { sleep: async () => {}, env });
    return [sent, Object.keys(state.checks).length];
  };
  const trouble = 'Souls alert: a world or machine is in trouble', lost = 'Souls watcher: its notes from the last run could not be read';
  assert.deepEqual(await go(), [[trouble], 1], 'no file: a first run, and nothing said of notes');
  const first = readFileSync(file, 'utf8');
  assert.deepEqual(await go(), [[], 1]);
  assert.equal(readFileSync(`${file}.before`, 'utf8'), first, 'the copy is the file as it was, its sealed part still sealed');
  for (const cut of [readFileSync(file, 'utf8').slice(0, 200), '', 'null', '{}']) {
    writeFileSync(file, cut);
    assert.deepEqual(await go(), [[lost], 1], `${cut.slice(0, 5)}: only that is told, not the trouble again`);
    assert.equal(readFileSync(`${file}.damaged`, 'utf8'), cut);
    assert.deepEqual(await go(), [[], 1], 'once');
  }
  // Well again while the notes were lost: the copy still knows what was down.
  writeFileSync(file, '{');
  m.set(W(1), { state: 'running', frozen: false, ageMs: 0 });
  assert.deepEqual(await go(), [[lost, 'Souls recovered:'], 0]);
  // Neither file can be read: begun anew, and said.
  m.set(W(1), { state: 'running', frozen: true, ageMs: 30_000 });
  await go();
  for (const f of [file, `${file}.before`]) writeFileSync(f, '');
  assert.deepEqual(await go(), [[lost, trouble], 1]);
  // Deleted on purpose: a first run, which leaves no older copy behind.
  rmSync(file);
  m.set(W(1), { state: 'running', frozen: false, ageMs: 0 });
  assert.deepEqual(await go(), [[], 0]);
  assert.deepEqual(JSON.parse(readFileSync(`${file}.before`, 'utf8')).checks, {});
});

test('#10050 the message says from when the copy is, is kept until delivered, and the time since is no silence of the watcher', async () => {
  const m = machine(), dir = mkdtempSync(join(tmpdir(), 'o15-lost2-')), file = join(dir, 'state.json');
  m.set(W(1), { state: 'running' });
  const A = await instance('m1', m), sent = [], T = Date.parse('2026-12-23T12:00:00Z');
  const go = (state, at, ok) => run([A.inst], state, async (text) => (sent.push(text), ok), { sleep: async () => {}, env, now: () => at });
  writeFileSync(`${file}.before`, JSON.stringify(await go({}, T, true)));
  writeFileSync(file, '');
  utimesSync(file, new Date(T + 25 * MIN), new Date(T + 25 * MIN));
  const text = 'Souls watcher: its notes from the last run could not be read\n- it went on from its copy of 2026-12-23 12:00 UTC: what it told after that may come a second time';
  let state = await go(readState(file).state, T + 40 * MIN, false);
  assert.deepEqual(sent.splice(0), [text], 'and no word of a silence: the damaged file is from 12:25');
  state = await go(state, T + 45 * MIN, true);
  assert.deepEqual(sent.splice(0), [text]);
  await go(state, T + 50 * MIN, true);
  assert.deepEqual(sent, []);
  A.server.close();
});

test('#10050 the scheduled run carries the state and its copy, and still finds a state saved without one', () => {
  const steps = readFileSync(new URL('../../../../.github/workflows/watch.yml', import.meta.url), 'utf8').split(/\n      - /);
  const paths = (name) => steps.find((s) => s.startsWith(`name: ${name}\n`)).match(/state\.json[.a-z]*/g);
  for (const name of ['Restore the state', 'Save the state']) assert.deepEqual(paths(name), ['state.json', 'state.json.before'], name);
  assert.deepEqual(paths('Restore a state saved without its copy'), ['state.json']);
  assert.deepEqual(paths('Read the state back'), ['state.json', 'state.json.before']);
});

test('#10050 what a job carries between its runs: the older ones are deleted only when the new one was read back', () => {
  // Each of the three jobs saves, reads back the same key and paths, and hands that answer to the one script.
  const jobs = readFileSync(new URL('../../../../.github/workflows/watch.yml', import.meta.url), 'utf8').split(/\n  (?=(?:watch|canary|door):\n)/).slice(1);
  assert.equal(jobs.length, 3);
  for (const job of jobs) {
    const name = job.slice(0, job.indexOf(':')), steps = job.split(/\n      - /), at = (start) => steps.findIndex((s) => s.startsWith(`name: ${start}`));
    const [save, back, del] = [at('Save the '), at('Read the '), at('Delete the older ')], carried = (n) => steps[n].slice(steps[n].indexOf('path:')).split(/\n      #/)[0].trim();
    assert.ok(save > 0 && save < back && back < del, name);
    assert.equal(carried(back), carried(save), name);
    assert.match(carried(save), new RegExp(`key: ${name}-state-\\$\\{\\{ github\\.run_id \\}\\}$`));
    assert.match(steps[back], /id: back\n/);
    assert.match(steps[del], new RegExp(`BACK: \\$\\{\\{ steps\\.back\\.outputs\\.cache-hit \\}\\}[\\s\\S]*KEEP: ${name}-state-\\$\\{\\{ github\\.run_id \\}\\}\\n        run: bash v2/tools/ops/watch/older-states\\.sh`));
  }
  // The script itself, with a stand-in `gh` that lists three states and writes down what it was asked.
  const dir = mkdtempSync(join(tmpdir(), 'o15-older-')), calls = join(dir, 'calls');
  writeFileSync(join(dir, 'gh'), '#!/bin/sh\necho "$2 $3 $4" >> "$CALLS"\n[ "$2" = list ] && printf "door-state-1\\ndoor-state-2\\ndoor-state-3\\n"\nexit 0\n', { mode: 0o755 });
  const go = (BACK) => {
    writeFileSync(calls, '');
    const r = spawnSync('bash', [join(import.meta.dirname, 'older-states.sh')], { encoding: 'utf8', env: { ...process.env, PATH: `${dir}:${process.env.PATH}`, CALLS: calls, KEEP: 'door-state-3', BACK } });
    assert.equal(r.status, 0, r.stderr);
    return [readFileSync(calls, 'utf8').split('\n').filter(Boolean).map((l) => l.trim()), r.stdout.includes('::warning::')];
  };
  assert.deepEqual(go('true'), [['list --key door-state-', 'delete door-state-1', 'delete door-state-2'], false]);
  for (const missed of ['', 'false']) assert.deepEqual(go(missed), [[], true]);
});

test('#10050 a list of machines that is cut, empty or missing ends every mode that needs it with an error, and nothing of it is printed', async () => {
  const dir = mkdtempSync(join(tmpdir(), 'o15-list-')), list = join(dir, 'instances.json'), file = join(dir, 'state.json');
  for (const text of [null, '', '{"instances":[{"name":"m1","url":"https://secret.example', '{}', '{"instances":[]}', '{"instances":[{"name":"m1"}]}']) {
    if (text !== null) writeFileSync(list, text);
    for (const mode of [['--state', file, '--sink', 'dry'], ['--state', file, '--sink', 'dry', '--every', '60'], ['--facts'], ['--daily'], ['--report-since', '2026-12-01T00:00:00Z']]) {
      const r = await cliAsync(['--instances', list, ...mode], {});
      assert.deepEqual([r.code, r.stdout], [2, ''], `${text} ${mode}`);
      assert.match(r.stderr, /instances/); assert.ok(!r.stderr.includes('secret'));
    }
  }
  assert.deepEqual(readdirSync(dir), ['instances.json'], 'no notes written');
});

// #6378: the machine itself. The services that should be up, the disk and the room for one more world.
const fresh = (m) => ({ alarms: m.alarms, cgroup: m.cgroup, routes: m.routes, mark: false, pause: async () => m.beat(), systemctl: (ids) => m.systemctl(ids), statfs: m.statfs });
const SERVICES6 = ['souls-directory', 'souls-agents', 'souls-origin', 'souls-alarms', 'souls-mcp', 'souls-host'];

test('#6378 A1 the look has services, disk and tasks: one row per unit that should be up, none for a disabled or unknown one', async () => {
  const m = machine();
  m.set(W(1), { state: 'running' });
  m.set(W(2), { state: 'stopped', frozen: true, ageMs: 600_000 }); m.sleep(W(2));        // asleep: its gateway holds intents
  m.set(W(3), { state: 'stopped', frozen: true, ageMs: 600_000 });                        // stopped: its gateway is not checked
  for (const u of ['souls-directory', 'souls-agents', 'souls-mcp']) m.unit(u, {});
  m.unit('souls-origin', { file: 'disabled', active: 'inactive', sub: 'dead' });           // disabled: not told
  // souls-alarms: never set, so systemd does not know it: left out
  m.unit(`souls-gateway@${W(1)}`, { restarts: 2 }); m.unit(`souls-gateway@${W(2)}`, {}); m.unit(`souls-gateway@${W(3)}`, { active: 'inactive', sub: 'dead' });
  m.disk(37, 400 * GiB); m.pids(1200, 4096); m.slice({ anon: 6 * GiB, max: 24 * GiB });
  const r = await look(m.root, fresh(m));
  assert.deepEqual(r.services, [
    { unit: 'souls-directory', active: true, state: 'active (running)', restarts: 0 },
    { unit: 'souls-agents', active: true, state: 'active (running)', restarts: 0 },
    { unit: 'souls-mcp', active: true, state: 'active (running)', restarts: 0 },
    { unit: `souls-gateway@${W(1)}`, active: true, state: 'active (running)', restarts: 2 },
    { unit: `souls-gateway@${W(2)}`, active: true, state: 'active (running)', restarts: 0 },
  ]);
  assert.equal(m.calls.length, 1, 'one systemctl show for every unit');
  assert.deepEqual(m.calls[0], [...SERVICES6, `souls-gateway@${W(1)}`, `souls-gateway@${W(2)}`].map((u) => `${u}.service`));
  assert.equal(r.disk.total_bytes, 400 * GiB);
  assert.equal(Math.round((100 * r.disk.free_bytes) / r.disk.total_bytes), 37);
  assert.deepEqual(r.tasks, { current: 1200, max: 4096 });
  m.pids(1200, 'max');
  assert.deepEqual((await look(m.root, fresh(m))).tasks, { current: 1200, max: null }, 'no task cap');
  assert.equal((await look(m.root, { ...fresh(m), systemctl: null })).services, null, '--no-services');
  assert.equal(services(['souls-directory'], () => { throw Object.assign(new Error('spawn systemctl ENOENT'), { code: 'ENOENT' }); }), null, 'no systemctl: null');
  assert.equal((await look(join(m.root, 'not-there'), { ...fresh(m), statfs: undefined, systemctl: null })).disk, null, 'no file system to read');
});

test('every unit of ours that is always started again is asked for, or named as told of otherwise', () => {
  const units = new URL('../units/', import.meta.url);
  const always = readdirSync(units).filter((f) => f.endsWith('.service') && /^Restart=always$/m.test(readFileSync(new URL(f, units), 'utf8'))).map((f) => f.slice(0, -'.service'.length));
  assert.deepEqual(always.sort(), [...SERVICES, GATEWAY(''), ...Object.keys(TOLD_OTHERWISE)].sort());
});

test('a host agent that ends at every start, waiting for the next: one message that names it, and none that it is back while it waits', async () => {
  const m = machine();
  for (const u of SERVICES6) m.unit(u, {});
  const A = await instance('a', m), sent = [], send = async (text) => (sent.push(text), true), io = { sleep: async () => {}, env };
  let state = await run([A.inst], {}, send, io);
  m.unit('souls-host', { active: 'activating', sub: 'auto-restart', restarts: 58 });
  state = await run([A.inst], state, send, io);
  assert.equal(sent.length, 1);
  assert.match(sent[0], /- service souls-host on a: service down: activating \(auto-restart\)/);
  assert.equal((await look(m.root, fresh(m))).services.find((s) => s.unit === 'souls-host').active, false);
  // Its counter goes on rising for as long as it is down: that is not told again at every run.
  for (const restarts of [116, 174, 232]) {
    m.unit('souls-host', { active: 'activating', sub: 'auto-restart', restarts });
    state = await run([A.inst], state, send, io);
    assert.equal(sent.length, 1, `not told again at ${restarts}`);
    assert.equal(state.kills.a.services['souls-host'], restarts, 'the counter is learned');
  }
  // Up again: only that; and restarts after it are told as ever.
  m.unit('souls-host', { active: 'active', sub: 'running', restarts: 280 });
  const back = await run([A.inst], state, send, io);
  assert.equal(sent.length, 2);
  assert.match(sent[1], /^Souls recovered:/);
  m.unit('souls-host', { restarts: 284 });
  await run([A.inst], back, send, io);
  assert.equal(sent.length, 3);
  assert.match(sent[2], /service restarting: souls-host on a restarted 4 times/);
  sent.length = 1;
  // One of the three looks falls on a moment it runs: still down.
  let asked = 0;
  const flicker = machine();
  A.server.close();
  for (const u of SERVICES6) flicker.unit(u, {});
  const own = flicker.systemctl.bind(flicker);
  flicker.systemctl = (ids) => { asked += 1; flicker.unit('souls-host', asked % 3 === 2 ? { active: 'active', sub: 'running', restarts: 290 } : { active: 'activating', sub: 'auto-restart', restarts: 290 }); return own(ids); };
  const B = await instance('a', flicker);
  state = await run([{ ...B.inst, name: 'a' }], state, send, io);
  assert.ok(asked >= 3, `${asked} looks`);
  assert.equal(sent.length, 1, 'not called back');
  assert.ok(state.checks['service souls-host on a'], 'kept as down');
  B.server.close();
});

test('#6378 A2 a healthy world whose gateway is dead, and the directory inactive: one message naming each unit, one on their return', async () => {
  const m = machine();
  m.set(W(1), { state: 'running' });
  for (const u of SERVICES6) m.unit(u, {});
  m.unit(`souls-gateway@${W(1)}`, {});
  m.unit('souls-alarms', { file: 'disabled', active: 'inactive', sub: 'dead' });           // disabled and inactive: never told
  const A = await instance('a', m), sent = [], send = async (text) => (sent.push(text), true), io = { sleep: async () => {}, env };
  let state = await run([A.inst], {}, send, io);
  assert.deepEqual(sent, []);
  m.unit(`souls-gateway@${W(1)}`, { active: 'activating', sub: 'auto-restart' });
  m.unit('souls-directory', { active: 'inactive', sub: 'dead' });
  state = await run([A.inst], state, send, io);
  assert.equal(sent.length, 1);
  assert.match(sent[0], /^Souls alert: a world or machine is in trouble\n/);
  assert.match(sent[0], new RegExp(`- service souls-gateway@${W(1)} on a: service down: activating \\(auto-restart\\)`));
  assert.match(sent[0], /- service souls-directory on a: service down: inactive \(dead\)/);
  assert.ok(!/world 00aa1-01-0 on a/.test(sent[0]), 'the world itself is healthy');
  assert.ok(!sent[0].includes('souls-alarms'), 'a disabled unit is not told');
  state = await run([A.inst], state, send, io);
  assert.equal(sent.length, 1, 'nothing while it stays down');
  m.unit(`souls-gateway@${W(1)}`, { active: 'active', sub: 'running' }); m.unit('souls-directory', { active: 'active', sub: 'running' });
  state = await run([A.inst], state, send, io);
  assert.equal(sent.length, 2);
  assert.match(sent[1], /^Souls recovered:/);
  for (const c of [`service souls-gateway@${W(1)} on a`, 'service souls-directory on a']) assert.ok(sent[1].includes(`- ${c} (down since`), c);
  assert.deepEqual(state.checks, {});
  A.server.close();
});

test('#6378 a world removed while its gateway was down: the check leaves with it', async () => {
  const m = machine();
  m.set(W(1), { state: 'running' });
  m.unit(`souls-gateway@${W(1)}`, { active: 'failed', sub: 'failed' });
  const A = await instance('a', m), sent = [], send = async (text) => (sent.push(text), true), io = { sleep: async () => {}, env };
  let state = await run([A.inst], {}, send, io);
  assert.match(sent[0], /service souls-gateway@00aa1-01-0 on a: service down: failed \(failed\)/);
  m.set(W(1), { state: 'stopped', frozen: true, ageMs: 600_000 });                          // stopped: its gateway is not asked
  state = await run([A.inst], state, send, io);
  assert.match(sent[1], /^Souls recovered:\n- service souls-gateway@00aa1-01-0 on a \(no longer on the machine\)/);
  assert.deepEqual(state.checks, {});
  A.server.close();
});

test('#6378 A3 service restarting: the relay\'s restarts rising by 4 between two runs send one message; by 1, none; a fall is learned', async () => {
  const m = machine();
  for (const u of SERVICES6) m.unit(u, {});
  m.unit('souls-agents', { restarts: 1 });
  const A = await instance('a', m), sent = [], send = async (text) => (sent.push(text), true), io = { sleep: async () => {}, env };
  let state = await run([A.inst], {}, send, io);
  assert.deepEqual(sent, [], 'the first run only learns the counters');
  m.unit('souls-agents', { restarts: 5 });
  state = await run([A.inst], state, send, io);
  assert.deepEqual(sent, ['Souls alert: a service is restarting\n- service restarting: souls-agents on a restarted 4 times since the last run (1 -> 5)']);
  m.unit('souls-agents', { restarts: 6 });                                                   // a release's one restart
  state = await run([A.inst], state, send, io);
  m.unit('souls-agents', { restarts: 0 });                                                   // stopped and started by hand
  state = await run([A.inst], state, send, io);
  m.unit('souls-agents', { restarts: 2 });
  state = await run([A.inst], state, send, io);
  assert.equal(sent.length, 1);
  assert.equal(state.kills.a.services['souls-agents'], 2);
  A.server.close();
});

test('#6378 A4 disk: free at 8 % sends `disk` once; back at 15 % sends the recovery', async () => {
  const m = machine();
  const A = await instance('a', m), sent = [], send = async (text) => (sent.push(text), true), io = { sleep: async () => {}, env };
  m.disk(30, 200 * GiB);
  let state = await run([A.inst], {}, send, io);
  m.disk(8, 200 * GiB);
  state = await run([A.inst], state, send, io);
  state = await run([A.inst], state, send, io);
  assert.deepEqual(sent, ['Souls alert: a world or machine is in trouble\n- disk on a: disk: 8 % free (16.0 of 200.0 GB), alert under 10 % (3 looks over 20 s)']);
  m.disk(15, 200 * GiB);
  state = await run([A.inst], state, send, io);
  assert.equal(sent.length, 2);
  assert.match(sent[1], /^Souls recovered:\n- disk on a \(down since/);
  m.disk(15, 200 * GiB);
  await run([A.inst], {}, send, { ...io, diskPct: 20 });                                     // a drill lowers the bar from here
  assert.match(sent[2], /- disk on a: disk: 15 % free/);
  A.server.close();
});

// The same table as the directory's fit test (v2/crates/directoryd/src/worlds/list/tests.rs, #5491): a cap of 18 GiB,
// worlds of 1.9 GiB anon each, a new world 1 GiB, a reserve of 2 GiB; tasks 4,060 or 4,000 of 4,096.
test('#6378 A5 full, by the directory\'s own rule (#5491, directoryd worlds/list fit test): six worlds of 1.9 GiB under 18 GiB fit one more, seven do not', async () => {
  const machineOf = (worlds, tasks = 1000) => ({ memory: { anon_bytes: Math.round(worlds * 1.9 * GiB), cap_bytes: 18 * GiB }, tasks: { current: tasks, max: 4096 } });
  assert.equal(room(machineOf(6)), 1, 'six: 14.25 + 1.25 + 2 = 17.5 GiB of 18');
  assert.equal(room(machineOf(7)), 0, 'seven: 16.6 + 1.25 + 2 = 19.9 GiB of 18');
  assert.equal(room(machineOf(0, 4060)), 0, 'tasks 4,060 + 45 > 4,096');
  assert.equal(room(machineOf(0, 4000)), 2, 'tasks 4,000 + 2 × 45 ≤ 4,096');
  assert.equal(room({ memory: { anon_bytes: 1, cap_bytes: null }, tasks: { current: 9, max: null } }), null, 'no cap: not known');
  const m = machine();
  for (let n = 1; n <= 7; n++) m.set(W(n), { state: 'running' });
  m.slice({ anon: 6 * 1.9 * GiB, max: 18 * GiB }); m.pids(6 * 45, 4096);
  const A = await instance('a', m), sent = [], send = async (text) => (sent.push(text), true), io = { sleep: async () => {}, env, memoryPct: 101 };
  let state = await run([A.inst], {}, send, io);
  assert.deepEqual(sent, [], 'six worlds: room for one more');
  m.slice({ anon: 7 * 1.9 * GiB, max: 18 * GiB });
  state = await run([A.inst], state, send, io);
  assert.deepEqual(sent, ['Souls alert: a world or machine is in trouble\n- full on a: full: no room for one more world on any machine (new worlds are refused): add a machine (3 looks over 20 s)']);
  m.slice({ anon: 6 * 1.9 * GiB, max: 18 * GiB });
  state = await run([A.inst], state, send, io);
  assert.match(sent[1], /^Souls recovered:\n- full on a \(down since/);
  A.server.close();
});

test('#6540 a full machine while another has room is told so; every machine full says to add a machine', async () => {
  const [a, b] = [machine(), machine()];
  for (const m of [a, b]) { m.set(W(1), { state: 'running' }); m.pids(6 * 45, 4096); }
  a.slice({ anon: 7 * 1.9 * GiB, max: 18 * GiB });
  b.slice({ anon: 6 * 1.9 * GiB, max: 18 * GiB });
  const A = await instance('a', a), B = await instance('b', b), sent = [], send = async (text) => (sent.push(text), true), io = { sleep: async () => {}, env, memoryPct: 101 };
  let state = await run([A.inst, B.inst], {}, send, io);
  assert.deepEqual(sent, ['Souls alert: a world or machine is in trouble\n- full on a: full: no room for one more world (new worlds go to the next machine with room) (3 looks over 20 s)']);
  b.slice({ anon: 7 * 1.9 * GiB, max: 18 * GiB });
  state = await run([A.inst, B.inst], state, send, io);
  assert.match(sent[1], /full on b: full: no room for one more world on any machine \(new worlds are refused\): add a machine/);
  A.server.close(); B.server.close();
});

test('#6378 a look with services null tells no service; facts print the services, disk, tasks and room, a gateway by its public name', async () => {
  const m = machine(), t = Date.now();
  m.set(W(1), { state: 'running' }); m.set(W(2), { state: 'running' });
  writeFileSync(m.routes, JSON.stringify({ schema: 'souls/world-routes/1', worlds: { eden: { gateway: 'http://127.0.0.1:1', stream: `/s/w/${W(1)}/views/x/` } } }));
  m.unit('souls-directory', {}); m.unit(`souls-gateway@${W(1)}`, { restarts: 3 }); m.unit(`souls-gateway@${W(2)}`, { active: 'failed', sub: 'failed' });
  m.slice({ anon: 6 * GiB, max: 24 * GiB }); m.pids(500, 4096); m.disk(42, 100 * GiB);
  const body = await look(m.root, { ...fresh(m), now: () => t });
  const f = facts(body, publicNames(body, new Set(['eden'])));
  assert.deepEqual(f.services.map((s) => s.unit), ['souls-directory', 'souls-gateway@eden', 'souls-gateway@unlisted-1']);
  assert.equal(f.room, 11, 'memory: (24 - 2 - 6 × 5/4) / (5/4) = 11.6; tasks: (4,096 - 500) / 45 = 79');
  const text = factsMarkdown('m1', f);
  assert.match(text, /\| souls-gateway@unlisted-1 \| no \| failed \(failed\) \| 0 \|/);
  assert.match(text, /\| 42\.0 GB \| 100\.0 GB \| 42 % \| 500 \| 4096 \|/);
  assert.match(text, /room for 11 more worlds/);
  assert.ok(!text.includes(W(2)), 'no world id in the public text');
  const A = await instance('a', m), sent = [], send = async (x) => (sent.push(x), true);
  A.server.close(); A.server.closeAllConnections();
  const none = serve({ root: m.root, alarms: m.alarms, cgroup: m.cgroup, routes: m.routes, token: 'look-token', pause: async () => m.beat(), systemctl: null, statfs: m.statfs });
  await new Promise((r) => none.listen(A.port, '127.0.0.1', r));
  await run([A.inst], {}, send, { sleep: async () => {}, env });
  assert.ok(!sent.join('\n').includes('service'), 'services null: nothing told');
  assert.match(factsMarkdown('m1', facts({ ...body, services: null }, publicNames(body, null))), /services: not read \(no systemctl\)/);
  none.close();
});

// #6526: what each world and its gateway hold, per world, in the look and in the facts.
test('#6526 a running world\'s row carries its unit, its gateway, held and in-use bytes; a stopped world\'s are null, never 0', async () => {
  const m = machine(), t = Date.now(), MiB = 2 ** 20;
  m.set(W(1), { state: 'running', memory: { in_use_bytes: 300 * MiB, held_bytes: 410 * MiB } });
  m.set(W(2), { state: 'stopped', frozen: true, ageMs: 600_000, memory: { in_use_bytes: 9, held_bytes: 9 } });   // a stale file
  m.set(W(3), { state: 'running' });
  m.worldKills(W(2), 0);   // the kill counter's folder alone: no numbers
  write(m, W(1), t - 90 * MIN, ['start', 'ready', 'stop', 'start', 'ready']);
  m.unitFiles(`worldd@${W(1)}`, { anon: 400 * MiB, current: 450 * MiB, peak: 700 * MiB, max: 2 * GiB, tasks: 31, usec: 12_000_000 });
  m.unitFiles(`souls-gateway@${W(1)}`, { anon: 14 * MiB, current: 20 * MiB, peak: 22 * MiB, tasks: 9, usec: 800_000 });
  m.unitFiles(`worldd@${W(3)}`, { anon: 60 * MiB, current: 80 * MiB, tasks: 30, usec: 1_000_000 });   // no memory.peak here
  m.slice({ anon: 2 * GiB, max: 24 * GiB }); m.pids(80, 4096);
  writeFileSync(m.routes, JSON.stringify({ schema: 'souls/world-routes/1', worlds: { eden: { gateway: 'http://127.0.0.1:1', stream: `/s/w/${W(1)}/views/x/` }, plain: { gateway: 'http://127.0.0.1:1', stream: `/s/w/${W(3)}/views/x/` } } }));
  const body = await look(m.root, { ...fresh(m), now: () => t });
  const row = (w) => body.worlds.find((r) => r.world === w);
  assert.deepEqual(row(W(1)).unit, { anon_bytes: 400 * MiB, current_bytes: 450 * MiB, peak_bytes: 700 * MiB, max_bytes: 2 * GiB, tasks: 31, cpu_usec: 12_000_000 });
  assert.deepEqual(row(W(1)).gateway, { anon_bytes: 14 * MiB, current_bytes: 20 * MiB, peak_bytes: 22 * MiB, max_bytes: null, tasks: 9, cpu_usec: 800_000 });
  assert.deepEqual([row(W(1)).held_bytes, row(W(1)).in_use_bytes, row(W(1)).last_start_ms], [410 * MiB, 300 * MiB, t - 90 * MIN + 3000]);
  assert.deepEqual([row(W(2)).unit, row(W(2)).gateway, row(W(2)).held_bytes, row(W(2)).in_use_bytes], [null, null, null, null], 'stopped: no folder, no live health');
  assert.equal(row(W(3)).unit.peak_bytes, null, 'no memory.peak: that field is null');
  assert.deepEqual([row(W(3)).gateway, row(W(3)).held_bytes], [null, null], 'no gateway folder, no memory in the health file');

  const list = new Map([['eden', { template: 'eden-village', souls: 4 }]]);
  const f = facts(body, publicNames(body, list), { list });
  assert.deepEqual(f.worlds.map((w) => [w.world, w.template, w.souls]), [['eden', 'eden-village', 4], ['unlisted-1', null, null], ['unlisted-2', null, null]]);
  const text = factsMarkdown('m1', f);
  assert.match(text, /\| eden \| eden-village \| 4 \| running \| \d{4}-\d\d-\d\d \d\d:\d\d \| 400 MB \| 700 MB \| 31 \| 12\.0 s \| 14 MB \| 9 \| 410 MB \| 300 MB \|/);
  assert.match(text, /\| unlisted-1 \| - \| - \| stopped \| - \| - \| - \| - \| - \| - \| - \| - \| - \|/);
  assert.match(text, /\| 60 MB \| 80 MB now \(no peak\) \| 30 \|/);
  assert.match(text, /all worlds: 460 MB anon in 61 tasks; their gateways: 14 MB in 9 tasks; the slice: 2\.0 GB in 80 tasks/);
  assert.match(text, /room for \d+ more worlds/);
  for (const n of [1, 2, 3]) assert.ok(!text.includes(W(n)), 'no world id in the public text');

  const old = structuredClone(body);   // a look from before #6526: the table prints `-`
  for (const w of old.worlds) for (const k of ['unit', 'gateway', 'held_bytes', 'in_use_bytes', 'last_start_ms']) delete w[k];
  const before = facts(old, publicNames(old, list), { list });
  assert.deepEqual(before.worlds.map((w) => [w.unit, w.gateway, w.held_bytes]), [[null, null, null], [null, null, null], [null, null, null]]);
  assert.match(factsMarkdown('m1', before), /\| eden \| eden-village \| 4 \| running \| - \| - \| - \| - \| - \| - \| - \| - \| - \|/);
  assert.match(factsMarkdown('m1', before), /all worlds: - anon in - tasks/);
});

test('#6526 the public world list gives each listed world its template and Souls; an unlisted row is left out', async () => {
  const fetchImpl = async () => ({ ok: true, json: async () => ({ worlds: [{ slug: 'eden', template: 'eden-village', souls: 3 }, { slug: 'quiet', template: 'plain', souls: 1, unlisted: true }, { slug: 'bare' }] }) });
  const list = await worldList('https://list.invalid/__sim/worlds.json', { fetchImpl });
  assert.deepEqual([...list.entries()], [['eden', { template: 'eden-village', souls: 3 }], ['bare', { template: null, souls: null }]]);
  assert.equal(await worldList('https://list.invalid/x', { fetchImpl: async () => ({ ok: false }) }), null);
});

// #6527: one daily health line. The day's sums come from the restart record alone (look.mjs daily()).
const H = 3600_000, S = 1000;
/** A restart record as record() reads it: `[ms, line]` pairs, `exit <how>` an exit. */
const rec = (lines) => lines.map(([at, l]) => (l.startsWith('exit ') ? { at, what: 'exit', how: l.slice(5) } : { at, what: l, how: null }));

test('#6527 A1 daily(): up, asleep and stopped time, planned and unplanned restarts, from each kind of record', () => {
  const T = Date.parse('2026-12-08T07:00:00Z'), served = [[T - 30 * H, 'start'], [T - 30 * H + 10 * S, 'ready']];
  const day = (lines) => daily(rec([...served, ...lines]), T);
  // An operator's stop and start: stopped time is out of the share; the start's way to ready is down.
  assert.deepEqual(day([[T - 10 * H, 'stop'], [T - 8 * H, 'start'], [T - 8 * H + 20 * S, 'ready']]),
    { up_ms: 14 * H + 8 * H - 20 * S, asleep_ms: 0, stopped_ms: 2 * H, planned: 1, planned_s: 2 * 3600 + 20, unplanned: 0, reasons: {}, complete: true });
  // A release's restart: one planned, its seconds from the stop to ready.
  const release = day([[T - 5 * H, 'stop'], [T - 5 * H + 2 * S, 'start'], [T - 5 * H + 32 * S, 'ready']]);
  assert.deepEqual([release.planned, release.planned_s, release.stopped_ms, release.unplanned, release.up_ms], [1, 32, 2 * S, 0, DAY_MS - 32 * S]);
  // A release's restart of a world slow to stop: unplanned() says planned, and so does the day.
  const slow = day([[T - 5 * H, 'exit timeout (killed KILL)'], [T - 5 * H + S, 'start'], [T - 5 * H + 31 * S, 'ready']]);
  assert.deepEqual([slow.planned, slow.planned_s, slow.unplanned, slow.stopped_ms], [1, 31, 0, S]);
  // A crash and a memory kill: unplanned, with their reasons; the time to ready again is down.
  for (const how of ['exit-code (exited 101)', 'oom-kill (killed KILL)']) {
    const d = day([[T - 3 * H, `exit ${how}`], [T - 3 * H + S, 'start'], [T - 3 * H + 11 * S, 'ready']]);
    assert.deepEqual([d.unplanned, d.reasons, d.planned, d.stopped_ms, d.up_ms], [1, { [how]: 1 }, 0, 0, DAY_MS - 11 * S], how);
  }
  // A sleep and its wake as the supervisor writes them today (a stop, then a start): stopped, a planned start.
  const slept = day([[T - 6 * H, 'stop'], [T - 2 * H, 'start'], [T - 2 * H + 5 * S, 'ready']]);
  assert.deepEqual([slept.stopped_ms, slept.asleep_ms, slept.planned, slept.unplanned], [4 * H, 0, 1, 0]);
  // Once #6377 writes `asleep`: asleep time, apart from the share; the wake is no planned restart.
  const asleep = day([[T - 6 * H, 'asleep'], [T - 2 * H, 'start'], [T - 2 * H + 5 * S, 'ready']]);
  assert.deepEqual([asleep.asleep_ms, asleep.stopped_ms, asleep.planned, asleep.up_ms], [4 * H, 0, 0, 20 * H - 5 * S]);
  // Lines older than the day count only for the state they leave; a world made in the day was stopped before it.
  assert.deepEqual([day([]).up_ms, day([]).complete], [DAY_MS, true]);
  const made = daily(rec([[T - 2 * H, 'start'], [T - 2 * H + 3 * S, 'ready']]), T);
  assert.deepEqual([made.stopped_ms, made.up_ms, made.planned], [22 * H, 2 * H - 3 * S, 0], 'a first start is not counted');
  // A record cut at 200 lines in a restart loop: not complete, "at least", and the time before it is in no sum.
  const loop = [];
  for (let k = 0; loop.length < KEPT_LINES; k++) loop.push([T - H + k * 20 * S, 'start'], [T - H + k * 20 * S + 10 * S, 'exit tick-stalled (exited 86)']);
  const cut = daily(rec(loop), T);
  assert.deepEqual([cut.complete, cut.unplanned, cut.up_ms, cut.stopped_ms], [false, KEPT_LINES / 2 - 1, 0, 0]);
  assert.equal(daily(rec([]), T), null, 'no record: null, never a day of nothing');
  assert.equal(daily(null, T), null);
});

test('#6527 a look\'s row carries its day and its tick counters; a world with no record has day null', async () => {
  const m = machine(), t = Date.now();
  m.set(W(1), { state: 'running', ticks: 5000, over: 7 }); m.set(W(2), { state: 'running' }); m.set(W(3), { state: 'stopped', frozen: true, ageMs: 600_000 });
  write(m, W(1), t - 2 * H, ['start', 'ready', 'exit signal (dumped SEGV)', 'start', 'ready']);
  const body = await look(m.root, { ...fresh(m), now: () => t });
  const row = (w) => body.worlds.find((r) => r.world === w);
  assert.deepEqual([row(W(1)).day.unplanned, row(W(1)).day.reasons, row(W(1)).day.up_ms], [1, { 'signal (dumped SEGV)': 1 }, 2 * H - 3000]);
  assert.deepEqual(row(W(1)).ticks, { count: 5040, over_budget: 7 });
  assert.equal(row(W(2)).day, null);
  assert.equal(row(W(3)).ticks, null, 'not awake: no counters');
});

test('#6527 A3 late ticks: told once after two late runs in a row, its recovery once; a run whose counters fell is skipped', async (t) => {
  const it = await watched(t), late = (over) => it.m.set(W(1), { over });
  assert.deepEqual(await it.tick(), [], 'the first run learns the counters');
  late(10);                                            // 10 of 120 ticks over budget: 91.7 % on time
  assert.deepEqual(await it.tick(), [], 'one late run is not yet trouble');
  late(20);
  const sent = await it.tick();
  assert.equal(sent.length, 1);
  assert.match(sent[0], /^Souls alert: a world or machine is in trouble\n- late ticks of world 00aa1-01-0 on a: late ticks: eden \(world 00aa1-01-0\) on time 91\.7 % of 120 ticks since the last run, late on the run before too, alert under 99 %$/);
  late(30);
  assert.deepEqual(await it.tick(), [], 'nothing while it stays late');
  it.m.set(W(1), { ticks: 0, over: 0 });               // a restart: the counters fall
  assert.deepEqual(await it.tick(), [], 'the run with fallen counters is skipped: no recovery');
  assert.ok(it.state.checks[`late ticks of world ${W(1)} on a`]);
  assert.match((await it.tick()).join('|'), /^Souls recovered:\n- late ticks of world 00aa1-01-0 on a \(down since [^|]*$/, 'on time again: one recovery');
  assert.deepEqual([await it.tick(), it.state.checks], [[], {}]);
  // A skipped run keeps the last verdict: late, fallen, late is two runs in a row.
  const three = await watched(t);
  await three.tick(); three.m.set(W(1), { over: 10 }); await three.tick();
  three.m.set(W(1), { ticks: 0, over: 0 }); assert.deepEqual(await three.tick(), []);
  three.m.set(W(1), { over: 10 });
  assert.match((await three.tick()).join(), /late ticks of world 00aa1-01-0 on a/);
  assert.deepEqual(tickShare({ [W(1)]: { count: 100, over_budget: 0 } }, { worlds: [{ world: W(1), ticks: { count: 40, over_budget: 0 } }] }), { [W(1)]: null });
  assert.deepEqual(tickShare(undefined, { worlds: [{ world: W(1), ticks: { count: 40, over_budget: 0 } }] }), { [W(1)]: null });
});

const at = (iso) => () => Date.parse(iso);

test('#6527 A2 two runs after 07:00 UTC on one day send one daily message; one not delivered is sent on the next run', async (t) => {
  const it = await watched(t), daily7 = { dailyHour: 7 };
  write(it.m, W(1), Date.now() - 30 * MIN, ['exit tick-stalled (exited 86)', 'start', 'ready']);   // the record began an hour ago
  it.m.disk(50, 100 * GiB);
  assert.deepEqual(await it.tick({ ...daily7, now: at('2026-12-08T06:55:00Z') }), [], 'before the hour: none');
  assert.equal(it.state.last.daily, false);
  it.m.set(W(1), { over: 1 });
  const sent = await it.tick({ ...daily7, now: at('2026-12-08T07:04:00Z') });
  assert.equal(sent.length, 1);
  assert.equal(it.state.last.daily, true);
  const lines = sent[0].split('\n');
  assert.equal(lines[0], 'Souls daily, 2026-12-08: the 24 h to 07:04 UTC');
  assert.equal(lines[1], 'watcher: 2 runs since 2026-12-08 06:55 UTC; silent never over 30 min', 'the heartbeat says how the watcher ran');
  lines.splice(1, 1);
  assert.match(lines[1], /^a: services down: none; disk 50\.0 GB free of 100\.0 GB, days to full not known yet; room (not known \(no cap\)|for \d+ more worlds?)$/);
  assert.match(lines[2], /; ticks on time 99\.17 %; memory -; asleep 0 %; dollars not metered$/);
  assert.match(lines[2], /^- eden: up 99\.\d\d %; unplanned 1 \(tick-stalled \(exited 86\) x1\); planned 0;/);
  assert.deepEqual(lines.slice(3, 5), ['  parts on time: -', 'The last 1 day posted:'], '#8091: a world that does not count its parts');
  assert.deepEqual(await it.tick({ ...daily7, now: at('2026-12-08T07:09:00Z') }), [], 'the second run that day: none');
  // The next day the send fails: tried again on the next run, and sent once.
  it.m.disk(40, 100 * GiB);
  it.state = await run([it.A.inst], it.state, async () => false, { sleep: async () => {}, env, ...daily7, now: at('2026-12-09T07:02:00Z') });
  assert.equal(it.state.daily.posted_day, '2026-12-08', 'not delivered: the day is not recorded');
  const again = await it.tick({ ...daily7, now: at('2026-12-09T07:07:00Z') });
  assert.equal(again.length, 2, 'the watcher\'s silence overnight, and the daily line');
  assert.equal(again[0], 'Souls watcher: it was silent, so trouble in that time was not told as it came\n- no run from 2026-12-08 07:09 UTC to 2026-12-09 07:02 UTC (23 h 53 min; it runs every 5 min)');
  again.shift();
  assert.match(again[0], /\nwatcher: 3 runs since 2026-12-08 07:04 UTC; silent 23 h 53 min over 30 min, the longest 23 h 53 min from 2026-12-08 07:09 UTC\n/);
  assert.match(again[0], /disk 40\.0 GB free of 100\.0 GB, about 4 days to full/, '10 GB gone in a day and 3 minutes, 40 GB left');
  assert.match(again[0], /The last 2 days posted:\n- eden: up 99\.\d\d %; unplanned 2; planned 0; ticks on time/);
  assert.deepEqual(await it.tick({ ...daily7, now: at('2026-12-09T07:12:00Z') }), []);
  assert.deepEqual(await it.tick({ now: at('2026-12-09T07:17:00Z') }), [], 'no --daily-hour: no daily message');
});

test('#6527 the watcher\'s own silence is told on its next run, once, and again until delivered; never read as health', async (t) => {
  const it = await watched(t);
  assert.deepEqual(await it.tick({ now: at('2026-12-10T10:00:00Z') }), [], 'a first run: nothing to compare');
  assert.deepEqual(await it.tick({ now: at('2026-12-10T10:29:00Z') }), [], 'late by GitHub\'s usual 15 min and more: under 30 min, quiet');
  it.state = await run([it.A.inst], it.state, async () => false, { sleep: async () => {}, env, now: at('2026-12-10T22:00:00Z') });
  assert.equal(it.state.last.silent_ms, (11 * H + 31 * MIN), 'the run says how long it was silent before it');
  assert.equal(it.state.silent.length, 1, 'not delivered: kept');
  const told = await it.tick({ now: at('2026-12-10T22:05:00Z') });
  assert.deepEqual(told, ['Souls watcher: it was silent, so trouble in that time was not told as it came\n- no run from 2026-12-10 10:29 UTC to 2026-12-10 22:00 UTC (11 h 31 min; it runs every 5 min)']);
  assert.equal(it.state.silent, undefined);
  assert.deepEqual(await it.tick({ now: at('2026-12-10T22:10:00Z') }), [], 'said once');
  assert.deepEqual(it.state.runs, { since: Date.parse('2026-12-10T10:00:00Z'), count: 5, silent_ms: (11 * H + 31 * MIN), longest_ms: (11 * H + 31 * MIN), longest_from: Date.parse('2026-12-10T10:29:00Z') });
});

test('#6527 the seven-day sums keep seven days; over Discord\'s cut the message names the worlds not at 100 % and counts the rest', async (t) => {
  const it = await watched(t);
  for (let d = 1; d <= 9; d++) await it.tick({ dailyHour: 7, now: at(`2026-12-${String(d).padStart(2, '0')}T08:00:00Z`) });
  assert.deepEqual(it.state.daily.days.map((d) => d.day), ['2026-12-03', '2026-12-04', '2026-12-05', '2026-12-06', '2026-12-07', '2026-12-08', '2026-12-09']);
  const m = machine();
  for (let n = 10; n < 70; n++) { m.set(W(n), { state: 'running' }); write(m, W(n), Date.now() - 30 * H, ['start', 'ready']); }
  write(m, W(10), Date.now() - H, ['exit signal (dumped SEGV)', 'start', 'ready']);
  const A = await instance('a', m), sent = [];
  t.after(() => A.server.close());
  await run([A.inst], {}, async (x) => (sent.push(x), true), { sleep: async () => {}, env, dailyHour: 7, now: at('2026-12-08T07:01:00Z') });
  assert.equal(sent.length, 1);
  assert.ok(sent[0].length <= 1900, `${sent[0].length} characters`);
  assert.match(sent[0], /\n- 00aa10-01-0: up 99\.99 %; unplanned 1 \(signal \(dumped SEGV\) x1\);/);
  assert.match(sent[0], /\nand 59 worlds at 100 %\n  parts on time: -\n/);
});

test('#6527 --daily prints the day\'s table by public name, ticks on time since start, memory against the cap; no id', async () => {
  const m = machine(), t = Date.now(), MiB = 2 ** 20;
  m.set(W(1), { state: 'running', ticks: 10_000, over: 50, memory: { in_use_bytes: 300 * MiB, held_bytes: 512 * MiB } });
  m.set(W(2), { state: 'running' });
  writeFileSync(m.routes, JSON.stringify({ schema: 'souls/world-routes/1', worlds: { eden: { gateway: 'http://127.0.0.1:1', stream: `/s/w/${W(1)}/views/x/` } } }));
  write(m, W(1), t - 30 * H, ['start', 'ready']);
  write(m, W(1), t - 4 * H, ['stop', 'start', 'ready']);
  m.unitFiles(`worldd@${W(1)}`, { anon: 500 * MiB, current: 520 * MiB, max: 2 * GiB, tasks: 30, usec: 1 });
  m.unit('souls-directory', { active: 'failed', sub: 'failed' });
  m.disk(42, 100 * GiB);
  const body = await look(m.root, { ...fresh(m), now: () => t });
  const text = dailyMarkdown('m1', body, publicNames(body, new Set(['eden'])));
  assert.match(text, /services down now: souls-directory; disk 42\.0 GB free of 100\.0 GB; room/);
  assert.match(text, /\| eden \| 99\.99 % \| 0 \| - \| 1 \| 2 \| 99\.50 % \| 512 MB of 2048 MB \(25 %\) \| 0 % \| not metered \| complete \|/);
  assert.match(text, /\| unlisted-1 \| no record \| - \| - \| - \| - \| 100\.00 % \| - \| - \| not metered \| cut: at least \|/);
  for (const n of [1, 2]) assert.ok(!text.includes(W(n)), 'no world id in the public text');
});

// #8091: the public stream's parts by how late each was named.
/** `stream_named` as the world writes it. */
const named = (count, over, worst_ms) => ({ count, mean_us: 20_000, p50_us: 18_000, p99_us: 60_000, max_us: worst_ms * 1000, over_250_ms: over, over_500_ms: 0 });

test('#8091 a look carries the parts counters and judges nothing from them: the same verdict with them good, bad, malformed and absent', async (t) => {
  const kinds = { good: named(14_400, 0, 90), bad: named(14_400, 14_400, 90_000), malformed: { count: 'x' }, absent: undefined };
  const want = { good: { count: 14_400, over_250: 0, max_us: 90_000 }, bad: { count: 14_400, over_250: 14_400, max_us: 90_000_000 }, malformed: null, absent: null };
  const now = Date.now(), seen = {};
  for (const [kind, parts] of Object.entries(kinds)) {
    const m = machine();
    m.set(W(1), { state: 'running', parts });
    m.set(W(2), { state: 'running', stalled: true, parts });
    m.set(W(3), { state: 'running', oldestUs: 9_000_000, parts });
    m.set(W(4), { state: 'running', stream: { state: 'stopped', fault: 'x' }, parts });
    m.set(W(5), { state: 'asleep', frozen: true, ageMs: 600_000, parts });
    const A = await instance('a', m);
    t.after(() => { A.server.close(); A.server.closeAllConnections(); });
    const body = await look(m.root, { ...fresh(m), now: () => now });
    assert.deepEqual(body.worlds.map((w) => w.parts), [...Array(4).fill(want[kind]), null], `${kind}; asleep: none`);
    const { checks } = await lookAt(A.inst, { env });   // 200, and the watcher's checks of it
    seen[kind] = { rows: body.worlds.map(({ parts: _, ...rest }) => rest), checks };
  }
  assert.deepEqual(seen.absent.rows.map((w) => w.trouble), [null, 'stalled', 'lag', 'stream', null]);
  for (const kind of ['good', 'bad', 'malformed']) assert.deepEqual(seen[kind], seen.absent, kind);
});

test('#8091 A3 the daily message says each world\'s parts on time since the last one; a still world and an old one are never on time', async (t) => {
  const m = machine(), sent = [], set = (parts) => m.set(W(1), { parts });
  m.set(W(1), { state: 'running', parts: named(1000, 5, 800) });
  m.set(W(2), { state: 'running', parts: named(0, 0, 0) });      // still since it started
  m.set(W(3), { state: 'running' });                             // an old health.json
  for (const n of [1, 2, 3]) write(m, W(n), Date.now() - 30 * H, ['start', 'ready']);
  const A = await instance('a', m);
  t.after(() => { A.server.close(); A.server.closeAllConnections(); });
  let state = {};
  const tick = async (now) => { state = await run([A.inst], state, async (x) => (sent.push(x), true), { sleep: async () => {}, env, dailyHour: 7, now: at(now) }); return sent.splice(0); };
  const line = (text, n) => text.split('\n')[text.split('\n').findIndex((l) => l.startsWith(`- ${W(n)}: `)) + 1];
  const first = (await tick('2026-12-08T07:00:00Z')).at(-1);
  assert.equal(line(first, 1), '  parts on time: -', 'the first run only learns the counters');
  set(named(8200, 10, 800)); assert.deepEqual(await tick('2026-12-08T07:05:00Z'), []);
  set(named(15_400, 17, 800));
  const second = (await tick('2026-12-09T07:00:00Z')).at(-1);
  assert.equal(line(second, 1), '  parts on time: 99.9 % (12 of 14,400 over 250 ms; worst since start 0.8 s)', 'no part of this day was later than the old worst');
  assert.equal(line(second, 2), '  parts on time: - (no parts: still)');
  assert.equal(line(second, 3), '  parts on time: -');
  // A worst that rose is the day's; a restart's counters begin again, and its late parts are counted.
  set(named(16_400, 18, 1200)); assert.deepEqual(await tick('2026-12-09T07:05:00Z'), []);
  set(named(100, 2, 400));
  const third = (await tick('2026-12-10T07:00:00Z')).at(-1);
  assert.equal(line(third, 1), '  parts on time: 99.7 % (3 of 1,100 over 250 ms; worst 1.2 s)');
  // --daily: one look, so since each world's start.
  const body = await look(m.root, fresh(m)), text = dailyMarkdown('a', body, publicNames(body, null));
  assert.match(text, /\| held \| parts on time \(since start\) \|/);
  assert.match(text, /\| world-1 \|.*\| 98\.0 % \(2 of 100 over 250 ms; worst 0\.4 s\) \|/);
  assert.match(text, /\| world-2 \|.*\| - \(no parts: still\) \|/);
  assert.match(text, /\| world-3 \|.*\| - \|$/m);
});

test('#8091 parts between two runs: none without a last run, an asleep world\'s kept, all of a restarted world\'s; one late part is never 100 %', async (t) => {
  const row = (count, over_250, max_us) => ({ worlds: [{ world: W(1), parts: count == null ? null : { count, over_250, max_us } }] });
  const was = { [W(1)]: { count: 100, over_250: 3, max_us: 900 } };
  assert.deepEqual(lateParts(undefined, row(100, 3, 900)), {});
  assert.deepEqual(lateParts(was, row(100, 3, 900)), { [W(1)]: { count: 0, over: 0, worst_us: null } }, 'still: 0, not on time');
  assert.deepEqual(lateParts(was, row(null), { [W(1)]: { count: 7, over: 1, worst_us: 5 } }), { [W(1)]: { count: 7, over: 1, worst_us: 5 } });
  assert.deepEqual(lateParts(was, row(40, 2, 700)), { [W(1)]: { count: 40, over: 2, worst_us: 700 } });
  const it = await watched(t);
  it.m.set(W(1), { parts: named(1, 0, 10) });
  await it.tick({ now: at('2026-12-08T06:50:00Z') });
  it.m.set(W(1), { parts: named(100_001, 1, 260) });
  assert.match((await it.tick({ dailyHour: 7, now: at('2026-12-08T07:01:00Z') })).join(), /\n  parts on time: 99\.9 % \(1 of 100,000 over 250 ms; worst 0\.3 s\)\n/);
});

/** A restart record of a world killed for memory three times and held, as the supervisor writes it (#8105). */
const HELD_REASON = 'held: oom-kill: killed for memory 3 times within 30 min';
const LOOP = ['start', 'ready', 'exit oom-kill (killed KILL)'];
const HELD = [...LOOP, ...LOOP, ...LOOP, 'start', `exit ${HELD_REASON}`, 'held'];

test('#8105 a world held for memory is told once, though it was already told down; the daily message and --daily name it and why', async (t) => {
  const m = machine(), sent = [], day0 = Date.parse('2026-12-08T06:50:00Z');
  m.set(W(1), { state: 'running' }); m.set(W(2), { state: 'running' });
  const A = await instance('a', m);
  const at0 = { t: day0 };
  t.after(() => { A.server.close(); A.server.closeAllConnections(); });
  let state = {};
  const tick = async (ms, io = {}) => { at0.t = day0 + ms; state = await run([A.inst], state, async (x) => (sent.push(x), true), { sleep: async () => {}, env, now: () => at0.t, ...io }); return sent.splice(0); };
  assert.deepEqual(await tick(0), []);
  m.set(W(1), { state: 'restarting', frozen: true, ageMs: 3_600_000 });   // it dies while it catches up: no health file written
  const down = await tick(60_000);
  assert.equal(down.length, 1);
  assert.match(down[0], /world 00aa1-01-0 on a: down/);
  m.set(W(1), { state: 'held', lastExit: HELD_REASON });
  m.sleep(W(1));   // the alarm record may still list a world that died before it said it was awake
  const held = await tick(120_000);
  assert.equal(held.length, 1, 'told when it is held, though it was down');
  assert.match(held[0], /^Souls alert: a world or machine is in trouble\n- world 00aa1-01-0 on a: held: held: oom-kill: killed for memory 3 times within 30 min/);
  assert.deepEqual(await tick(180_000), [], 'told once');
  const daily = await tick(11 * 60_000, { dailyHour: 7 });
  assert.equal(daily.length, 1);
  assert.match(daily[0], /\n- 00aa1-01-0: held: oom-kill: killed for memory 3 times within 30 min, not restarted; up /);
  assert.match(daily[0], /\n- 00aa2-01-0: up /, 'no other world is called held');
  const body = await look(m.root, fresh(m));
  const text = dailyMarkdown('a', body, publicNames(body, null));
  assert.match(text, /\| held: oom-kill: killed for memory 3 times within 30 min \|/);
  m.set(W(1), { state: 'held', lastExit: `held: pin.missing: record-missing: w/${W(1)}` });
  const other = await look(m.root, fresh(m));
  assert.ok(!dailyMarkdown('a', other, publicNames(other, null)).includes(W(1)), 'no world id in the public table');
});

test('#8105 the start after a hold is an operator\'s, never unplanned; the time held is down, not stopped', () => {
  const rec = (lines, from = 0) => lines.map((l, k) => { const [what, ...how] = l.split(' '); return { at: from + k * 1000, what, how: how.join(' ') || null }; }).filter((e) => e.what !== 'held');
  const now = 23 * H, events = [...rec(HELD), ...rec(['start', 'ready'], 20 * H)], d = daily(events, now);
  assert.deepEqual(d.reasons, { 'oom-kill (killed KILL)': 3 }, 'the three restarts after a kill, and no other');
  assert.equal(d.planned, 0, 'an operator letting it go is not a release\'s restart');
  assert.ok(d.stopped_ms <= H && d.up_ms < 3 * H + 5000, JSON.stringify(d));
});

test('#6588 A2 a world with yesterday\'s day file has its dollars, one without has null; the line says "example price" until the invoice', async () => {
  const m = machine(), t = Date.now(), day = utcDay(t - DAY_MS), at = Date.parse(`${day}T12:00:00Z`);
  m.set(W(1), { state: 'running' });
  m.set(W(2), { state: 'running' });
  const body0 = await look(m.root, { ...fresh(m), now: () => t });
  assert.deepEqual(body0.worlds.map((w) => w.cost_usd_day), [null, null], 'no day file: null, never 0');
  assert.deepEqual(body0.cost, { day, example_price: true });
  // The meter's day file for yesterday (UTC): W(1) up an hour, a core busy and 1 GiB held; W(2) never sampled.
  const samples = [
    { at_ms: at, world: W(1), pid: 7, cpu_s: 0, rss_bytes: 2 ** 30, disk_bytes: 1e9 },
    { at_ms: at + 3_600_000, world: W(1), pid: 7, cpu_s: 3600, rss_bytes: 2 ** 30, disk_bytes: 1e9 },
  ];
  mkdirSync(join(m.root, 'health', 'cost'), { recursive: true });
  writeFileSync(join(m.root, 'health', 'cost', `${day}.jsonl`), samples.map((s) => JSON.stringify(s)).join('\n') + '\n');
  const body = await look(m.root, { ...fresh(m), now: () => t });
  const u = unitPrices(JSON.parse(readFileSync(PRICES, 'utf8')));
  const [one, two] = body.worlds.map((w) => w.cost_usd_day);
  assert.ok(Math.abs(one - (3600 * u.processor + u.memory + u.local_disk)) < 1e-9, `${one}: an hour's core, GiB and GB`);
  assert.equal(two, null, 'a world the day file does not have');
  const names = new Map([[W(1), 'one'], [W(2), 'two']]);
  const text = dailyMarkdown('m1', body, names);
  assert.match(text, new RegExp(`\\| one \\|.*\\| \\${money(one).replace('.', '\\.')} \\(example price\\) \\|`));
  assert.match(text, /\| two \|.*\| not metered \|/);
  // The owner's invoice in prices.json: the same dollars, and no "example price".
  const invoice = join(m.root, 'prices.json'), p = JSON.parse(readFileSync(PRICES, 'utf8'));
  p.machine.source = "The owner's invoice of 1 Dec 2026";
  writeFileSync(invoice, JSON.stringify(p));
  const billed = await look(m.root, { ...fresh(m), now: () => t, prices: invoice });
  assert.deepEqual(billed.cost, { day, example_price: false });
  assert.doesNotMatch(dailyMarkdown('m1', billed, names), /example price/);
});

// ── #5640: alerts to one GitHub issue, by public names only.

/** A stand-in for GitHub's REST API: the issues it holds, and every call made. */
function github(issues = []) {
  const calls = [];
  const fetchImpl = async (url, init) => {
    const u = new URL(url), body = init.body ? JSON.parse(init.body) : null;
    calls.push({ method: init.method, path: u.pathname, q: u.searchParams.get('q'), body, auth: init.headers.authorization });
    if (u.pathname === '/search/issues') return { ok: true, json: async () => ({ items: issues.map((i) => ({ ...i })) }) };
    if (init.method === 'POST' && u.pathname === '/repos/o/r/issues') { const i = { number: 41 + issues.length, title: body.title }; issues.push(i); return { ok: true, json: async () => i }; }
    if (init.method === 'POST' && /^\/repos\/o\/r\/issues\/\d+\/comments$/.test(u.pathname)) return { ok: true, json: async () => ({ id: 1 }) };
    return { ok: false, status: 404, json: async () => ({}) };
  };
  return { calls, fetchImpl, issues };
}

test('#5640 the github-issue sink opens the issue on its first message, then comments on it; it is public and scrubs addresses', async () => {
  const gh = github([{ number: 7, title: 'Souls watcher (old notes)' }]), env = { GH_TOKEN: 'gh-token', GITHUB_REPOSITORY: 'o/r', GITHUB_API_URL: 'https://api.test' };
  const send = sink('github-issue', { env, fetchImpl: gh.fetchImpl });
  assert.equal(send.public, true);
  assert.equal(sink('discord-webhook', { env: {} }).public, undefined, 'Discord is not public');
  assert.equal(await send('Souls alert: first\n- world 00aa9-01-0 on m1: down; at 10.0.0.5 from https://host.example/ops/watch in /var/lib/souls/worlds'), true);
  assert.equal(await send('Souls recovered:\n- second'), true);
  assert.deepEqual(gh.calls.map((c) => `${c.method} ${c.path}`), ['GET /search/issues', 'POST /repos/o/r/issues', 'POST /repos/o/r/issues/42/comments'],
    'one search, the issue opened (the one with a longer title is not it), then a comment on it');
  assert.match(gh.calls[0].q, /^repo:o\/r is:issue is:open in:title "Souls watcher"$/);
  assert.equal(gh.calls[1].body.title, ISSUE_TITLE);
  assert.match(gh.calls[1].body.body, /- a world on m1: down; at <ip> from <address> in <path>$/);
  for (const secret of ['00aa9', '10.0.0.5', 'host.example', '/var/lib']) assert.ok(!gh.calls[1].body.body.includes(secret), secret);
  assert.deepEqual(gh.calls[2].body, { body: 'Souls recovered:\n- second' });
  assert.ok(gh.calls.every((c) => c.auth === 'Bearer gh-token'));
  // A later run finds the issue by its title and comments on it.
  const again = github([{ number: 9, title: ISSUE_TITLE }]);
  assert.equal(await sink('github-issue', { env, fetchImpl: again.fetchImpl })('Souls alert: x'), true);
  assert.deepEqual(again.calls.map((c) => `${c.method} ${c.path}`), ['GET /search/issues', 'POST /repos/o/r/issues/9/comments']);
  const errors = [], realError = console.error;
  console.error = (...a) => errors.push(a.join(' '));
  try {
    assert.equal(await sink('github-issue', { env: { ...env, GH_TOKEN: '' }, fetchImpl: gh.fetchImpl })('x'), false, 'no token: not delivered');
    assert.equal(await sink('github-issue', { env, fetchImpl: async () => ({ ok: false, status: 403 }) })('x'), false, 'refused: not delivered');
  } finally { console.error = realError; }
  assert.deepEqual(errors, ['message not delivered: no GH_TOKEN or GITHUB_REPOSITORY', 'message not delivered: HTTP 403']);
  assert.equal(scrubAddresses('Souls daily, 2026-12-08: the 24 h to 07:04 UTC; ticks 3/4, 1 / 2'), 'Souls daily, 2026-12-08: the 24 h to 07:04 UTC; ticks 3/4, 1 / 2', 'dates and ratios kept');
});

test('#5640 a public sink is sent each world by its public name: no id, no unlisted name, also in the daily message', async (t) => {
  const m = machine(), listed = W(1), hidden = W(2);
  m.set(listed, { state: 'running' }); m.set(hidden, { state: 'running' });
  writeFileSync(m.routes, JSON.stringify({ schema: 'souls/world-routes/1', worlds: { eden: { gateway: 'http://127.0.0.1:1', stream: `/s/w/${listed}/views/x/` }, 'quiet-garden': { gateway: 'http://127.0.0.1:1', stream: `/s/w/${hidden}/views/x/` } } }));
  const A = await instance('m1', m);
  t.after(() => A.server.close());
  const sent = [], send = Object.assign(async (text) => (sent.push(text), true), { public: true });
  const io = { sleep: async () => {}, env, slugs: new Set(['eden']) };
  let state = await run([A.inst], {}, send, io);
  m.set(listed, { stalled: true }); m.set(hidden, { stalled: true });
  write(m, hidden, Date.now() - 1000, ['start', 'ready', 'exit tick-stalled (exited 86)', 'start', 'ready']);
  state = await run([A.inst], state, send, io);
  assert.equal(sent.length, 2, `${sent}`);
  assert.match(sent.join('\n'), /- unplanned restart: unlisted-1 on m1, tick-stalled \(exited 86\)/);
  assert.match(sent.join('\n'), /- eden on m1: stalled/);
  assert.match(sent.join('\n'), /- unlisted-1 on m1: stalled/);
  assert.ok(state.checks[`world ${hidden} on m1`], 'the state keeps the check by its id');
  state = await run([A.inst], state, send, { ...io, dailyHour: 0, now: () => Date.parse('2026-12-08T07:04:00Z') });
  assert.match(sent.at(-1), /^Souls daily, 2026-12-08/);
  assert.match(sent.at(-1), /\n- unlisted-1: up /);
  // A world's gateway is named by the world's public name; a check of a world no longer on any look by none.
  m.unit(`souls-gateway@${hidden}`, { active: 'failed', sub: 'failed' });
  await run([A.inst], state, send, io);
  assert.match(sent.at(-1), /- service souls-gateway@unlisted-1 on m1: service down: failed/);
  for (const text of sent) for (const secret of [listed, hidden, 'quiet-garden', '00aa']) assert.ok(!text.includes(secret), `${secret} in ${text}`);
  assert.equal(publicText('- world 00aa7-01-0 on m1 (no longer on the machine)\n- service souls-gateway@00aa7-01-0 on m1', {}, null),
    '- a world on m1 (no longer on the machine)\n- service souls-gateway@world on m1');
});
