// tools/ci/job-temp.py (#7833): a job's temporary folder is its own, and goes with the job. Linux only: it is the build
// machine's tool, and the reaper is Linux's.
import test from 'node:test';
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const TOOL = fileURLToPath(new URL('./job-temp.py', import.meta.url));
const options = { skip: process.platform !== 'linux' && 'Linux only' };
const place = t => {
  const dir = mkdtempSync(join(tmpdir(), 'job-temp-test-'));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  return { dir, root: join(dir, 'jobs') };
};
const args = (root, script, ...more) => [TOOL, '--root', root, 'run', '--', 'bash', '-c', script, 'job', ...more];
const run = (root, script, ...more) => spawnSync('python3', args(root, script, ...more), { encoding: 'utf8' });
const said = r => JSON.parse(r.stderr.trim().split('\n').at(-1));
const alive = pid => { try { process.kill(pid, 0); return true; } catch { return false; } };

test('#7833: a job that passes and one that fails leave nothing, and keep their exit code and output', options, t => {
  const { root } = place(t);
  for (const code of [0, 37]) {
    const r = run(root, `[ "$TMPDIR" = "$TMP" ] && [ "$TMP" = "$TEMP" ] || exit 99
      f=$(mktemp); mkdir -p "$TMPDIR/a/b"; echo x > "$TMPDIR/a/b/c"; chmod 500 "$TMPDIR/a/b"; echo "$f"; exit ${code}`);
    assert.equal(r.status, code, r.stderr);
    assert.ok(r.stdout.startsWith(`${root}/job-`), r.stdout);
    assert.deepEqual(said(r), { event: 'job-temp', removed: true });
    assert.deepEqual(readdirSync(root), []);
  }
});

test('#7833: a link in the folder is removed, never what it names; another job\'s folder stays', options, t => {
  const { dir, root } = place(t);
  mkdirSync(join(root, 'job-other'), { recursive: true }); chmodSync(root, 0o700);
  writeFileSync(join(dir, 'keep'), 'kept');
  assert.equal(run(root, 'ln -s "$1" "$TMPDIR/out"; ln -s "$1/keep" "$TMPDIR/file"', dir).status, 0);
  assert.equal(readFileSync(join(dir, 'keep'), 'utf8'), 'kept');
  assert.deepEqual(readdirSync(root), ['job-other']);
});

test('#7833: what the job left in its own process group is ended, then the folder goes', options, t => {
  const { dir, root } = place(t);
  const r = run(root, '(trap "" TERM; echo $BASHPID > "$1/pid"; while :; do sleep 0.1; done) >/dev/null 2>&1 & while [ ! -s "$1/pid" ]; do sleep 0.02; done', dir);
  assert.equal(r.status, 0, r.stderr);
  assert.equal(alive(Number(readFileSync(join(dir, 'pid'), 'utf8'))), false);
  assert.equal(said(r).removed, true);
});

test('#7833: while a process the job started still runs, in a session of its own, its folder stays', options, t => {
  const { dir, root } = place(t);
  // it has left the folder and holds no file of it: only that it is the job's says it may write there again
  const r = run(root, 'cd /; setsid bash -c \'echo $$ > "$1/pid"; exec sleep 60\' left "$1" >/dev/null 2>&1 & while [ ! -s "$1/pid" ]; do sleep 0.02; done', dir);
  const pid = Number(readFileSync(join(dir, 'pid'), 'utf8'));
  try {
    assert.equal(r.status, 0, r.stderr);
    assert.deepEqual(said(r), { event: 'job-temp', removed: false, why: 'a process the job started still runs' });
    assert.ok(alive(pid), 'it is not this tool\'s to end');
    assert.equal(readdirSync(root).length, 1);
  } finally { process.kill(pid); }
});

test('#7833: a stopped job ends, one that ignores the stop too, and leaves nothing', options, async t => {
  for (const ignores of ['', 'trap "" TERM;']) {
    const { dir, root } = place(t);
    const p = spawn('python3', args(root, `${ignores} mktemp >/dev/null; echo ready > "$1/ready"; while :; do sleep 0.1; done`, dir), { stdio: 'ignore' });
    const ended = new Promise(ok => p.on('exit', ok));
    while (!existsSync(join(dir, 'ready'))) await new Promise(ok => setTimeout(ok, 20));
    p.kill('SIGTERM');
    assert.equal(await ended, 143);
    assert.deepEqual(readdirSync(root), []);
  }
});

test('#7833: a root others can write to is refused before the job starts', options, t => {
  const { dir, root } = place(t);
  mkdirSync(root); chmodSync(root, 0o777);
  const r = run(root, 'echo started > "$1/started"', dir);
  assert.equal(r.status, 1);
  assert.ok(!existsSync(join(dir, 'started')));
});
