#!/usr/bin/env node
// What GitHub's first step asks of an add-on handed in (#10896, .github/workflows/addon.yml), asked at home: by the same
// guard, the same build.sh and the same worldd. Before a pull request is sent, for there every push of a fork waits until a
// maintainer starts the checks.
//
//   node v2/addons/check.mjs <name> --worldd <path to worldd> [--base <ref>]
//
// It builds rule.rs (`rustup`; v2/rust-toolchain.toml names the compiler, no engine is built) and says all it finds, not
// the first thing alone. It changes nothing in the folder. --base is the official main: `upstream/main` where `gh repo fork
// --remote` has made that, else `origin/main`; fetch it first. Exit 0: the first step has nothing against it. The second,
// two throwaway worlds, runs on GitHub; then an agent reads it and a maintainer decides.
import { execFileSync, spawnSync } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { checkAddon, rawChanges } from '../../.github/scripts/guards.mjs';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const USAGE = 'usage: node v2/addons/check.mjs <name> --worldd <path to worldd> [--base <ref>]';
const lastOf = (said, n) => String(said ?? '').trim().split('\n').slice(-n).join('\n');

/** What the first step has to say of add-on `name` in the checkout `root`: [{ ok, said }], one for each thing it asks. */
export function check({ root = ROOT, name, worldd, base }) {
  const git = (...args) => execFileSync('git', args, { cwd: root, encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'], maxBuffer: 1 << 26 });
  const known = ref => { try { git('rev-parse', '--verify', '--quiet', `${ref}^{commit}`); return true; } catch { return false; } };
  const folder = `v2/addons/${name}`, dir = join(root, folder), module = `${name.replaceAll('-', '_')}.wasm`, all = [];
  const say = (ok, said) => all.push({ ok, said });

  // 1. The change: this folder and nothing else, by what is committed, for that is what a pull request sends.
  const from = base ?? ['upstream/main', 'origin/main'].find(known);
  const meets = ref => { try { git('merge-base', ref, 'HEAD'); return true; } catch { return false; } };
  if (!from || !known(from)) say(false, `${from ?? 'upstream/main, origin/main'}: not in this checkout. Fetch the official main and name it with --base`);
  else if (!meets(from)) say(false, `this checkout is cut short: it doesn't reach back to where it left ${from}. git fetch --unshallow, then ask again`);
  else {
    const found = checkAddon(rawChanges(git('diff', '--raw', '--no-renames', '--no-ext-diff', '-z', `${from}...HEAD`)));
    if (found.name && found.name !== name) say(false, `the commits since ${from} change v2/addons/${found.name}, not ${folder}`);
    else if (!found.name) say(false, `nothing of ${folder} is committed since ${from}. Commit it: git add -f ${folder}`);
    else if (found.problems.length) for (const p of found.problems) say(false, p);
    else say(true, `it changes ${folder} and nothing else since ${from}: ${found.isNew ? 'a new one' : 'a change to one that is there already'}`);
    // -f: a folder kept out of sight (.git/info/exclude) is seen too.
    const loose = git('status', '--porcelain', '--ignored', '--untracked-files=all', '--', folder).trim();
    if (found.name === name && loose) say(false, `${folder} isn't as it is committed:\n${loose}`);
  }

  // 2. The module is what rule.rs builds.
  const tmp = mkdtempSync(join(tmpdir(), 'addon-')), built = join(tmp, module);
  try {
    const build = spawnSync(join(root, 'v2/addons/build.sh'), [name, built], { encoding: 'utf8' });
    if (!existsSync(join(dir, module))) say(false, `${folder}/${module}: not there. Make it: v2/addons/build.sh ${name}`);
    if (build.status !== 0) say(false, `rule.rs does not build:\n${/rustc: (command )?not found/.test(build.stderr) ? 'rustc is not found. It comes with https://rustup.rs' : lastOf(build.stderr || build.error?.message, 12)}`);
    else if (existsSync(join(dir, module))) {
      const same = readFileSync(built).equals(readFileSync(join(dir, module)));
      say(same, same ? 'its module is what rule.rs builds, byte for byte' : `${folder}/${module} is not what rule.rs builds. If rule.rs is right: v2/addons/build.sh ${name}, and commit the module`);
    }
  } finally { rmSync(tmp, { recursive: true, force: true }); }

  // 3. A world takes it, and its own test holds.
  const took = spawnSync(worldd, ['addon', '--check', dir], { encoding: 'utf8' });
  say(took.status === 0, took.error ? `${worldd}: ${took.error.code === 'ENOENT' ? 'not found. --worldd is the full path of the engine\'s program' : took.error.message}` : lastOf(took.status === 0 ? took.stdout : took.stderr, 12));
  return all;
}

function main(argv) {
  const opt = flag => { const i = argv.indexOf(flag); return i < 0 ? undefined : argv.splice(i, 2)[1]; };
  const worldd = opt('--worldd'), base = opt('--base'), [name, ...more] = argv;
  if (!worldd || more.length || !/^[a-z][a-z0-9-]{0,39}$/.test(name ?? '')) { console.error(USAGE); return 2; }
  if (!existsSync(join(ROOT, 'v2/addons', name))) { console.error(`v2/addons/${name}: no such folder`); return 2; }
  const all = check({ name, worldd, base }), bad = all.filter(a => !a.ok).length;
  for (const { ok, said } of all) console.log(`${ok ? 'ok ' : 'NO '} ${said.replaceAll('\n', '\n    ')}`);
  console.log(bad ? `\nThe first step on GitHub would stop it: ${bad} to mend.` : '\nThe first step on GitHub has nothing against it. Two throwaway worlds follow there, then an agent reads it, and a maintainer decides.');
  return bad ? 1 : 0;
}
if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) process.exitCode = main(process.argv.slice(2));
