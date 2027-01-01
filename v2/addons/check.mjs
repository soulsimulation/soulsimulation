#!/usr/bin/env node
// What GitHub's first step asks of an add-on handed in (#10896, .github/workflows/addon.yml), and the two guards every pull
// request must pass (security.yml: paths, scrub), asked at home: by the same guards and the same build.sh, and by the
// worldd you name. GitHub builds its own from the official main, so with an older one the last answer can differ. Before a
// pull request is sent, for there every push of a fork waits until a maintainer starts the checks.
//
//   node v2/addons/check.mjs <name> --worldd <path to worldd> [--base <ref>]
//
// It builds rule.rs (`rustup`; v2/rust-toolchain.toml names the compiler, no engine is built) and says all it finds, not
// the first thing alone. It changes nothing in the folder. Build worldd from this checkout: an older one doesn't know a newer
// question. --base is the official main: `upstream/main` where `gh repo fork --remote` has made that, else `origin/main`
// where origin is the official repository; fetch it first. Exit 0: nothing was found against it. The second,
// two throwaway worlds, runs on GitHub; then an agent reads it and a maintainer decides.
import { execFileSync, spawnSync } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { checkAddon, rawChanges } from '../../.github/scripts/guards.mjs';
import { OFFICIAL, saysOf } from '../../tools/lib/addons.mjs';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const USAGE = `usage: node v2/addons/check.mjs <name> --worldd <path to worldd> [--base <ref>]
  --worldd  the engine's program, built from this checkout: an older one doesn't know a newer question
  --base    the official main, when neither upstream/main nor origin/main is that`;
const lastOf = (said, n) => String(said ?? '').trim().split('\n').slice(-n).join('\n');

