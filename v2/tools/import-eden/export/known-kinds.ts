// The kinds a release knows and no library offers (#11113), `content/known-kinds.json`: those of the facts files given
// that no Soul Actions entry is of, one row each, by name:
// `[name, hash, slots, "page" | "file", versions]`.
//
//   node v2/tools/import-eden/export/known-kinds.ts [--check] <facts.json>...      (from the repository root)
//
// `--check` writes nothing and names what is wrong with the list, and each kind of the facts it lacks.
//
// The facts are what export.ts makes of the templates (`--template worlds/templates/<name>.json`), and the
// `facts.json` of a template that has one. A row the list has already stays as it is, whatever the facts say now, but
// for more slots or a look the page has since: the world's name of a kind is made of its row (`import_eden::known`).
// `page`: the page draws the kind by its name (`libraryDef`); `file`: only by the look the template's ground holds.
// `versions`: the versions the templates have it in, `2,1`; one a template's ground holds the look of has that look's
// own hash beside it, `1=<hash>`. A file's look of the kind that is none of these is not the release's.
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { basename } from 'node:path';
import { fileURLToPath } from 'node:url';
import { coreLibrary } from '../../../../packages/world-compiler/src/index.ts';
import { entriesIn } from './with.ts';

export type Row = [name: string, hash: string, slots: number, by: 'page' | 'file', versions: string];
type Facts = { kinds: { ref: string; hash: string; name: string; slots: number }[]; things: { ref: string; slots?: { n: number }[] }[]; ground?: { defs?: { ref: string; body: string }[] } | null };

/** A kind's name as the entries have it (import-eden's `kind_name`). */
export const kindName = (name: string): string => name.replace(/^core:/, 'eden:').replace(/^eden:eden_(?=.)/, 'eden:');
const version = (ref: string) => Number(ref.split('@').pop()) || 0;
/** The kind's own word in a def's ref (`core-mars-tea-table@2`, `eden-x@1`), as the client reads it off a thing. */
export const wordOf = (ref: string): string => ref.split('@')[0].toLowerCase().replace(/^(core|eden)-/, '').replace(/[^a-z0-9_]/g, '_');

/** The rows of `facts` that `has` (the entries' kinds) lacks, over those `kept`, by name. */
export function knownKinds(facts: Iterable<Facts>, has: ReadonlySet<string>, drawn: (kind: string) => boolean, kept: readonly Row[] = []): Row[] {
  const rows = new Map<string, Row>(kept.filter(([name]) => !has.has(name)).map((r) => [r[0], [...r]])), refs = new Map<string, string>();
  for (const f of facts) {
    const used = new Map<string, number>();
    for (const t of f.things) used.set(t.ref, Math.max(used.get(t.ref) ?? 0, ...(t.slots ?? []).map((s) => s.n)));
    const looks = new Map((f.ground?.defs ?? []).map((d) => [d.ref, JSON.parse(d.body).hash as string]));
    for (const k of f.kinds) {
      const name = kindName(k.name), slots = Math.max(k.slots, used.get(k.ref) ?? 0), was = rows.get(name);
      if (has.has(name)) continue;
      if (!drawn(name) && !was && !looks.has(k.ref)) throw new Error(`${name}: neither the page nor its template draws it`);
      if (wordOf(k.ref) !== name.split(':').pop()) throw new Error(`${name}: ${k.ref} is not its name`);
      const own = looks.get(k.ref), versions = new Set([...(was?.[4].split(',') ?? []), `${version(k.ref)}${own ? `=${own}` : ''}`]);
      const newer = !was || (refs.has(name) && version(k.ref) > version(refs.get(name)!));
      if (newer) refs.set(name, k.ref);
      rows.set(name, [name, newer ? k.hash : was![1], Math.max(slots, was?.[2] ?? 0), drawn(name) ? 'page' : 'file', [...versions].sort().join(',')]);
    }
  }
  return [...rows.values()].sort(([a], [b]) => (a < b ? -1 : 1));
}

/** The page's library draws a kind by its name, as `libraryDef` of the page's stream-scene.ts finds it. */
export function drawnByName(): (kind: string) => boolean {
  const names = new Set(coreLibrary().all().map((d) => d.name));
  return (kind) => { const n = kind.split(':').pop()!.replace(/_/g, '-'); return names.has(`core-${n}`) || names.has(n); };
}

const FORMAT = 'souls-known-kinds/1';
export const LIST = fileURLToPath(new URL('../../../../content/known-kinds.json', import.meta.url));
export const KINDS = fileURLToPath(new URL('../../../../content/kinds', import.meta.url));
export const listed = (): Row[] => (existsSync(LIST) ? JSON.parse(readFileSync(LIST, 'utf8')).kinds : []);

/** What is wrong with the list by itself: a kind out of order or twice, one the library has now, one the page is said to draw and doesn't. */
function faults(rows: readonly Row[], has: ReadonlySet<string>, drawn: (kind: string) => boolean): string[] {
  return rows.flatMap(([name, , , by], i) => [
    ...(i && rows[i - 1][0] >= name ? [`${name}: twice or out of order`] : []),
    ...(has.has(name) ? [`${name}: in the library now`] : []),
    ...(by === 'page' && !drawn(name) ? [`${name}: the page doesn't draw it`] : []),
  ]);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const args = process.argv.slice(2), check = args[0] === '--check', files = check ? args.slice(1) : args;
  if (!files.length) { console.error('usage: known-kinds.ts [--check] <facts.json>...'); process.exit(2); }
  const read = (f: string) => JSON.parse(readFileSync(f, 'utf8')) as Facts, has = new Set(entriesIn(KINDS).keys()), drawn = drawnByName(), was = listed();
  if (check) {
    const names = new Set(was.map(([name]) => name));
    const wrong = [...faults(was, has, drawn), ...files.flatMap((f) => knownKinds([read(f)], has, drawn).filter(([name]) => !names.has(name)).map(([name]) => `${basename(f)}: ${name} is neither in the library nor on the list`))];
    for (const w of wrong) console.log(w);
    process.exit(wrong.length ? 1 : 0);
  }
  const rows = knownKinds((function* () { for (const f of files) yield read(f); })(), has, drawn, was);
  writeFileSync(LIST, `{\n"format": "${FORMAT}",\n"kinds": [\n${rows.map((r) => JSON.stringify(r)).join(',\n')}\n]\n}\n`);
  console.log(`${rows.length} known kinds, ${rows.length - was.length} more than before; ${rows.filter((r) => r[3] === 'page').length} drawn by the page`);
}
