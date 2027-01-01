// What of a world's export file goes into a throwaway copy (`run.sh --copy <file>`, #9623). `readExport` reads the file
// once; `kept` is the whole rule. A public viewer of the copy could read all of it: what an export holds beside that,
// since it is made from its creator's own view, stays behind and is counted.
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, readdirSync, renameSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const FORMAT = 'souls-world/1', KINDS = join(import.meta.dirname, '../../../content/kinds'), EMPTY = join(import.meta.dirname, '../../../worlds/templates/empty/facts.json');
/** Far over any world there is: its things, and the 200 MB of models it may hold (`gatewayd`'s quota), as text. */
const MOST = { bytes: 400 << 20, nodes: 200_000, deep: 32, high: 64 };
const KIND = /^[a-z0-9][a-z0-9_-]{0,59}:[a-z0-9][a-z0-9_.-]{0,99}$/i, FULL = /^[^@]+(?:@[0-9a-f]{2,80})?$/;
/** The world node's fields a copy takes: its sky's palette and where new Souls arrive (`CARRIED` in import-eden's given.rs). */
const WORLD_FIELDS = ['89', '92'];
/** Where the world puts new Souls, on its root: `[x, z]` in mm (`replica::arrival::F_POINT`). The copy is seeded at it. */
const POINT = '93';
/** Kinds with no entry that are ground and house: what is in them is out in the open (`import_eden::GROUND`, `ROOM` ...). */
const PLACES = new Set(['eden:ground', 'eden:floor', 'eden:room', 'eden:window']);
/** The rule of its creator's the world's weather comes from, on its root (`replica::addons::F_ADDONS`): `{1: {1: ["rule:"
 *  and its name, hash]}, 2: since}`, the inner map empty once it has none. Its program is in no file. */
const RULES = '170';
/** Whose a thing is, by an id or a name, and whether only they may use it (`who_may.rs`): neither comes along. */
const OWNER = '143', ACCESS = '144';
/** Where a load first lay, before any crew took it up (`sim::activity::carry::F_ORIGIN`). */
const ORIGIN = '161';
/** A thing's title: the one text field whose words a world's facts name by their hash. */
const TITLE = '4';
/** A definition's fields (`replica::kinds::defined`): its full name, and its record's bytes. */
const NAME = 1, RECORD = 2;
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
  if (file?.format !== FORMAT) throw new Error(`it is not a world's export (${FORMAT}), as its creator's \`god export\` writes it${/^souls-[a-z-]{1,30}\/\d$/.test(file?.format) ? `: it says ${file.format}` : ''}`);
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
  if (file.models !== undefined && !(Array.isArray(file.models) && file.models.every((m) => /^1220[0-9a-f]{64}$/.test(m?.hash) && typeof m.base64 === 'string'))) bad('its models');
  return all;
}

/** The record of a kind a creator made, as its node holds it; null where the node holds the name alone, which the engine
 *  writes itself: a kind of the library that a release gave a running world, and what Souls do together by an entry
 *  (`<kind>_activity`). A copy has the one from its own library and makes the other anew. */
function made(node) {
  let e, text = '';
  const hex = node.fields?.[RECORD]?.hex;
  if (hex === '') return null;
  try { text = Buffer.from(hex, 'hex').toString('utf8'); e = JSON.parse(text); } catch { /* below */ }
  if (!isObject(e)) throw new Error('a kind its creator made cannot be read');
  if (typeof e.kind !== 'string' || !KIND.test(e.kind) || !String(node.fields[NAME]).startsWith(`${e.kind}@`) || !FULL.test(node.fields[NAME])) throw new Error('a kind its creator made has no name, or one that names no kind');
  if (text.includes('"__proto__"')) throw new Error('a kind its creator made holds a `__proto__`, which no kind has');
  return e;
}
/** The hash a world names an upload by (`replica::ids`, `souls/upload/1`: the label as one text item, then the bytes). */
const uploadHash = (bytes) => `1220${createHash('sha256').update(Buffer.from([0x60 + 14])).update('souls/upload/1').update(bytes).digest('hex')}`;

/** The name of the rule a root's field names, null when it names none or no name `worldd addon` takes. */
function ruleOf(v) {
  const at = (m, k) => (Array.isArray(m?.map) ? m.map.find((r) => r[0] === k)?.[1] : undefined), row = at(at(v, 1), 1);
  return /^rule:([a-z][a-z0-9_-]{0,39})$/.exec(Array.isArray(row) ? row[0] : '')?.[1] ?? null;
}

