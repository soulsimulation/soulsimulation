// #9623: what ends a throwaway copy, with stand-ins for its programs (the real ones: copy.smoke.mjs).
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { after, test } from 'node:test';
import { clean, running } from './copy.mjs';

const COPY = join(import.meta.dirname, 'copy.mjs'), RUN = join(import.meta.dirname, 'run.sh');
const mine = [], folders = [];
after(() => { for (const p of mine) p.kill('SIGKILL'); for (const d of folders) rmSync(d, { recursive: true, force: true }); });
const ended = (p) => p.exitCode !== null || p.signalCode !== null;
const until = async (what, ok, ms = 20_000) => { for (const end = Date.now() + ms; !ok();) { assert.ok(Date.now() < end, what); await new Promise((r) => setTimeout(r, 50)); } };
/** A stand-in program: its command line holds `word`; `deaf` ignores a SIGTERM. Resolved once it runs. */
async function program(word, deaf = false) {
  const p = spawn(process.execPath, ['-e', `${deaf ? 'process.on("SIGTERM", () => {});' : ''}console.log("up");setInterval(() => {}, 1000)`, word], { stdio: ['ignore', 'pipe', 'ignore'] });
  mine.push(p);
  await new Promise((ok) => p.stdout.once('data', ok));
  return p;
}
function folder() {
  const d = mkdtempSync(join(tmpdir(), 'souls-copy.'));
  folders.push(d);
  writeFileSync(join(d, 'copy'), 'pond-village\n');
  return d;
}

test('clean ends the programs of the copy, one that ignores being asked and its Soul\'s client too, and nothing else', async () => {
  const d = folder(), lock = join(d, 'home/.souls/souls/s_1-0/runtime');
  const [asked, deaf, client, reused, unlisted] = [await program(join(d, 'world')), await program(join(d, 'w.sock'), true), await program(join(d, 'home/.souls')), await program('another'), await program(join(d, 'logs/x'))];
  writeFileSync(join(d, 'pids'), `${asked.pid}\n${deaf.pid}\n${reused.pid}\n1\n\n`);
  mkdirSync(lock, { recursive: true });
  writeFileSync(join(lock, 'daemon.lock'), JSON.stringify({ pid: client.pid }));
  assert.deepEqual(running(d).sort(), [asked.pid, deaf.pid, client.pid].sort());
  await clean(d, { graceMs: 500 });
  await until('the copy\'s programs end', () => [asked, deaf, client].every(ended));
  assert.deepEqual([asked.signalCode, deaf.signalCode, client.signalCode], ['SIGTERM', 'SIGKILL', 'SIGTERM']);
  assert.ok(!ended(reused), 'an id now another program\'s is left alone');
  assert.ok(!ended(unlisted), 'a program that only names the folder is left alone');
  assert.ok(!existsSync(d));
});

test('clean refuses a folder that is not a copy\'s', async () => {
  const plain = mkdtempSync(join(tmpdir(), 'kept-')), unmarked = mkdtempSync(join(tmpdir(), 'souls-copy.'));
  folders.push(plain, unmarked);
  writeFileSync(join(plain, 'copy'), 'pond-village\n');
  for (const d of [plain, unmarked]) { await assert.rejects(clean(d), /is not a copy's folder/); assert.ok(existsSync(d)); }
});

test('the guard cleans up when run.sh is killed, and not before', async () => {
  const d = folder(), owner = await program('stands in for run.sh'), p = await program(join(d, 'world'));
  writeFileSync(join(d, 'pids'), `${p.pid}\n`);
  assert.equal(spawnSync(process.execPath, [COPY, 'guard', d, String(owner.pid)], { stdio: 'ignore' }).status, 0);
  await new Promise((r) => setTimeout(r, 1500));
  assert.ok(existsSync(d) && !ended(p), 'nothing happens while run.sh runs');
  owner.kill('SIGKILL');
  await until('the folder goes', () => !existsSync(d));
  await until('the program ends', () => ended(p));
});

test('one `ps` that gives no answer ends no healthy copy', async () => {
  const d = folder(), owner = await program('stands in for run.sh'), bin = mkdtempSync(join(tmpdir(), 'ps-')), n = join(bin, 'n');
  folders.push(bin);
  // Its 1st, 4th and 9th answers are empty.
  writeFileSync(join(bin, 'ps'), `#!/bin/sh\necho x >> ${n}\ncase $(wc -l < ${n} | tr -d ' ') in 1 | 4 | 9) exit 1 ;; esac\nPATH=/bin:/usr/bin exec ps "$@"\n`, { mode: 0o700 });
  spawnSync(process.execPath, [COPY, 'guard', d, String(owner.pid)], { stdio: 'ignore', env: { ...process.env, PATH: `${bin}:${process.env.PATH}` } });
  await until('the guard has asked twelve times', () => existsSync(n) && readFileSync(n, 'utf8').length >= 24);
  assert.ok(existsSync(d));
  owner.kill('SIGKILL');
  await until('and it still cleans up when run.sh is gone', () => !existsSync(d));
});

test('--copy refuses what it cannot copy and what would lead it off this machine, and leaves no folder', () => {
  const tmp = mkdtempSync(join(tmpdir(), 'r-'));
  folders.push(tmp);
  const run = (args, env = {}) => spawnSync('bash', [RUN, ...args], { encoding: 'utf8', env: { PATH: process.env.PATH, HOME: tmp, TMPDIR: tmp, CADDY: 'true', ...env } });
  for (const [args, said, env] of [
    [['--copy', 'no-such'], /takes a template's name, one of: .*pond-village/],
    [['--copy', '../eden'], /takes a template's name/],
    [['--copy', 'pond-village', '--dir', tmp], /leave out --dir/],
    [['--host', '0.0.0.0', '--copy', 'pond-village'], /leave out --host/],
    [['--copy', 'pond-village'], /no public address/, { V2_PUBLIC_URL: 'https://world.example' }],
  ]) {
    const r = run(args, env);
    assert.equal(r.status, 1, r.stderr);
    assert.match(r.stderr, said);
  }
  assert.equal(spawnSync('ls', ['-A', tmp], { encoding: 'utf8' }).stdout.replace(/node-compile-cache\n/, ''), '');
});
