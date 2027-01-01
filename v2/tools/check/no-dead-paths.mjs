#!/usr/bin/env node
// Every path a document names exists, and every document a source file names (V3 #4039, X14 #2838; every document
// since #12300).
//
//   node v2/tools/check/no-dead-paths.mjs [<path>...]      the whole tree, or only findings in files under the paths given
//
// Documents are the tracked Markdown files, `.github/ISSUE_TEMPLATE` and docs/process/PROOF-POLICY.yml. Left out:
// what tells the past (HISTORY below). In a document it reads
//   - each relative link: the file is in the tree, and `#anchor` is one of its headings;
//   - each path that starts at a folder of the repository's root (`v2/…`, `tools/…`, `docs/…`): it is in the tree.
//     Not read: a name with a placeholder in it (`<id>`, `*`, `{a,b}`, `$X`, `…`), what git ignores (a build's output),
//     and a path of the Soul client's repository, said to be one just before it.
// In every other tracked text file it reads each `docs/….md` and `v2/docs/….md`, from the root, from v2/ or from the file's
// own folder, with its anchor; in a test file only in its comments, since a test makes up names. A run starts with a
// self-test on seeded files, so a rule that stopped finding anything fails.
import { execFileSync, spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { posix, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { help } from '../../../tools/lib/help.mjs';

/** What tells the past, and names what was there then: `[pattern, why]`. */
export const HISTORY = [
  [/^CHANGELOG\.md$|^changes\/(?!README\.md)/, 'what each release changed'],
  [/^docs\/site\/changelog/, 'the same, for players'],
  [/^worlds\/patches\//, 'edits once made to a world, with their receipts'],
  [/^tools\/test-harness\/(renames|quarantine)\.json$/, 'removed tests, each with its reason'],
  [/^packages\/conformance\/conformance\/[^/]+\.json$/, 'pins, each with the note of its day'],
  [/^v2\/client\/test\/compat\/released\//, 'clients released before'],
  [/^worlds\/.*\.json$|\/public(?:-assets)?\/engine\/[^/]+\.json$/, 'data pinned by its hash: a changed note would be another world'],
  [/^packages\/music\/history\//, 'what was taken from another repository, by its paths there'],
  [/^tools\/world-launcher\/deploy\/sim-worlds-telemetry@\.service$/, 'a unit file on the machine, compared byte for byte at a release: its comment waits for the next change of it'],
];
/** Names that look like a path of the tree and are something else: `[pattern, what]`. */
const OTHER = [
  [/^worlds\/(?:assets|directory)$/, "folders of a stage's data"],
  [/^changes\/[\w-]+\.md$/, 'a fragment, which goes with its release'],
  [/^(?:[\w-]+\.)+[a-z]+\/docs\//, 'an address of the site'],
];
/** Folders that stand, or stood, at the root: a name below them is dead unless the file is there. */
const GONE_ROOTS = ['mars', 'vendor'];
const TEXT = /\.(?:md|mjs|cjs|js|ts|tsx|jsx|rs|sh|ya?ml|json|toml|css|html|txt|py|service|slice|timer|conf|snippet|caddy)$|(?:^|\/)(?:Caddyfile|Dockerfile|\.env\.example|deploy\.env\.example)$/;
/** This file, whose self-test names files that are not there. */
const SELF = 'v2/tools/check/no-dead-paths.mjs';
const isDoc = (f) => f.endsWith('.md') || /^\.github\/ISSUE_TEMPLATE\//.test(f) || f === 'docs/process/PROOF-POLICY.yml';

const escape = (s) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
/** The anchors GitHub gives a Markdown text: its headings, and any `id=`/`name=` written by hand. */
export function anchors(text) {
  const out = new Set(), seen = new Map();
  let fence = null;
  for (const line of text.split('\n')) {
    const f = /^\s*(```+|~~~+)/.exec(line);
    if (f) { if (!fence) fence = f[1][0]; else if (f[1][0] === fence) fence = null; continue; }
    if (fence) continue;
    for (const m of line.matchAll(/\b(?:id|name)="([^"]+)"/g)) out.add(m[1]);
    const h = /^#{1,6}\s+(.*?)\s*#*\s*$/.exec(line);
    if (!h) continue;
    const slug = h[1].replace(/\[([^\]]*)\]\([^)]*\)/g, '$1').replace(/<[^>]+>/g, '').toLowerCase()
      .replace(/[^\p{L}\p{N}\p{M}\s_-]/gu, '').replace(/\s/g, '-');
    const n = seen.get(slug) ?? 0;
    seen.set(slug, n + 1);
    out.add(n ? `${slug}-${n}` : slug);
  }
  return out;
}

/** The tree's files and the folders that hold them. */
export function tree(files) {
  const has = new Set(files);
  for (const f of files) for (let d = posix.dirname(f); d !== '.' && !has.has(d); d = posix.dirname(d)) has.add(d);
  return has;
}

const lineOf = (text, i) => text.slice(0, i).split('\n').length;
const isTest = (f) => /\.test\.[cm]?[jt]sx?$|(?:^|\/)tests?\//.test(f);
/** Whether the text before `i` on its line opens a comment. */
const inComment = (text, i) => /(?:^|\s)(?:\/\/|\/\*|\*|#)/.test(text.slice(text.lastIndexOf('\n', i - 1) + 1, i));
/** Whether `i` stands in a fenced block whose commands went into v2/ before it. */
const afterCdV2 = (text, i) => { const from = text.lastIndexOf('\n```', i); return from >= 0 && /\bcd v2\b/.test(text.slice(from, i)); };
/** The text with its inline code blanked, so a pattern in backticks is not read as a link. */
const noCode = (text) => text.replace(/`[^`\n]*`/g, (m) => (/\]\(/.test(m) ? ' '.repeat(m.length) : m));
const PLACEHOLDER = /[<>*{}$…]|\.\.\./;

/** Everything `file` names that is not there: `{file, line, name, why}`. `read` gives a tracked file's text. */
export function dead(file, text, has, read) {
  const out = [], heads = new Map();
  const anchored = (target, anchor) => {
    if (!anchor || !target.endsWith('.md')) return true;
    if (!heads.has(target)) heads.set(target, anchors(target === file ? text : read(target)));
    return heads.get(target).has(decodeURIComponent(anchor));
  };
  const say = (i, name, why) => { if (!OTHER.some(([re]) => re.test(name))) out.push({ file, line: lineOf(text, i), name, why }); };
  const elsewhere = (i) => OTHER_REPOSITORY.test(text.slice(Math.max(0, i - 80), i)) || CLIENT_CHECKOUT.test(text.slice(Math.max(0, i - 250), i));
  if (isDoc(file)) {
    for (const m of noCode(text).matchAll(/\]\(\s*<?([^)\s>]+)>?(?:\s+"[^"]*")?\s*\)|^\[[^\]]+\]:\s*(\S+)/gm)) {
      const link = m[1] ?? m[2];
      if (/^[a-z][a-z0-9+.-]*:|^\/|[\^[\]]/i.test(link) || PLACEHOLDER.test(link)) continue;
      const [path, anchor] = link.split('#');
      const target = path ? posix.normalize(posix.join(posix.dirname(file), path)).replace(/\/$/, '') : file;
      if (target !== '.' && !target.startsWith('..') && !has.has(target)) say(m.index, link, 'no such file');
      else if (!anchored(target, anchor)) say(m.index, link, 'no such heading');
    }
    const roots = [...new Set([...has].filter((p) => !p.includes('/') && [...ROOT_DIRS(has)].includes(p)).concat(GONE_ROOTS))];
    const re = new RegExp(`(?<![\\w./@:~$}>*-])(?:\\./)?(?:${roots.map(escape).join('|')})/[^\\s\`'"()\\[\\]|,;]*`, 'g');
    for (const m of text.matchAll(re)) {
      if (PLACEHOLDER.test(m[0]) || /^[<*{$]/.test(text.slice(m.index + m[0].length))) continue;
      const name = m[0].replace(/^\.\//, '').replace(/#.*$/, '').replace(/[:.!?_]+$/, '').replace(/:\d[\d:-]*$/, '').replace(/::.*$/, '').replace(/\/+$/, '');
      if (!name.includes('/') || has.has(name) || beside(file, name, has) || elsewhere(m.index)) continue;
      if (has.has(`v2/${name}`) && afterCdV2(text, m.index)) continue;
      say(m.index, name, 'no such path');
    }
  } else {
    for (const m of text.matchAll(/(?<![\w@:~$}>*-])((?:\.\.?\/)*(?:[\w.-]+\/)*?docs\/[\w./-]+?\.(?:md|yml))(?:#([\w-]+))?(?![\w/])/g)) {
      const target = beside(file, m[1], has) ?? (has.has(m[1]) ? m[1] : null);
      if (elsewhere(m.index) || /^ (?:in|of) soulsimulation\/soul\b/.test(text.slice(m.index + m[0].length))) continue;
      if (isTest(file) && !inComment(text, m.index)) continue;
      if (!target) say(m.index, m[1], 'no such document');
      else if (!anchored(target, m[2])) say(m.index, `${m[1]}#${m[2]}`, 'no such heading');
    }
  }
  return out;
}
/** `name` read from v2/ or from the file's own folder, or null. */
function beside(file, name, has) {
  const from = [posix.dirname(file), ...(file.startsWith('v2/') ? ['v2'] : [])];
  return from.map((d) => posix.normalize(posix.join(d, name))).find((p) => has.has(p)) ?? null;
}
const ROOT_DIRS = (has) => { const d = new Set(); for (const p of has) if (p.includes('/')) d.add(p.slice(0, p.indexOf('/'))); return d; };
/** A document of the Soul client's repository, named with it just before. */
const OTHER_REPOSITORY = /soulsimulation\/soul(?:\/blob\/\w+\/|[`' :),]*)$|\bsoul(?:'s)?[ `:]+$/;
const CLIENT_CHECKOUT = /(?:\bsoul checkout\b|checkout of `?soulsimulation\/soul\b)/;

export function check(files, read, ignored = () => new Set()) {
  const has = tree(files), rows = [];
  for (const file of files) {
    if (!isDoc(file) && !TEXT.test(file)) continue;
    if (HISTORY.some(([re]) => re.test(file)) || file === SELF) continue;
    const text = read(file);
    if (text.includes('\0') || text.length > 4_000_000) continue;
    rows.push(...dead(file, text, has, read));
  }
  // git ignores some folders only by their name with a slash, and a folder that is not there does not show that it is one
  const names = [...new Set(rows.filter((r) => r.why === 'no such path').map((r) => r.name))];
  const skip = ignored(names.flatMap((n) => [n, `${n}/`]));
  return rows.filter((r) => !skip.has(r.name) && !skip.has(`${r.name}/`));
}

function selfTest() {
  const seeded = {
    'docs/a.md': '# A\n\nRun `node tools/x.mjs`, then open [b](b.md#two-words). See tools/gone.mjs, `v2/crates/sim` and tools/<name>/x.\n[c](c.md) [b](b.md#three)\n',
    'docs/b.md': '# B\n\n## Two words\n\nmars/AGENTS.md; soul.game/w/mars/ is a world; `apps/web/dist/x.js`; `s#[/](a)#`.\n'
      + '\n```sh\ncd v2 && tools/arch.mjs\n```\n\ntools/arch.mjs; `soul: tools/kit.mjs`\n',
    'v2/tools/arch.mjs': '', 'tools/x.test.mjs': "read('docs/made-up.md'); // docs/gone.md\n",
    'tools/x.mjs': '// docs/b.md#two-words, docs/gone.md, docs/b.md#gone and soulsimulation/soul docs/commands.md\n',
    'v2/crates/sim/lib.rs': '// docs/v.md\n', 'v2/docs/v.md': '# V\n', 'apps/web/index.html': '',
  };
  const rows = check(Object.keys(seeded), (f) => seeded[f], (names) => new Set(names.filter((n) => n.includes('/dist/'))));
  const got = rows.map((r) => `${r.file}:${r.line} ${r.name}`).sort().join('\n');
  const want = ['docs/a.md:3 tools/gone.mjs', 'docs/a.md:4 b.md#three', 'docs/a.md:4 c.md', 'docs/b.md:11 tools/arch.mjs', 'docs/b.md:5 mars/AGENTS.md',
    'tools/x.mjs:1 docs/b.md#gone', 'tools/x.mjs:1 docs/gone.md', 'tools/x.test.mjs:1 docs/gone.md'].join('\n');
  if (got !== want) throw new Error(`no-dead-paths: the self-test found\n${got}\nnot\n${want}`);
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  help(import.meta.url);
  selfTest();
  const root = execFileSync('git', ['rev-parse', '--show-toplevel'], { encoding: 'utf8' }).trim();
  const files = execFileSync('git', ['ls-files', '-z'], { cwd: root, encoding: 'utf8', maxBuffer: 1 << 28 }).split('\0').filter(Boolean);
  const cache = new Map();
  const read = (f) => { if (!cache.has(f)) { let t = ''; try { t = readFileSync(resolve(root, f), 'utf8'); } catch { /* a link to a folder, or removed and not yet staged */ } cache.set(f, t); } return cache.get(f); };
  const ignored = (names) => new Set(names.length ? spawnSync('git', ['check-ignore', '--no-index', '--stdin'], { cwd: root, input: names.join('\n'), encoding: 'utf8' }).stdout.split('\n').filter(Boolean) : []);
  const under = process.argv.slice(2).map((p) => p.replace(/\/+$/, ''));
  const rows = check(files, read, ignored).filter((r) => !under.length || under.some((p) => r.file === p || r.file.startsWith(`${p}/`)));
  for (const r of rows) console.log(`${r.file}:${r.line}: ${r.name} (${r.why})`);
  console.log(`no-dead-paths: ${rows.length} dead name(s) in ${new Set(rows.map((r) => r.file)).size} file(s)`);
  process.exit(rows.length ? 1 : 0);
}
