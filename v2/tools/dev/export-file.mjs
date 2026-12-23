// What of a world's export file goes into a throwaway copy (`run.sh --copy <file>`, #9623). `readExport` reads the file
// once; `kept` is the whole rule. A public viewer of the copy could read all of it: what an export holds beside that,
// since it is made from its creator's own view, stays behind and is counted.
import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs';
import { basename, join } from 'node:path';

const FORMAT = 'souls-world/1', KINDS = join(import.meta.dirname, '../../../content/kinds'), EMPTY = join(import.meta.dirname, '../../../worlds/templates/empty/facts.json');
/** Far over any world there is (the largest holds some 20,000 things). */
const MOST = { bytes: 256 << 20, nodes: 200_000, deep: 32 };
const KIND = /^[a-z0-9][a-z0-9_-]{0,59}:[a-z0-9][a-z0-9_.-]{0,99}$/i, FULL = /^[^@]+(?:@[0-9a-f]{2,80})?$/;
/** The world node's fields a copy takes: its sky's palette and where new Souls arrive (`CARRIED` in import-eden's given.rs). */
const WORLD_FIELDS = ['89', '92'];
/** A thing's owner and its access mark (`who_may.rs`): a mark whose owner stays behind would shut the thing to everybody. */
const OWNER = '143', ACCESS = '144';
const plain = (kind) => kind.split('@')[0];
const isObject = (v) => v !== null && typeof v === 'object' && !Array.isArray(v);
const shown = (kind) => (typeof kind === 'string' && FULL.test(kind) && KIND.test(plain(kind)) ? plain(kind) : 'a thing of no readable kind');

/** The entries of this checkout's library. */
function library(dir = KINDS) {
  return readdirSync(dir, { recursive: true, withFileTypes: true }).filter((e) => e.isFile() && e.name.endsWith('.json')).map((e) => JSON.parse(readFileSync(join(e.parentPath, e.name), 'utf8')));
}
/** What an entry keeps to some: the numbers of its fields, its link types' names, and whether what is in it is. */
function keeps(entry) {
  const some = (a) => isObject(a) && a.rule !== 'everyone', own = isObject(entry.closed) && some(entry.closed.audience) ? entry.closed.fields ?? [] : null;
  const fields = Object.entries(entry.state ?? {}).filter(([name, f]) => some(f?.audience) || own?.includes(name)).map(([, f]) => String(f.n));
  return { fields: new Set(fields), links: new Set(Object.entries(entry.links ?? {}).filter(([, l]) => some(l?.audience)).map(([name]) => name)), inside: own !== null };
}

/** Throws, naming the kind and the part, what the rest of this file and the engine could not read. */
function checked(file) {
  if (file?.format !== FORMAT) throw new Error(`it is not a world's export (${FORMAT}), as its creator's \`god export\` writes it${typeof file?.format === 'string' ? `: it says ${file.format.slice(0, 40)}` : ''}`);
  const all = file.nodes, bad = (what) => { throw new Error(`${what} cannot be read: the file is cut off or was changed by hand`); };
  if (!Array.isArray(all) || all.some((n) => typeof n?.id !== 'string' || typeof n.kind !== 'string') || all.filter((n) => n.parent === null).length !== 1) bad('its nodes');
  if (all.length > MOST.nodes) throw new Error(`it holds ${all.length} things; a copy takes at most ${MOST.nodes}`);
  const value = (v, deep = 0) => deep < MOST.deep && (Number.isSafeInteger(v) || typeof v === 'string'
    || (Array.isArray(v) ? v.every((x) => value(x, deep + 1))
      : isObject(v) && Object.keys(v).length === 1 && (typeof v.id === 'string' || /^(?:[0-9a-f]{2})*$/.test(v.hex ?? 'x') || /^-?\d{1,20}$/.test(v.int ?? 'x')
        || (Array.isArray(v.map) && v.map.every((r) => Array.isArray(r) && r.length === 2 && Number.isSafeInteger(r[0]) && r[0] >= 0 && value(r[1], deep + 1))))));
  for (const n of all) {
    const of = shown(n.kind);
    if (of !== plain(n.kind)) bad('the kind of one of its things');
    if (n.parent !== null && typeof n.parent !== 'string') bad(`what a ${of} is in`);
    if (n.fields !== undefined && !isObject(n.fields)) bad(`the fields of a ${of}`);
    for (const [k, v] of Object.entries(n.fields ?? {})) if (!/^\d{1,9}$/.test(k) || !value(v)) bad(`field ${k.slice(0, 12)} of a ${of}`);
    if (n.links !== undefined && !(Array.isArray(n.links) && n.links.every((l) => typeof l?.id === 'string' && typeof l.type === 'string' && Array.isArray(l.ends) && l.ends.length === 2 && l.ends.every((e) => typeof e === 'string')))) bad(`the links of a ${of}`);
    if (n.pose !== undefined && !(isObject(n.pose) && Array.isArray(n.pose.at) && Array.isArray(n.pose.orientation) && isObject(n.pose.support))) bad(`where a ${of} stands`);
  }
  for (const k of ['names', 'words']) if (file[k] !== undefined && !isObject(file[k])) bad(`its ${k}`);
  return all;
}