/** The pose a load's origin field holds, as a node's pose is written; null when it holds none. */
function laid(v) {
  const m = new Map(Array.isArray(v) && Array.isArray(v[0]?.map) ? v[0].map : []), s = new Map(Array.isArray(m.get(4)?.map) ? m.get(4).map : []);
  const [frame, slot] = Array.isArray(m.get(1)) ? m.get(1) : [], at = m.get(2), orientation = m.get(3);
  if (typeof frame?.id !== 'string' || at?.length !== 3 || orientation?.length !== 4 || !Number.isInteger(s.get(1))) return null;
  return { frame: frame.id, ...(slot === undefined ? {} : { slot }), at, orientation, support: { which: s.get(1), ...(s.has(2) ? { node: s.get(2)?.id } : {}), ...(s.has(3) ? { height: s.get(3) } : {}) } };
}

/** What of an export goes into the copy: `nodes` and `names` as the world's facts give them (`v2/crates/import-eden/src/
 *  given.rs`), the kinds its creator made among them, `models` the uploads those are drawn by (hash to bytes), `at` where
 *  Souls arrive (mm; null when it does not say), and `left`, how many of what stayed behind. Words a creator gave are named
 *  by their record in the file. In a world's facts a title goes by its hash (`hex`), as its own names do, and other words
 *  (a thing's other names, a calendar entry's) by `words`, their hash too: a reference there, so readers are told them
 *  (#11111). Throws in one sentence what is no export. */
