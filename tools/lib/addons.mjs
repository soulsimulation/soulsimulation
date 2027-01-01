// What an add-on (`v2/addons/<name>`) says of itself, which question of the engine it answers, and what is known of whose it
// is. What lies in a checkout may be a stranger's: a pull request somebody fetched to try it lies in v2/addons like an
// accepted one, and its words are read by the owner's agent.
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { appendFileSync, lstatSync, mkdirSync, readdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

/** An add-on's own test, by the question it is for: one of the three, never more. */
export const TESTS = Object.freeze({ weather: 'days.json', pace: 'paces.json', act: 'acts.json' });
export const ADDON_NAME = /^[a-z][a-z0-9-]{0,39}$/;
/** The address of the official repository, as a remote or a clone has it: on GitHub, and no folder or host that ends alike. */
export const OFFICIAL = /^(?:https:\/\/(?:[^/@]+@)?github\.com\/|(?:ssh:\/\/)?git@github\.com[:/])soulsimulation\/soulsimulation(?:\.git)?\/?$/i; // GitHub's public address, no private one. scrub-guard: allow
/** Where the ones stand that others handed in and nobody accepted yet: open pull requests that name the folder. */
export const HANDED_IN = 'https://github.com/soulsimulation/soulsimulation/pulls?q=is%3Apr+is%3Aopen+%22v2%2Faddons%22';
/** More than anybody reads of a rule.rs. */
const SOURCE_MOST = 262_144;
/** What the engine takes of a module. */
export const MODULE_MOST = 1_048_576;
export const moduleOf = (name) => `${name.replaceAll('-', '_')}.wasm`;

/** The rule.rs of `folder`: its text; undefined when there is none; null for what is not read: a link, a folder, a device, one too large. */
export function sourceOf(folder) {
  const file = join(folder, 'rule.rs');
  try {
    const it = lstatSync(file, { throwIfNoEntry: false });
    return it && (it.isFile() && it.size <= SOURCE_MOST ? readFileSync(file, 'utf8') : null);
  } catch { return null; }
}

/** Somebody's words as one line of at most `most` characters, with nothing in it that does not show or that a terminal obeys. */
export function oneLine(words, most) {
  const all = [...words.replace(/[\p{C}\p{Default_Ignorable_Code_Point}\p{Zl}\p{Zp}]+/gu, ' ').replace(/\s+/g, ' ').trim()];
  return all.length > most ? `${all.slice(0, most - 1).join('')}…` : all.join('');
}
/** The first paragraph of the `//!` lines a rule.rs begins with, as one line; '' when it has none. They are its maker's words. */
export function saysOf(source) {
  const said = [];
  for (const line of source.slice(0, 8000).split(/\r?\n/)) { const text = /^\/\/!(.*)$/.exec(line)?.[1].trim(); if (!text) break; said.push(text); }
  return oneLine(said.join(' '), 300);
}

/** The files of `folder` by name, as bytes; null when it is none, or anything but a few plain files of a module's size lies in it. */
function filesOf(folder) {
  try {
    if (!lstatSync(folder).isDirectory()) return null;
    const all = readdirSync(folder, { withFileTypes: true });
    if (all.length > 8 || all.some((f) => !f.isFile() || lstatSync(join(folder, f.name)).size > MODULE_MOST)) return null;
    return new Map(all.map((f) => [f.name, readFileSync(join(folder, f.name))]));
  } catch { return null; }
}
/** What tells this folder from another that lies, or will lie, in the same place. */
const folderId = (folder) => { try { const it = lstatSync(folder, { bigint: true }); return it.isDirectory() ? `${it.dev}:${it.ino}:${it.birthtimeNs}` : null; } catch { return null; } };

const gitIn = (root) => (args, input) => {
  // Nothing is fetched by asking, no program of the checkout's settings is started, and no commit is read as another.
  try { return execFileSync('git', ['-c', 'core.fsmonitor=false', ...args], { cwd: root, encoding: 'utf8', input, stdio: [input === undefined ? 'ignore' : 'pipe', 'pipe', 'ignore'], maxBuffer: 1 << 26, env: { ...process.env, GIT_NO_LAZY_FETCH: '1', GIT_NO_REPLACE_OBJECTS: '1' } }); } catch { return null; }
};
const lines = (said) => (said ?? '').split('\n').filter(Boolean);

/** What this computer noted of the add-ons of the checkout `root`: {made: {name: its folder's id}, yes: [hash]}. It lies in the
 *  checkout's own git folder, where no fetch, checkout, patch or unpacked add-on writes. */
const notesAt = (root) => { const at = gitIn(root)(['rev-parse', '--absolute-git-dir'])?.replace(/\n$/, ''); return at ? join(at, 'souls-addons.json') : null; };
export function notes(root) {
  let it; try { it = JSON.parse(readFileSync(notesAt(root), 'utf8')); } catch { /* none yet */ }
  return { made: Object.assign(Object.create(null), it?.made), yes: Array.isArray(it?.yes) ? it.yes : [] };
}
/** Changes them by `change`; false when they cannot be written. */
function note(root, change) {
  const at = notesAt(root), it = notes(root);
  change(it);
  try { writeFileSync(`${at}.${process.pid}`, `${JSON.stringify(it)}\n`); renameSync(`${at}.${process.pid}`, at); return true; } catch { return false; }
}
/** Notes that the folder `name` was begun here, and has git leave it out (.git/info/exclude): a start of a world puts all else
 *  that is new in v2 into git's store, to tell one engine from another (v2/tools/dev/engine-build.mjs). */
export function noteMade(root, name) {
  const out = gitIn(root)(['rev-parse', '--path-format=absolute', '--git-path', 'info/exclude'])?.replace(/\n$/, '');
  try { mkdirSync(dirname(out), { recursive: true }); appendFileSync(out, `\n/v2/addons/${name}/\n`); } catch { return false; }
  return note(root, (it) => { it.made[name] = folderId(join(root, 'v2/addons', name)); });
}
/** Notes an owner's yes, so that the same is not asked twice. */
export const noteYes = (root, yes) => note(root, (it) => { it.yes = [...new Set([...it.yes, yes])]; });

/**
 * What is known of the add-ons in v2/addons of the checkout `root`, asked by a folder's exact name: {official, own, module,
 * files, taken}. Only two things are ever taken for known; all else may be anybody's, and nobody guesses.
 * `official`: every file of the folder, and no other, is byte for byte what the official main has under that name, now or
 *   where this checkout left it; in a clone of one release, what that release has.
 * `own`: it was begun here (`noteMade`), lies in that same folder still, and git does not have it: its index does not name it,
 *   and neither its rule.rs nor its module is in its store, where a fetch puts all it brings. What is typed or patched into
 *   the folder by hand is the work of whoever works here: nothing tells one from the other.
 * `module`: the SHA-256 of the module these were found for. `files`: an official one's. `taken`: whether the index or the
 *   official main has the name, null when git does not say.
 */
export function whoseIn(root) {
  const git = gitIn(root), commit = (ref) => git(['rev-parse', '--verify', '--quiet', `${ref}^{commit}`])?.trim();
  const remotes = lines(git(['config', '--get-regexp', '^remote\\..*\\.url$'])).flatMap((l) => { const [, name, url] = /^remote\.(.+)\.url (.+)$/.exec(l) ?? []; return OFFICIAL.test(url ?? '') ? [name] : []; });
  const mains = remotes.map((r) => commit(`refs/remotes/${r}/main`)).filter(Boolean);
  // A clone of one release has no main. Its reflog says what was cloned from where, and no fetch writes that.
  const cloned = mains.length ? [] : lines(git(['reflog', '--format=%H %gs', 'main-worktree/HEAD'])).flatMap((l) => { const [, id, url] = /^(\S+) clone: from (.+)$/.exec(l) ?? []; return OFFICIAL.test(url ?? '') && lines(git(['tag', '--points-at', id])).some((t) => /^v\d+\.\d+(\.\d+)?$/.test(t)) ? [id] : []; });
  const from = [...new Set([...mains, ...mains.map((m) => git(['merge-base', m, 'HEAD'])?.trim()), ...cloned].filter(Boolean))];
  /** Of each of these commits: by add-on, its files' ids. A link or another repository inside has none that fits a file. */
  const trees = from.map((c) => {
    const all = new Map();
    for (const l of (git(['ls-tree', '-r', '-z', '--full-tree', c, '--', 'v2/addons/']) ?? '').split('\0')) {
      const [, mode, id, name, file] = /^(\d+) \w+ (\w+)\tv2\/addons\/([^/]+)\/(.+)$/s.exec(l) ?? [];
      if (name) all.set(name, (all.get(name) ?? new Map()).set(file, /^100(755|644)$/.test(mode) ? id : 'no file'));
    }
    return all;
  });
  const idOf = (bytes, length) => createHash(length === 64 ? 'sha256' : 'sha1').update(`blob ${bytes.length}\0`).update(bytes).digest('hex');
  const empty = git(['hash-object', '--stdin'], '')?.trim().length, made = notes(root).made;
  return (name) => {
    const folder = join(root, 'v2/addons', name), files = ADDON_NAME.test(name) ? filesOf(folder) : null, its = files?.get(moduleOf(name)), rule = files?.get('rule.rs');
    const module = its ? createHash('sha256').update(its).digest('hex') : null, index = git(['ls-files', '--', `:(literal)v2/addons/${name}`]), taken = index === null ? null : index !== '' || trees.some((t) => t.has(name));
    if (files && trees.some((t) => { const there = t.get(name); return there?.size === files.size && [...files].every(([f, bytes]) => there.get(f) === idOf(bytes, there.get(f)?.length)); })) return { official: true, own: false, module, files, taken };
    const begun = its && rule && index === '' && made[name] && made[name] === folderId(folder);
    const stored = begun ? lines(git(['cat-file', '--batch-check'], `${idOf(its, empty)}\n${idOf(rule, empty)}\n`)) : [];
    return { official: false, own: stored.length === 2 && stored.every((l) => l.endsWith(' missing')), module, files: null, taken };
  };
}