/** The kind a creator made, as its node holds it. One that names another of theirs by its revision names it plainly here:
 *  each is made again, as an entry. */
function made(node) {
  let e;
  try { e = JSON.parse(Buffer.from(node.fields[2].hex, 'hex').toString('utf8').replace(/@1220[0-9a-f]{64}/g, '')); } catch { /* below */ }
  if (!isObject(e) || typeof e.kind !== 'string' || !KIND.test(plain(e.kind))) throw new Error('a kind its creator made cannot be read');
  return { ...e, kind: plain(e.kind) };
}

/** What of an export goes into the copy: `nodes` and `names` as the world's facts give them (`v2/tools/import-eden/src/
 *  given.rs`), `entries` the kinds its creator made, and `left`, how many of what stayed behind. Words a creator gave (a
 *  title, a calendar entry's) are named by their record in the file and by their hash in a world's facts, as its own
 *  names are. Throws in one sentence what is no export. */
export function kept(file, entries = library()) {
  const all = checked(file), left = { bodies: 0, running: 0, inside: 0, private: 0, fields: {}, kinds: [] };
  const known = new Map(entries.map((e) => [e.kind, keeps(e)])), own = new Map();
  const under = Map.groupBy(all, (n) => n.parent), gone = new Set(), of = new Map(all.map((n) => [n.id, n]));
  if (of.size !== all.length) throw new Error('two of its things have one id: the file was changed by hand');
  /** Leaves out what is under `from`, and `from` itself; how many. */
  const drop = (from, itself = true) => {
    let n = 0;
    for (const go = itself ? [from] : (under.get(from) ?? []).map((x) => x.id); go.length;) {
      const id = go.pop();
      if (gone.has(id)) continue;
      gone.add(id); n++;
      for (const x of under.get(id) ?? []) go.push(x.id);
    }
    return n;
  };
  for (const n of all) if (plain(n.kind) === 'souls:kind') {
    const e = made(n);
    drop(n.id);
    if (known.has(e.kind)) left.kinds.push(e.kind); else own.set(e.kind, e);   // the newest record of one comes last
  }
  for (const e of own.values()) known.set(e.kind, keeps(e));
  // Souls and what they held; then what they were doing together (a talk, an offer, a carry: whatever a body is a member
  // of, and their kinds by name), with what is in it.
  for (const n of all) for (const l of n.links ?? []) {
    if (plain(l.type) === 'souls:body-of') { left.bodies++; drop(n.id); }
    if (plain(l.type) === 'souls:member' && of.has(l.ends[1])) left.running += drop(l.ends[1]) ? 1 : 0;
  }
  for (const n of all) if (['souls:conversation', 'souls:give'].includes(plain(n.kind)) || plain(n.kind).endsWith('_activity')) left.running += drop(n.id) ? 1 : 0;
  for (const n of all) if (!gone.has(n.id) && known.get(plain(n.kind))?.inside) left.inside += drop(n.id, false);

  const nodes = all.filter((n) => !gone.has(n.id)), here = new Set(nodes.map((n) => n.id));
  const told = (n, l) => here.has(l.ends[0]) && here.has(l.ends[1]) && !l.ends.some((e) => known.get(plain(of.get(e).kind))?.links.has(plain(l.type).split(':')[1]));
  const links = new Map(nodes.map((n) => [n.id, (n.links ?? []).filter((l) => told(n, l))]));
  for (const some of links.values()) for (const l of some) here.add(l.id);
  const names = new Map(), said = new Map(Object.entries(file.names ?? {})), words = new Map(Object.entries(file.words ?? {}));
  const used = (v) => {
    if (Array.isArray(v)) return v.map(used);
    if (!isObject(v)) return v;
    if (v.hex !== undefined) { if (typeof said.get(v.hex) === 'string') names.set(v.hex, said.get(v.hex)); return v; }
    if (!v.map) return v;
    const text = v.map.length === 1 && v.map[0][0] === 21 ? words.get(v.map[0][1]?.id) : undefined;
    if (typeof text !== 'string') return { map: v.map.map(([k, x]) => [k, used(x)]) };
    const hex = createHash('sha256').update(text).digest('hex');
    names.set(hex, text);
    return { hex };
  };
  const inFile = (v) => (Array.isArray(v) ? v.every(inFile) : !isObject(v) || (v.id === undefined || here.has(v.id)) && (v.map ?? []).every(([, x]) => inFile(x)));
  const wordsHere = (v) => (isObject(v) && v.map?.length === 1 && v.map[0][0] === 21 && words.has(v.map[0][1]?.id));
  const fieldsOf = (n) => {
    const out = {}, kind = plain(n.kind), hidden = known.get(kind)?.fields;
    for (const [k, v] of Object.entries(n.fields ?? {})) {
      if (n.parent === null && !WORLD_FIELDS.includes(k)) continue;
      if (hidden?.has(k)) left.private++;
      else if (inFile(v) || wordsHere(v)) out[k] = used(v);
      else left.fields[`${kind} ${k}`] = (left.fields[`${kind} ${k}`] ?? 0) + 1;
    }
    if (!(OWNER in out) && n.fields?.[OWNER] !== undefined) delete out[ACCESS];
    return out;
  };
  const out = nodes.map((n) => ({ id: n.id, kind: n.kind, parent: n.parent, fields: fieldsOf(n), ...(n.pose ? { pose: n.pose } : {}), ...(links.get(n.id).length ? { links: links.get(n.id) } : {}) }));
  return { nodes: out, names: Object.fromEntries(names), entries: [...own.values()], left };
}