export function kept(file, entries = library()) {
  const all = checked(file), left = { bodies: 0, running: 0, loads: [], laid: 0, closed: 0, private: 0, owners: 0, on: 0, fields: {}, kinds: [], unknown: [], shapeless: [], rule: null };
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
    if (!e || known.has(e.kind)) drop(n.id);
    else own.set(n.id, e);
    if (e && known.has(e.kind)) left.kinds.push(e.kind);
  }
  // Every revision of one that things may still be of: what any of them keeps to some is kept.
  for (const e of own.values()) {
    const k = keeps(e), was = known.get(e.kind);
    known.set(e.kind, was ? { fields: k.fields.union(was.fields), links: k.links.union(was.links), inside: k.inside || was.inside } : k);
  }
  // Souls and what they held. Then what they were doing together, whatever its kind: a body is a member of it, or its
  // kind is the activity of an entry. What a crew was carrying is laid back where it first lay, if that place is in the file
  // and, where it is a slot, free. On open ground nothing is asked: something may stand there by now.
  const doing = new Set(all.filter((n) => /_activity$/.test(plain(n.kind)) && known.has(plain(n.kind).slice(0, -9))).map((n) => n.id));
  for (const n of all) for (const l of n.links ?? []) {
    if (plain(l.type) === 'souls:body-of') { drop(n.id); left.bodies++; }
    if (plain(l.type) === 'souls:member' && of.has(l.ends[1])) doing.add(l.ends[1]);
  }
  left.bodies ||= Number.isSafeInteger(file.bodies) ? file.bodies : 0;   // the export names no body, only how many
  const loads = [...doing].flatMap((id) => under.get(id) ?? []);
  for (const id of doing) { under.delete(id); if (drop(id)) left.running++; }
  const slot = (p) => `${p.frame} ${p.slot}`, poses = new Map(), taken = new Set(all.filter((n) => n.pose?.slot !== undefined && !gone.has(n.id)).map((n) => slot({ frame: n.parent, slot: n.pose.slot })));
  const there = (id) => { let at = of.get(id), k = 0; for (; at && !gone.has(at.id) && at.parent !== null && k < MOST.high; k++) at = of.get(at.parent); return at?.parent === null; };
  for (const n of loads) if (!gone.has(n.id)) {
    const pose = laid(n.fields?.[ORIGIN]);
    if (pose && there(pose.frame) && there(pose.support.node ?? pose.frame) && !(pose.slot !== undefined && taken.has(slot(pose)))) {
      poses.set(n.id, pose); taken.add(slot(pose)); left.laid++;
      under.set(pose.frame, [...(under.get(pose.frame) ?? []), n]);
    } else { drop(n.id); left.loads.push(plain(n.kind)); }
  }
  for (const n of all) if (!gone.has(n.id) && known.get(plain(n.kind))?.inside && drop(n.id, false)) left.closed++;
  // What stands on a thing that stays behind goes with it. (A set gives what is added to it while it is read.)
  const on = Map.groupBy(all, (n) => (poses.get(n.id) ?? n.pose)?.support?.node);
  for (const id of gone) for (const n of on.get(id) ?? []) left.on += drop(n.id);

  const nodes = all.filter((n) => !gone.has(n.id)), here = new Set(nodes.map((n) => n.id));
  // Of a kind with no entry nobody can say whether it is closed: what is in it stays, and the kind is named.
  left.unknown = [...new Set(nodes.map((n) => plain(of.get(poses.get(n.id)?.frame ?? n.parent)?.kind ?? 'souls:')))].filter((k) => !k.startsWith('souls:') && !known.has(k) && !PLACES.has(k)).sort();
  const told = (n, l) => here.has(l.ends[0]) && here.has(l.ends[1]) && !l.ends.some((e) => known.get(plain(of.get(e).kind))?.links.has(plain(l.type).split(':')[1]));
  const links = new Map(nodes.map((n) => [n.id, (n.links ?? []).filter((l) => told(n, l))]));
  for (const some of links.values()) for (const l of some) here.add(l.id);
  const names = new Map(), said = new Map(Object.entries(file.names ?? {})), words = new Map(Object.entries(file.words ?? {}));
  // A title goes by the hash of its words, as every name of a world's facts; other words by a reference (`words`), as the
  // creator's own do, so whoever reads the thing is told them (#11111).
  const used = (v, title = false) => {
    if (Array.isArray(v)) return v.map((x) => used(x));
    if (!isObject(v)) return v;
    if (v.hex !== undefined) { if (typeof said.get(v.hex) === 'string') names.set(v.hex, said.get(v.hex)); return v; }
    if (!v.map) return v;
    const text = v.map.length === 1 && v.map[0][0] === 21 ? words.get(v.map[0][1]?.id) : undefined;
    if (typeof text !== 'string') return { map: v.map.map(([k, x]) => [k, used(x)]) };
    const hex = createHash('sha256').update(text).digest('hex');
    names.set(hex, text);
    return title ? { hex } : { words: hex };
  };
  const inFile = (v) => (Array.isArray(v) ? v.every(inFile) : !isObject(v) || (v.id === undefined || here.has(v.id)) && (v.map ?? []).every(([, x]) => inFile(x)));
  const wordsHere = (v) => (isObject(v) && v.map?.length === 1 && v.map[0][0] === 21 && words.has(v.map[0][1]?.id));
  const fieldsOf = (n) => {
    if (own.has(n.id)) return { [NAME]: n.fields[NAME], [RECORD]: n.fields[RECORD] };
    const out = {}, kind = plain(n.kind), hidden = known.get(kind)?.fields;
    for (const [k, v] of Object.entries(n.fields ?? {})) {
      if (n.parent === null && !WORLD_FIELDS.includes(k)) continue;
      if (k === OWNER || k === ACCESS) { if (k === OWNER && v !== 0) left.owners++; continue; }
      if (poses.has(n.id) && k === ORIGIN) continue;
      if (hidden?.has(k)) left.private++;
      else if (inFile(v) || wordsHere(v)) out[k] = used(v, k === TITLE);
      else left.fields[`${kind} ${k}`] = (left.fields[`${kind} ${k}`] ?? 0) + 1;
    }
    return out;
  };
  const out = nodes.map((n) => ({ id: n.id, kind: n.kind, parent: poses.get(n.id)?.frame ?? n.parent, fields: fieldsOf(n), ...(n.pose ? { pose: poses.get(n.id) ?? n.pose } : {}), ...(links.get(n.id).length ? { links: links.get(n.id) } : {}) }));
  const root = all.find((n) => n.parent === null).fields, at = root?.[POINT];
  left.rule = ruleOf(root?.[RULES]);
  // The models its creator's kinds are drawn by, each the bytes its hash names; of a file from a client that wrote none,
  // the kinds that come without their shape.
  const brought = new Map((file.models ?? []).map((m) => [m.hash, m.base64])), models = new Map();
  for (const e of own.values()) {
    const hash = /^upload:(1220[0-9a-f]{64})$/.exec(e.looks?.model)?.[1];
    if (!hash || models.has(hash)) continue;
    if (!brought.has(hash)) { left.shapeless.push(e.kind); continue; }
    models.set(hash, Buffer.from(brought.get(hash), 'base64'));
    if (uploadHash(models.get(hash)) !== hash) throw new Error(`the model of ${e.kind} is not the one its kind names: the file was changed by hand`);
  }
  return { nodes: out, names: Object.fromEntries(names), own: own.size, models, left, at: Array.isArray(at) && at.length === 2 && at.every(Number.isSafeInteger) ? at : null };
}