/** What the first step has to say of add-on `name` in the checkout `root`: [{ ok, said }], one for each thing it asks. */
export function check({ root = ROOT, name, worldd, base }) {
  const git = (...args) => execFileSync('git', args, { cwd: root, encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'], maxBuffer: 1 << 26 });
  const known = ref => { try { git('rev-parse', '--verify', '--quiet', `${ref}^{commit}`); return true; } catch { return false; } };
  const folder = `v2/addons/${name}`, dir = join(root, folder), module = `${name.replaceAll('-', '_')}.wasm`, all = [];
  const say = (ok, said) => all.push({ ok, said });

  // 1. The change: this folder and nothing else, by what is committed, for that is what a pull request sends.
  // An origin that is a fork is not asked: what already lies on its main would not be counted, and a pull request sends it.
  const official = () => { try { return OFFICIAL.test(git('remote', 'get-url', 'origin').trim()); } catch { return false; } };
  const from = base ?? (known('upstream/main') ? 'upstream/main' : known('origin/main') && official() ? 'origin/main' : undefined);
  const meets = ref => { try { git('merge-base', ref, 'HEAD'); return true; } catch { return false; } };
  if (!from) say(false, 'the official main is not known here: there is no upstream/main, and origin/main is not there or not the official repository\'s. Fetch the official main and name it with --base');
  else if (!known(from)) say(false, `${from}: not in this checkout. Fetch the official main and name it with --base`);
  else if (!meets(from)) say(false, `this checkout is cut short: it doesn't reach back to where it left ${from}. git fetch --unshallow, then ask again`);
  else {
    const found = checkAddon(rawChanges(git('diff', '--raw', '--no-renames', '--no-ext-diff', '-z', `${from}...HEAD`)));
    if (found.name && found.name !== name) say(false, `the commits since ${from} change v2/addons/${found.name}, not ${folder}`);
    else if (!found.name) say(false, `nothing of ${folder} is committed since ${from}. Commit it: git add -f ${folder}, then git commit`);
    else if (found.problems.length) for (const p of found.problems) say(false, p);
    else say(true, `it changes ${folder} and nothing else since ${from}: ${found.isNew ? 'a new one' : 'a change to one that is there already'}`);
    // -f: a folder kept out of sight (.git/info/exclude) is seen too.
    const loose = git('status', '--porcelain', '--ignored', '--untracked-files=all', '--', folder).trim();
    // The two guards every pull request must pass, which read more than the change: a name the engine's own files use is one.
    for (const args of [['paths'], ['scrub', '--base', from]]) {
      const r = spawnSync(process.execPath, [join(root, '.github/scripts/guards.mjs'), ...args], { cwd: root, encoding: 'utf8' });
      if (r.status === 0) continue;
      const taken = /names: it is part of the engine/.test(r.stdout + r.stderr) ? '\nThe engine\'s own files use this name, so give the add-on another one' : '';
      say(false, lastOf(r.stdout + r.stderr, 12) + taken);
    }
    if (found.name === name && loose) say(false, `${folder} isn't as it is committed:\n${loose}`);
  }

  // 2. The module is what rule.rs builds.
  const tmp = mkdtempSync(join(tmpdir(), 'addon-')), built = join(tmp, module);
  try {
    const build = spawnSync(join(root, 'v2/addons/build.sh'), [name, built], { encoding: 'utf8' });
    if (!existsSync(join(dir, module))) say(false, `${folder}/${module}: not there. Make it: v2/addons/build.sh ${name}`);
    // Another compiler may make other bytes than GitHub's, which is the one v2 names.
    const wants = /^channel *= *"(.*)"$/m.exec(readFileSync(join(root, 'v2/rust-toolchain.toml'), 'utf8'))?.[1];
    const has = spawnSync('rustc', ['--version'], { cwd: dir, encoding: 'utf8' }).stdout?.split(' ')[1]; // none: build.sh has said it
    if (has && has !== wants) say(false, `rustc here is ${has}, and GitHub builds with ${wants} (v2/rust-toolchain.toml), so its module may differ. Use rustup's rustc, with no RUSTUP_TOOLCHAIN set`);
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

/** The pull request's text, to be read and sent as it is: others find an add-on that waits by its folder's name in there. */
export function request(name, { rule, took }) {
  return [`title: Add-on: ${name}`, '', saysOf(rule) || '<one line: what it does>', '', `It changes only \`v2/addons/${name}\`. ${took.split('\n').at(-1)}`, `\`node v2/addons/check.mjs ${name}\` found nothing against it.`, '', 'For soulsimulation/soulsimulation#<the issue it was claimed on>.'].join('\n');
}

function main(argv) {
  const opt = flag => { const i = argv.indexOf(flag); return i < 0 ? undefined : argv.splice(i, 2)[1]; };
  const worldd = opt('--worldd'), base = opt('--base'), [name, ...more] = argv;
  if (!worldd || more.length || !/^[a-z][a-z0-9-]{0,39}$/.test(name ?? '')) { console.error(USAGE); return 2; }
  if (!existsSync(join(ROOT, 'v2/addons', name))) { console.error(`v2/addons/${name}: no such folder`); return 2; }
  const all = check({ name, worldd, base }), bad = all.filter(a => !a.ok).length;
  for (const { ok, said } of all) console.log(`${ok ? 'ok ' : 'NO '} ${said.replaceAll('\n', '\n    ')}`);
  console.log(bad ? `\nNot ready to send: ${bad} to mend.` : '\nNothing found against it. On GitHub the first step asks the same, with the engine of the official main. Two throwaway worlds follow, then an agent reads it, and a maintainer decides.');
  if (!bad) console.log(`\nNothing is sent by this. A text for the pull request, its title on the first line: the owner of the account it goes out from reads it, and it is sent on their yes. Keep the folder's name in it: others find the add-on by that while it waits.\n\n${request(name, { rule: readFileSync(join(ROOT, 'v2/addons', name, 'rule.rs'), 'utf8'), took: all.at(-1).said })}`);
  return bad ? 1 : 0;
}
if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) process.exitCode = main(process.argv.slice(2));
