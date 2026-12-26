// CATRUN (CATALOG-PROGRAM P0, engine fix i): the core kit as ONE process-wide, read-only, content-addressed library.
// Before, GodMode defined all of CORE_KIT into every world's own store at genesis and committed the missing ones on
// every load (~766 defs, 1.6 MB per world). Now a world stores only the defs it uses: WorldModel resolves the rest
// here and adopts a def (pinned by hash) the first time something is placed from it. Old worlds keep every def they
// already store, and their stored hashes always win over the library's.
import type { DefInput, StoredDef } from './schemas.ts';
import { hashOf } from './hash.ts';
import { WorldModel, type DefLibrary } from './model.ts';
import { makeCoreLibrary } from './core-library.ts';

/** Build a library from def/1 inputs exactly as a world would have stored them (by 'core', born 0). */
export function buildLibrary(id: string, inputs: DefInput[]): DefLibrary {
  const scratch = new WorldModel({ constants: { ground: 'land', extent: 1000 }, seed: `library:${id}` });
  for (const d of inputs) scratch.defineDef(d, 'core', 0);
  return libraryOf(id, scratch.defs);
}
/** `byKey`: name@v, core/<x>@v, sha:<hash>. */
function libraryOf(id: string, byKey: ReadonlyMap<string, StoredDef>, made?: string): DefLibrary {
  const all = Object.freeze([...new Set(byKey.values())].sort((a, b) => (a.ref < b.ref ? -1 : a.ref > b.ref ? 1 : 0)));
  const version = made ?? hashOf(all.map((d) => d.hash)).slice(0, 16);
  return Object.freeze({ id, version, get: (key: string) => byKey.get(key), all: () => all });
}

type Plain = Record<string, unknown>;
const plain = (v: unknown): v is Plain => !!v && typeof v === 'object' && !Array.isArray(v);
/** `now` with what `more` says beside or instead of it, all the way down; a list is changed place by place. What it returns is new. */
function withMore(now: unknown, more: unknown): unknown {
  if (Array.isArray(now) && (more === undefined || plain(more))) return now.map((v, i) => withMore(v, more?.[i]));
  if (plain(now) && (more === undefined || plain(more))) { const out: Plain = {}; for (const [k, v] of said(now)) out[k] = withMore(v, more?.[k]); for (const k in more) if (!(k in out)) out[k] = structuredClone(more[k]); return out; }
  return more === undefined ? now : structuredClone(more);
}
/** The least `more` that makes `then` of `now`; undefined: nothing. */
function moreFor(now: unknown, then: unknown): unknown {
  if (same(now, then)) return undefined;
  if (!(plain(now) && plain(then) || Array.isArray(now) && Array.isArray(then) && now.length === then.length)) return then;
  return Object.fromEntries(Object.entries(then).map(([k, v]) => [k, moreFor((now as Plain)[k], v)]).filter(([, v]) => v !== undefined));
}
/** #11010: what checking and hashing gave for a kit, to be shipped with it. `common`: what a stored def has where its input says nothing.
 *  `added`: by input, its hash and whatever else came out otherwise (`withMore`). */
export type FinishedLibrary = { id: string; version: string; common: Partial<StoredDef>; added: Plain[] };
const said = (d: object) => Object.entries(d).filter(([, v]) => v !== undefined);
/** Alike but for the order of their fields, which nothing reads. */
const inOrder = (v: unknown): unknown => Array.isArray(v) ? v.map(inOrder) : v && typeof v === 'object' ? Object.fromEntries(said(v).sort(([a], [b]) => a < b ? -1 : 1).map(([k, x]) => [k, inOrder(x)])) : v, same = (a: unknown, b: unknown) => JSON.stringify(inOrder(a)) === JSON.stringify(inOrder(b));
/** Builds a library from `inputs` and writes down what `finishedLibrary` needs to skip that. Throws where a def breaks its schema, or where
 *  the way back would not give the same. */
export function finishLibrary(id: string, inputs: DefInput[]): FinishedLibrary {
  const lib = buildLibrary(id, inputs), stored = inputs.map((d) => lib.all().find((s) => s.name === d.name && s.version === d.version)!), common: Record<string, unknown> = {};
  // what the check fills in, where all that lack a field get the same
  const filled = new Map<string, Set<string>>();
  stored.forEach((d, i) => { const input = new Map(said(inputs[i])); for (const [k, v] of said(d)) if (!input.has(k)) { const all = filled.get(k) ?? new Set(); filled.set(k, all.add(JSON.stringify(v))); } });
  for (const [k, all] of filled) if (all.size === 1 && stored.every((d) => d[k as keyof StoredDef] !== undefined)) common[k] = JSON.parse([...all][0]);
  const added = stored.map(({ ref: _named, ...d }, i) => moreFor({ ...common, ...Object.fromEntries(said(inputs[i])) }, d) as Plain);
  const finished = JSON.parse(JSON.stringify({ id, version: lib.version, common, added })) as FinishedLibrary, back = finishedLibrary(finished, inputs);
  lib.all().forEach((d, i) => { if (!same(d, back.all()[i]) || back.get(d.ref)?.hash !== lib.get(d.ref)?.hash) throw new Error(`the finished library has another ${d.ref}`); });
  return finished;
}
/** The library again, without checking or hashing anything: only for our own kit and what `finishLibrary` made of these very inputs, never
 *  for a world's defs. */
export function finishedLibrary({ id, version, common, added }: FinishedLibrary, inputs: readonly DefInput[]): DefLibrary {
  if (inputs.length !== added.length) throw new Error('a finished library of another kit');
  const byKey = new Map<string, StoredDef>();
  inputs.forEach((input, i) => {
    const def = withMore({ ...common, ...Object.fromEntries(said(input)) }, added[i]) as StoredDef; def.ref = `${def.name}@${def.version}`;
    byKey.set('sha:' + def.hash, def); byKey.set(def.ref, def); if (def.ref.startsWith('core-')) byKey.set('core/' + def.ref.slice(5), def);
  });
  return libraryOf(id, byKey, version);
}

let core: DefLibrary | null = null;
/** The shared core library for this process (made on first use: ~0.1 s, in a built page a few ms). */
export function coreLibrary(): DefLibrary { return (core ??= makeCoreLibrary()); }
/** A ref string for logs and the god snapshot: which library a world resolves through. */
export const libraryRef = (l: DefLibrary) => `${l.id}@${l.version}`;
/** Every def a world stores itself that the library also has under the same ref but another hash (a pinned older rev). */
export function pinnedOlder(model: WorldModel, lib: DefLibrary): StoredDef[] {
  return [...new Set(model.defs.values())].filter((d) => { const l = lib.get(d.ref); return !!l && l.hash !== d.hash; });
}
