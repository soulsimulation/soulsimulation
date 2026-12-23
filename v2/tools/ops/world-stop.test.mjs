// An operator's stop is final (#9931): world-stop.sh with the alarm daemon there, away for a moment, away for good, and
// gone in the middle. The supervisor and systemctl are stand-ins that write down what they were asked.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { chmodSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const STOP = fileURLToPath(new URL('world-stop.sh', import.meta.url));
const WORLD = `${'0'.repeat(31)}1-${'0'.repeat(31)}2-0`;

/** Runs the stop. `daemon` is a shell test of $n, the count of times the daemon was asked: whether it answers that
 *  time, else it says `refusal`; `unit` is what systemd says of the daemon's unit. */
function stop(t, daemon, { unit = 'loaded', env = {}, refusal = 'alarm daemon: Connection refused' } = {}) {
  const dir = mkdtempSync(join(tmpdir(), 'world-stop-')), log = join(dir, 'log');
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const program = (name, body) => { writeFileSync(join(dir, name), `#!/usr/bin/env bash\n${body}\n`); chmodSync(join(dir, name), 0o755); };
  program('supervisor', `echo x >> "${dir}/asked"; n=$(grep -c . "${dir}/asked")
if ${daemon}; then echo "told $*" >> "${log}"; else echo "supervisor: ${refusal}" >&2; exit 2; fi`);
  program('systemctl', `if [ "$1" = show ]; then echo ${unit}; else echo "systemctl $*" >> "${log}"; fi`);
  const r = spawnSync('bash', [STOP, WORLD], { encoding: 'utf8', env: { ...process.env, PATH: `${dir}:${process.env.PATH}`, SOULS_LIB: dir, WORLDS_ROOT: dir, SOULS_STOP_WAIT_S: '1', ...env } });
  return { ...r, did: existsSync(log) ? readFileSync(log, 'utf8').trim().split('\n') : [] };
}
const TOLD = `told stopped ${WORLD}`, STOPPED = `systemctl stop worldd@${WORLD}`;

test('the daemon is told before and after the stop', (t) => {
  const r = stop(t, 'true');
  assert.deepEqual([r.status, r.did], [0, [TOLD, STOPPED, TOLD]], r.stderr);
  assert.match(r.stdout, /undo: bash v2\/tools\/ops\/world-start\.sh/);
});

test('a daemon away for a moment is waited for, before the stop and after it', (t) => {
  for (const daemon of ['[ $n -ge 2 ]', '[ $n -ne 2 ]']) {
    const r = stop(t, daemon, { env: { SOULS_STOP_WAIT_S: '10' } });
    assert.deepEqual([r.status, r.did], [0, [TOLD, STOPPED, TOLD]], r.stderr);
  }
});

test('with the daemon away nothing is stopped, and it says what to do', (t) => {
  const r = stop(t, 'false');
  assert.deepEqual([r.status, r.did], [1, []]);
  assert.match(r.stderr, /^stop\.daemon-away: nothing was stopped\..*Connection refused/);
  assert.match(r.stderr, /systemctl start souls-alarms\.service/);
});

test('a daemon that cannot write the stop yet is left alone, before the process is stopped and after', (t) => {
  for (const [daemon, did, process] of [['false', [], /process was not stopped/], ['[ $n -eq 1 ]', [TOLD, STOPPED], /process is stopped/]]) {
    const r = stop(t, daemon, { refusal: 'stopped: no not-written' });
    assert.deepEqual([r.status, r.did], [1, did]);
    assert.match(r.stderr, /^stop\.not-written: /);
    assert.match(r.stderr, process);
    assert.match(r.stderr, /Leave the daemon as it is/);
    assert.match(r.stderr, /world-start\.sh/);
    assert.doesNotMatch(r.stderr, /systemctl|nothing was stopped/);
  }
});

test('a daemon that goes away in the middle for good: the stop is not called final', (t) => {
  const r = stop(t, '[ $n -eq 1 ]');
  assert.deepEqual([r.status, r.did], [1, [TOLD, STOPPED]]);
  assert.match(r.stderr, /^stop\.not-final: /);
});

test('a machine with no alarm daemon stops its world as before', (t) => {
  const r = stop(t, 'false', { unit: 'not-found' });
  assert.deepEqual([r.status, r.did], [0, [STOPPED]], r.stderr);
});
