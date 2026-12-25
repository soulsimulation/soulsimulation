#!/usr/bin/env node
// How old a machine's launcher is (#9982): which commit it was built from, and what changed it since. A release does
// not lay the launcher (`supervisor`, also the alarm daemon's program), so it can be older than its release, and a
// merged change to it is not in force there. Read only: git, and GitHub's list of install runs when `gh` is there.
//
//   INSTALL_TARGET=<ssh target> bash v2/tools/ops/install.sh remote launcher which     asks the machine, then this
//   node v2/tools/ops/launcher-since.mjs commit <sha> | laid <unix seconds> [--to <commit>]
//
// `commit`: a release on the machine names the installed file's hash. `laid`: none does, so the file's own date: the
// install run that was under way then names the commit (install-v2 builds what it lays), else the last one before it.
import { execFileSync } from 'node:child_process';
import { join } from 'node:path';
import { isMain } from './is-main.mjs';

const CRATES = 'v2/crates/', UNITS = 'v2/tools/ops/units/';
/** What the launcher step lays (install.sh LAUNCHER): the program's own crate and the three unit files. */
const OWN = [`${CRATES}supervisor`, ...['worldd@', 'souls-gateway@', 'souls-agents'].map((u) => `${UNITS}${u}.service`)];
const REPO = join(import.meta.dirname, '../../..');

/** install-v2's runs, newest first: [{ headSha, createdAt, updatedAt }]. */
const installRuns = () => JSON.parse(execFileSync('gh', ['run', 'list', '-R', 'soulsimulation/soulsimulation', '--workflow', 'install-v2.yml', '--limit', '100', '--json', 'headSha,createdAt,updatedAt'], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }));

/** The report's lines. `runs` gives the install runs; it may throw (no gh, no network). */
export function since(kind, value, { to = 'HEAD', repo = REPO, runs = installRuns } = {}) {
  const git = (...a) => execFileSync('git', ['-c', 'gc.auto=0', '-c', 'maintenance.auto=false', '-C', repo, ...a], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim();
  const day = (ms) => `${new Date(ms).toISOString().slice(0, 16).replace('T', ' ')} UTC`;
  let from, how;
  if (kind === 'commit' && /^[0-9a-f]{40}$/.test(value)) [from, how] = [value, 'by its hash, which that release names'];
  else if (kind === 'laid' && /^\d{9,11}$/.test(value)) {
    const at = Number(value) * 1000;
    let run;
    try { run = runs().find((r) => Date.parse(r.createdAt) <= at && at <= Date.parse(r.updatedAt)); } catch { /* the date alone */ }
    if (run) [from, how] = [run.headSha, `by the install run that was under way when it was laid, ${day(at)}`];
    else [from, how] = [git('rev-list', '-1', `--before=${value}`, to), `or an earlier one: it was laid ${day(at)}, and no install run is known for that minute`];
  } else throw Error('commit <40 hex digits> | laid <unix seconds>');
  try { git('merge-base', '--is-ancestor', from, to); } catch { throw Error(`${from || 'the commit'} is not in the history of ${to} here: git fetch first`); }
  // the crates of this workspace the program is built with, as `to` names them
  const built = new Set(), todo = ['supervisor'];
  while (todo.length) {
    const toml = git('show', `${to}:${CRATES}${todo.pop()}/Cargo.toml`).split(/^\[(?=dev-dependencies)/m)[0];
    for (const [, c] of toml.matchAll(/path\s*=\s*"\.\.\/([\w-]+)"/g)) if (c !== 'supervisor' && !built.has(c)) { built.add(c); todo.push(c); }
  }
  const log = (...paths) => git('log', '--reverse', '--format=%cs %s', `${from}..${to}`, '--', ...paths).split('\n').filter(Boolean);
  const own = log(...OWN), rest = git('rev-list', '--count', `${from}..${to}`, '--', ...[...built].map((c) => `${CRATES}${c}/src`));
  return [
    `This machine's launcher is the one of ${from.slice(0, 12)} (${git('log', '-1', '--format=%cs', from)}), ${how}.`,
    own.length ? `Since then, up to ${git('rev-parse', '--short=12', to)}, ${own.length} change${own.length === 1 ? '' : 's'} touched it or its unit files, and none is in force there:` : `Since then, up to ${git('rev-parse', '--short=12', to)}, no change touched it or its unit files.`,
    ...own.map((l) => `  ${l}`),
    ...(rest === '0' ? [] : [`${rest} more touched the crates it is built with (${[...built].sort().join(', ')}); some may reach it.`]),
  ];
}

if (isMain(import.meta.url)) {
  const [kind, value, flag, to] = process.argv.slice(2);
  try {
    if (flag !== undefined && (flag !== '--to' || !to)) throw Error('launcher-since.mjs commit <sha> | laid <unix seconds> [--to <commit>]');
    console.log(since(kind, value, to ? { to } : {}).join('\n'));
  } catch (e) {
    console.error(`launcher-since: ${e.message}`);
    process.exit(1);
  }
}