/** What stayed behind, in the words of the copy's `from` line. */
export function leftWords({ nodes, own, models, left }) {
  const some = (all) => { const of = [...new Set(all)]; return ` (${of.slice(0, 5).join(', ')}${of.length > 5 ? ', ...' : ''})`; };
  const n = (k, what, rest = '') => (k ? [`${k} ${what}${k === 1 ? '' : 's'}${rest}`] : []), fields = Object.entries(left.fields).map(([k, m]) => `${m} of ${k}`);
  const out = [...n(left.bodies, 'Soul', ' and what they held'), ...n(left.running, 'thing', ' under way between Souls'), ...n(left.loads.length, 'load', ` of theirs${some(left.loads)}`),
    ...n(left.closed, 'closed thing').map((t) => `the contents of ${t}`), ...n(left.private, 'kept field'), ...n(left.owners, 'owner', ', and with them what is private'), ...n(left.on, 'thing', ' that stood on one of these'),
    ...n(left.kinds.length, 'made kind', ` this checkout has too${some(left.kinds)}`), ...(fields.length ? [`fields that name something not in the file${some(fields)}`] : [])];
  return [n(nodes.length - own, 'thing')[0], ...n(own, 'kind', ' its creator made'), ...n(models.size, 'model', ' of theirs'), ...n(left.laid, 'load', ' laid back where it first lay')].join(', ') + (out.length ? `; left out: ${out.join(', ')}` : '')
    + (left.shapeless.length ? `; drawn without its model, which the file lacks (an older client wrote it):${some(left.shapeless).replace(/[()]/g, '')}` : '')
    + (left.unknown.length ? `; came along, closed or not, for want of an entry here: what is in${some(left.unknown).replace(/[()]/g, '')}` : '')
    + (left.rule ? `; that world's weather comes from a rule of its creator's, ${left.rule}, which no file brings: \`worldd addon --dir <this copy's folder>/world --weather ${left.rule}.wasm\` adds it, with the file from whoever made that world` : '');
}

/** Reads `from` once and writes into the copy's folder what it is seeded with: `facts.json`, an empty world's with the
 *  file's nodes, `uploads/`, its creator's models, `at`, where Souls arrive (`<x>,<z>` in metres), and `left`. A refusal names a kind or a field: no value, no id and
 *  no path, since it may be pasted into an issue. */
export function readExport(dir, from) {
  let text, file;
  try {
    if (statSync(from).size > MOST.bytes) throw new Error(`it is larger than the ${MOST.bytes >> 20} MB a copy takes`);
    text = readFileSync(from, 'utf8');
  } catch (e) { throw e.code ? new Error(`it cannot be opened (${e.code})`) : e; }
  try { file = JSON.parse(text); } catch (e) { throw new Error(e instanceof RangeError ? 'it is nested too deep to be a world\'s export' : 'it is not JSON: the file is cut off or is something else'); }
  const world = kept(file);
  writeFileSync(join(dir, 'facts.json'), JSON.stringify({ ...JSON.parse(readFileSync(EMPTY, 'utf8')), nodes: world.nodes, names: world.names }));
  mkdirSync(join(dir, 'uploads'), { recursive: true });
  for (const [hash, bytes] of world.models) writeFileSync(join(dir, 'uploads', hash), bytes);
  writeFileSync(join(dir, 'at'), (world.at ?? [0, 0]).map((mm) => (mm + Math.sign(mm) / 2) / 1000).join());   // `seed` cuts it to whole mm
  writeFileSync(join(dir, 'left'), `${leftWords(world)}\n`);
}

/** Puts the models `readExport` wrote into the world's folder of uploads, each checked first as the world checks one its
 *  creator sends (`assets-check`, in a process of its own): what a file holds may be made by anybody. */
export function takeModels(dir, check) {
  const from = join(dir, 'uploads'), to = join(dir, 'world/uploads');
  mkdirSync(to, { recursive: true });
  for (const hash of readdirSync(from)) {
    const bytes = readFileSync(join(from, hash)), r = spawnSync(check, ['whole'], { input: bytes, maxBuffer: 64 << 20, timeout: 60_000 });
    const end = r.stdout?.indexOf('\n') ?? -1, said = end < 0 ? {} : JSON.parse(r.stdout.subarray(0, end));
    if (r.status !== 0 || !said.ok) throw new Error(`this engine does not take a model of the file: ${said.code ?? 'upload.check-limit'}`);
    if (uploadHash(r.stdout.subarray(end + 1)) !== hash) throw new Error('a model of the file is not as a world keeps one: the file was changed by hand');
    renameSync(join(from, hash), join(to, hash));
  }
  rmSync(from, { recursive: true });
}
