// camera-reel/replay/code.mjs: which code a director ran with, so that a contest can't take one director for another: the commit of its
// checkout, its query, and the sum of the very files the box loads from there. Stored lists are used again only where all of it is the same.
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, readFileSync, readdirSync, realpathSync, statSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';

const sha = (x) => createHash('sha256').update(x).digest('hex').slice(0, 12), ENDS = ['', '.ts', '.tsx', '.mjs', '.js', '/index.ts'];
const isFile = (f) => existsSync(f) && statSync(f).isFile(), HERE = 'tools/film/camera-reel/replay';

/** What counts, as against what films: two contests counted by different sums can't be compared. */
export const COUNTS = ['score.mjs', 'truth.mjs', 'contest.mjs'];
/** The sum of all that box.mjs and recording.mjs of a checkout (or other files of this folder) import, one from another, with the repository's packages where the import really finds them. */
export function codeOf(dir, from = ['box.mjs', 'recording.mjs']) {
  const root = resolve(dir), seen = new Map(), add = (f) => { if (!seen.has(f)) { const text = readFileSync(f, 'utf8'); seen.set(f, text); if (/\.(ts|tsx|mjs|js)$/.test(f)) follow(f, text); } };
  const package_ = (f, name) => { for (let d = dirname(f); d !== dirname(d); d = dirname(d)) { const p = join(d, 'node_modules', name); if (existsSync(p)) return realpathSync(p); } return null; };
  const follow = (f, text) => {
    for (const m of text.matchAll(/(?:\bfrom\s*|\bimport\s*\(\s*|\bimport\s+)(['"])([^'"\n]+)\1/g)) {
      const spec = m[2].replace(/\?.*$/, '');
      if (spec.startsWith('.')) { const at = ENDS.map((e) => resolve(dirname(f), spec) + e).find(isFile); if (at) add(at); }
      else if (spec.startsWith('@souls/')) { const p = package_(f, spec.split('/').slice(0, 2).join('/')); if (p) for (const x of readdirSync(join(p, 'src'), { recursive: true }).sort()) { const at = join(p, 'src', String(x)); if (isFile(at) && /\.(ts|mjs|js|json)$/.test(at)) add(at); } }
    }
  };
  for (const f of from) add(join(root, HERE, f));
  // (a file is known by its place in the repository, wherever the checkout is: an unpacked copy borrows its packages from another one, whose root is where its workspace file lies)
  const rootOf = (f) => { if (!relative(root, f).startsWith('..')) return root; for (let d = dirname(f); d !== dirname(d); d = dirname(d)) if (existsSync(join(d, 'pnpm-workspace.yaml'))) return d; throw new Error(`${f} lies in no checkout`); }, place = (f) => relative(rootOf(f), f);
  // (a file loaded from the checkout and from the one its packages are borrowed from is one file, as long as both say the same)
  const at = new Map(); for (const [f, text] of seen) { const p = place(f), was = at.get(p); if (was !== undefined && was !== text) throw new Error(`${p} is there twice with two texts, in ${root} and in the checkout its packages are borrowed from: nobody knows which one a viewing ran with`); at.set(p, text); }
  return { files: at.size, sum: sha([...at].map(([p, text]) => `${p} ${sha(text)}`).sort().join('\n')) };
}

/** The commit of a checkout; of an unpacked archive, what its file COMMIT says. Null where nobody says. */
export function commitOf(dir) {
  if (existsSync(join(dir, '.git'))) { const git = (...a) => execFileSync('git', ['-C', dir, ...a], { encoding: 'utf8' }).trim(); return git('rev-parse', 'HEAD').slice(0, 12) + (git('status', '--porcelain', '--', 'apps/web/src', 'packages', HERE) ? ' with changes' : ''); }
  return existsSync(join(dir, 'COMMIT')) ? readFileSync(join(dir, 'COMMIT'), 'utf8').trim().slice(0, 12) || null : null;
}

/** What a director ran with. `rec`: its recording's file. */
export const ranWith = ({ code, rec, search }) => { const commit = commitOf(code), c = codeOf(code); if (!commit) throw new Error(`which commit is ${code}? Write it into its file COMMIT`); return { commit, query: search, code: c.sum, rec: sha(readFileSync(rec)) }; };

/** The directors of a contest from `--directors` and `--code`, or an error: a name nobody knows, or one that is there twice. `known`: this checkout's own. */
export function directorsOf(names, codes, { here, rec, known }) {
  const all = new Map(), add = (d, x) => { if (all.has(d)) throw new Error(`the director ${d} is named twice`); if (!d || d.startsWith('random')) throw new Error(`a director can't be called "${d}"`); all.set(d, x); };
  for (const d of names) { if (!Object.hasOwn(known, d)) throw new Error(`no director is called ${d}: ${Object.keys(known).join(', ')}, or --code ${d}=<checkout>?<query>`); add(d, { code: here, rec, search: known[d] }); }
  for (const s of codes) { if (Object.hasOwn(known, s.split('=')[0])) throw new Error(`${s.split('=')[0]} is this checkout's own: give the one from another checkout another name`); const i = s.indexOf('='), [where, query = ''] = s.slice(i + 1).split('?'), [dir, r] = where.split(':'); if (i < 1 || !dir) throw new Error(`--code ${s}: <name>=<checkout>[:<its recording>][?<query>]`); add(s.slice(0, i), { code: resolve(dir), rec: r ? resolve(r) : rec, search: query }); }
  return all;
}

/** A viewing is the same if everything it was given is, the code and the recording too. A list that doesn't say what it ran with is never the same. */
export const sameKey = (o, ran) => ran ? JSON.stringify([ran.code, o.search ?? ran.query, ran.rec, o.what, o.seed, o.fps, o.openS ?? 0, o.seconds, o.mine ?? []]) : null;

/** The directors whose code or recording is not what it was when they began (`ran`): somebody has changed a file meanwhile, so nobody knows what their lists come from. */
export const changedSince = (ran, directors) => Object.keys(ran).filter((d) => { const x = directors.get(d); return codeOf(x.code).sum !== ran[d].code || sha(readFileSync(x.rec)) !== ran[d].rec; });

/** The directors that film as if they were not switched on: like `today` here, or like their own checkout without the query, in every viewing both have, the
 *  openings with one's own Souls too. `jobs`: a contest's viewings, `{ d, what, options, shots }`; `bare`: one without the query, `as` the kind it stands beside. */
export function notSwitchedOn(jobs) {
  const of = (l) => new Map(l.map((j) => [JSON.stringify([j.as ?? j.what, j.options.seed, j.options.fps, j.options.openS ?? 0, j.options.mine ?? []]), JSON.stringify(j.shots)])), held = jobs.filter((j) => j.what !== 'camera'), today = of(held.filter((j) => j.d === 'today' && j.what !== 'bare'));
  const like = (own, other) => { const both = [...own.keys()].filter((k) => other.has(k)); return both.length > 0 && both.every((k) => own.get(k) === other.get(k)); };
  return [...new Set(jobs.map((j) => j.d))].filter((d) => { if (d === 'today') return false; const own = of(held.filter((j) => j.d === d && j.what !== 'bare')); return like(own, today) || like(own, of(held.filter((j) => j.d === d && j.what === 'bare'))); });
}
