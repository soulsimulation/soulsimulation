// What an add-on (`v2/addons/<name>`) says of itself, which question of the engine it answers, and whose it is, for whoever
// lists them. What lies in a checkout may be a stranger's: a pull request somebody fetched to try it lies in v2/addons like
// an accepted one, and its words are read by the owner's agent.
import { execFileSync } from 'node:child_process';
import { lstatSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

/** An add-on's own test, by the question it is for: one of the three, never more. */
export const TESTS = Object.freeze({ weather: 'days.json', pace: 'paces.json', act: 'acts.json' });
export const ADDON_NAME = /^[a-z][a-z0-9-]{0,39}$/;
/** The address of the official repository, as a remote has it. */
export const OFFICIAL = /[:/]soulsimulation\/soulsimulation(\.git)?\/?$/i;
/** Where the ones stand that others handed in and nobody accepted yet: open pull requests that name the folder. */
export const HANDED_IN = 'https://github.com/soulsimulation/soulsimulation/pulls?q=is%3Apr+is%3Aopen+%22v2%2Faddons%22';
/** More than anybody reads of a rule.rs. */
const SOURCE_MOST = 262_144;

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

/**
 * Whose the add-ons of the checkout `root` are, by git, asked by name: {official, home, by}.
 * `official`: the folder is exactly as the official main has it, now or where this checkout left it. A clone of one release
 *   alone has no main: there it is the release's tag, while that is the only one, for tags come along from a fork.
 * `home`: it is not, and no commit known here that touches it is anybody else's: each was made in this checkout (its reflog
 *   says so, which no fetch brings along) under its own address. Files copied in by hand leave no trace for git to show.
 * `by`: the name on the last commit of somebody else's, in their words. What git cannot show is neither official nor home.
 */
export function whoseIn(root) {
  const git = (...args) => { try { return execFileSync('git', ['-c', 'core.fsmonitor=false', ...args], { cwd: root, encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'], maxBuffer: 1 << 26 }); } catch { return null; } };
  const lines = (said) => (said ?? '').split('\n').filter(Boolean), commit = (ref) => git('rev-parse', '--verify', '--quiet', `${ref}^{commit}`)?.trim();
  const remotes = lines(git('config', '--get-regexp', '^remote\\..*\\.url$')).flatMap((l) => { const [, name, url] = /^remote\.(.+)\.url (.+)$/.exec(l) ?? []; return OFFICIAL.test(url ?? '') ? [name] : []; });
  const mains = remotes.map((r) => commit(`refs/remotes/${r}/main`)).filter(Boolean);
  const tags = mains.length || !remotes.length ? [] : lines(git('tag', '--list')).filter((t) => /^v\d+\.\d+(\.\d+)?$/.test(t));
  const from = [...new Set([...mains, ...mains.map((m) => git('merge-base', m, 'HEAD')?.trim()), ...(tags.length === 1 ? [commit(`refs/tags/${tags[0]}`)] : [])].filter(Boolean))];
  const names = (files) => files.split('\0').flatMap((f) => /^v2\/addons\/([^/]+)\//.exec(f)?.[1] ?? []);
  const loose = git('ls-files', '-z', '--others', '--', 'v2/addons');
  const other = from.map((c) => git('diff', '--name-only', '-z', '--no-renames', '--no-ext-diff', '--no-textconv', c, '--', 'v2/addons'))
    .filter((d) => d !== null && loose !== null).map((d) => new Set([...names(d), ...names(loose)]));
  const me = git('config', 'user.email')?.trim(), made = new Set(lines(git('reflog', '--all', '--format=%H %gs')).flatMap((l) => /^(\S+) (?:commit|rebase|cherry-pick)\b/.exec(l)?.[1] ?? []));
  const all = ['--all', '--reflog', 'HEAD', ...(commit('FETCH_HEAD') ? ['FETCH_HEAD'] : [])];
  return (name) => {
    if (other.some((o) => !o.has(name))) return { official: true, home: false, by: null };
    const known = ADDON_NAME.test(name) && from.length ? git('log', '--format=%H%x09%ae%x09%an', ...all, '--not', ...from, '--', `v2/addons/${name}`) : null;
    const theirs = lines(known).map((l) => l.split('\t')).find(([id, address]) => !me || address !== me || !made.has(id));
    return { official: false, home: known !== null && !theirs, by: theirs ? oneLine(theirs.slice(2).join(' '), 40).replaceAll('"', '\'') : null };
  };
}