/** What stayed behind, in the words of the copy's `from` line. */
export function leftWords(count, left) {
  const some = [[left.bodies, 'Souls and what they held'], [left.running, 'things Souls were doing together'], [left.inside, 'things in closed containers'], [left.private, 'fields only some may read'],
    [left.kinds.length, `made kinds this checkout has too (${left.kinds.slice(0, 5).join(', ')})`]].filter(([n]) => n).map(([n, what]) => `${n} ${what}`);
  const outside = Object.entries(left.fields).map(([k, n]) => `${n} of ${k}`);
  if (outside.length) some.push(`fields that name something not in the file: ${outside.slice(0, 8).join(', ')}${outside.length > 8 ? ', ...' : ''}`);
  return `${count} things${some.length ? `; left out: ${some.join('; ')}` : ''}`;
}

/** Reads `from` once and writes into the copy's folder what it is seeded with: `facts.json`, an empty world's with the
 *  file's nodes, `kinds/`, the kinds its creator made, and `left`. → the copy's name: the world's when it is a plain one,
 *  else the file's. */
export function readExport(dir, from) {
  const said = (why) => new Error(`${basename(from)}: ${why}`);
  let file, world;
  try {
    if (statSync(from).size > MOST.bytes) throw said(`it is larger than the ${MOST.bytes >> 20} MB a copy takes`);
    file = JSON.parse(readFileSync(from, 'utf8'));
  } catch (e) { throw e instanceof SyntaxError ? said('it is not JSON: the file is cut off or is something else') : e instanceof RangeError ? said('it is nested too deep to be a world\'s export') : e.code ? said(e.code) : e; }
  try { world = kept(file); } catch (e) { throw said(e.message); }
  writeFileSync(join(dir, 'facts.json'), JSON.stringify({ ...JSON.parse(readFileSync(EMPTY, 'utf8')), nodes: world.nodes, names: world.names }));
  mkdirSync(join(dir, 'kinds'));
  world.entries.forEach((e, i) => writeFileSync(join(dir, 'kinds', `made-${i}.json`), JSON.stringify(e)));
  writeFileSync(join(dir, 'left'), `${leftWords(world.nodes.length, world.left)}\n`);
  const slug = (t) => t.toLowerCase().replace(/(\.souls)?\.json$/, '').replace(/[^a-z0-9]+/g, '-').replace(/-copy-[0-9a-f]{8}$/, '').replace(/^-+|-+$/g, '');
  const name = (/^[\p{L}\p{N}][\p{L}\p{N} _'-]{0,60}$/u.test(file.world ?? '') ? slug(file.world) : '') || slug(basename(from)) || 'world';
  return name.slice(0, 30).replace(/-+$/, '');
}
