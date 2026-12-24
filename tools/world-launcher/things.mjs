// #10216: what stands in a world, for anyone's agent to take. A world's page already gives every viewer its things and
// their model files; this says so in plain JSON (`/w/<world>/things.json`), and gives everything standing in a named
// place as one GLB (`/w/<world>/things/<name>.glb`, glb-join.mjs). Read from the world's public stream alone.
//
// No kind and no world is named here: a place is taken by its outline, a model by what its kind's entry says. Only a
// creator's uploads have a file to give; everything else is listed with why it has none, and never dropped silently.
//
// The asks come from anyone, so the work they cause is bounded: a world has one read at a time, shared and kept
// `keepMs`; one place is joined once and kept by what it is made of; at most `mostJobs` run at once, each on a worker
// thread with a time limit, and an ask past that is told to come back.
import { Worker } from 'node:worker_threads';

const hex = (u) => Buffer.from(u).toString('hex');
const idKey = (id) => (Array.isArray(id) && id.length === 2 && id[0] instanceof Uint8Array ? `${hex(id[0])}.${String(id[1])}` : null);
/** A word's reference in a record (`{21: id}`, or the words' SHA-256) as its key in a words file, or null. */
const refKey = (v) => (v instanceof Map ? idKey(v.get(21)) : v instanceof Uint8Array && v.length === 32 ? hex(v) : null);
const plain = (kind) => kind.split('@')[0];
const spoken = (kind) => plain(kind).split(':').pop().replace(/_/g, ' ');
export const slugOf = (name) => String(name).normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '').slice(0, 80);
const UPLOAD = /^upload:(1220[0-9a-f]{64})$/;

/** The words `wants` name, from the words files, newest back and no further than needed. */
function wordsOf(wants, files, cbor) {
  const out = new Map(); let last = null;
  for (let i = files.length - 1; i >= 0 && out.size < wants.size; i--) {
    if (last && Buffer.compare(last, files[i]) === 0) continue;
    let rows; try { rows = cbor(last = files[i]); } catch { continue; }
    for (const r of Array.isArray(rows) ? rows : []) {
      const k = Array.isArray(r) ? idKey(r[0]) ?? (r[0] instanceof Uint8Array ? hex(r[0]) : null) : null;
      if (k && wants.has(k) && !out.has(k) && r[1] instanceof Uint8Array) out.set(k, Buffer.from(r[1]).toString('utf8'));
    }
  }
  return out;
}

const Q = 2 ** 30;
const mul = ([a, b, c, d], [w, x, y, z]) => [a * w - b * x - c * y - d * z, a * x + b * w + c * z - d * y, a * y - b * z + c * w + d * x, a * z + b * y - c * x + d * w];
const turn = (q, v) => { const r = mul(mul(q, [0, ...v]), [q[0], -q[1], -q[2], -q[3]]); return [r[1], r[2], r[3]]; };

/** Whether `[x, z]` is inside an outline of `[x, z]` points. */
export function inside([x, z], line) {
  let is = false;
  for (let i = 0, j = line.length - 1; i < line.length; j = i++) {
    const [xi, zi] = line[i], [xj, zj] = line[j];
    if ((zi > z) !== (zj > z) && x < ((xj - xi) * (z - zi)) / (zj - zi) + xi) is = !is;
  }
  return is;
}

/** Whether two outlines share ground. */
function overlaps(a, b) {
  if (a.some((p) => inside(p, b)) || b.some((p) => inside(p, a))) return true;
  const side = (p, q, r) => Math.sign((q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]));
  return a.some((p, i) => { const q = a[(i + 1) % a.length]; return b.some((r, j) => { const t = b[(j + 1) % b.length]; return side(p, q, r) * side(p, q, t) < 0 && side(r, t, p) * side(r, t, q) < 0; }); });
}

/** What a maker's own words say of a model's licence (`Licence: …`, to the sentence's end), or null. */
export const licenceIn = (text) => /\blicen[cs]e:\s*(.+?)(?:\.(?=\s|$)|$)/i.exec(String(text ?? ''))?.[1].trim() ?? null;
const RESERVED = /\bprivate\b|\bnot for redistribution\b|\ball rights reserved\b|\bno re-?use\b/i;

/**
 * The things of a world's public state (`records`, a replica's snapshot) with their words (`said`): `{ kinds, places }`.
 * A kind has its model's upload hash or `why` it has none (`no-model-file`, `licence`), and where each of it stands in
 * the world, metres and a glTF turn; a place has its outline and which things stand in it, by kind and number.
 */
export function thingsOf({ records, said }, cbor) {
  const nodes = new Map(), entries = new Map(), wants = new Set();
  const want = (v) => { const k = refKey(v); if (k) wants.add(k); return k; };
  const rows = [];
  for (const r of records) {
    const id = idKey(r.get(1)), kind = r.get(2), fields = r.get(6), pose = r.get(7);
    if (!id || typeof kind !== 'string') continue;
    const f = fields instanceof Map ? fields : new Map(), p = pose instanceof Map ? pose : new Map();
    nodes.set(id, { up: idKey(r.get(3)), slotted: r.has(4), pos: p.get(2) ?? [0, 0, 0], rot: p.get(3) ?? [Q, 0, 0, 0] });
    if (plain(kind) === 'souls:kind') {
      if (typeof f.get(1) === 'string' && f.get(2) instanceof Uint8Array) try { entries.set(f.get(1), JSON.parse(Buffer.from(f.get(2)).toString('utf8'))); } catch { /* not a kind's entry */ }
    } else rows.push({ id, kind, line: f.get(11), walked: f.has(14) || f.has(21), area: f.get(20) === 'eden:area', title: want(f.get(4)), others: want(f.get(101)), about: want(f.get(106)) });
  }
  const words = wordsOf(wants, said, cbor);
  const frames = new Map();
  const frame = (id, depth = 0) => {
    if (id === null) return { p: [0, 0, 0], q: [1, 0, 0, 0] };
    if (frames.has(id)) return frames.get(id);
    const n = nodes.get(id), up = n && depth <= 32 && !n.slotted ? frame(n.up, depth + 1) : null;
    // a thing in a slot stands where its holder's shape puts it, which is not read here
    const at = up && { p: turn(up.q, n.pos).map((v, i) => v + up.p[i]), q: mul(up.q, n.rot.map((v) => v / Q)) };
    frames.set(id, at);
    return at;
  };
  const kinds = new Map(), stands = [], places = [];
  for (const r of rows) {
    if (r.area && Array.isArray(r.line) && r.line.length >= 3) {
      const name = words.get(r.title)?.trim(), others = (words.get(r.others) ?? '').split('\n').map((s) => s.trim()).filter(Boolean), about = words.get(r.about)?.trim() || null;
      // an import's internal name ("trees-old-n3-n10") names no place to a person
      if (name && (others.length || about || !/^[a-z0-9]+(-[a-z0-9]+)+$/.test(name))) {
        const f = frame(r.id);
        if (f) places.push({ name, others, about, outline: r.line.map(([x, z]) => { const v = turn(f.q, [x * 1000, 0, z * 1000]); return [round((v[0] + f.p[0]) / 1e6), round((v[2] + f.p[2]) / 1e6)]; }) });
        continue;
      }
    }
    if (r.kind.startsWith('souls:') || r.line || r.walked) continue;   // the world's own records and Souls' bodies; ground, water and roads; the surfaces walked on (floors and their stairs), which draw nothing of their own
    let k = kinds.get(r.kind);
    if (!k) {
      const e = entries.get(r.kind), text = e?.text ?? {}, card = typeof text[e?.card?.text] === 'string' ? text[e.card.text] : null;
      const licence = licenceIn(card), model = UPLOAD.exec(String(e?.looks?.model ?? ''))?.[1] ?? null;
      const why = !model ? 'no-model-file' : licence && RESERVED.test(licence) ? 'licence' : null;
      kinds.set(r.kind, k = { kind: r.kind, name: typeof text[e?.card?.name] === 'string' ? text[e.card.name] : spoken(r.kind), about: card, licence, model: why ? null : model, why, count: 0, at: [], box: Array.isArray(e?.geometry?.bounds_mm) ? e.geometry.bounds_mm : null });
    }
    k.count++;
    const f = frame(r.id);
    if (!f) { k.unplaced = (k.unplaced ?? 0) + 1; continue; }
    const p = f.p.map((v) => round(v / 1e6)), t = [f.q[1], f.q[2], f.q[3], f.q[0]].map((v) => Math.round(v * 1e6) / 1e6);
    k.at.push([p, t]);
    const [w, , d] = (k.box ?? [0, 0, 0]).map((v) => (Number.isFinite(v) ? v / 2000 : 0));
    stands.push({ kind: k, n: k.at.length - 1, p, foot: [[-w, -d], [w, -d], [w, d], [-w, d]].map(([x, z]) => { const v = turn(f.q, [x, 0, z]); return [p[0] + v[0], p[2] + v[2]]; }) });
  }
  // a thing is in every place its middle is in; one in none is in those its footprint reaches into (an awning on a wall)
  for (const place of places) place.things = new Map();
  for (const s of stands) {
    const at = places.filter((p) => inside([s.p[0], s.p[2]], p.outline));
    for (const p of at.length ? at : places.filter((x) => overlaps(s.foot, x.outline))) p.things.set(s.kind.kind, [...(p.things.get(s.kind.kind) ?? []), s.n]);
  }
  return { kinds: [...kinds.values()], places };
}
const round = (v) => Math.round(v * 1e4) / 1e4;

/** Each place and kind by the name its address uses: places first, each once (`chiba`, then `chiba-2`). */
export function addresses({ kinds, places }) {
  const by = new Map(), take = (v, name) => { const s = slugOf(name) || 'thing'; let k = s; for (let i = 2; by.has(k); i++) k = `${s}-${i}`; by.set(k, v); return k; };
  const has = (p) => [...p.things.keys()].some((k) => kinds.find((x) => x.kind === k)?.model);
  const names = new Map();
  for (const p of places) if (has(p)) names.set(p, take({ place: p }, p.name));
  for (const k of kinds) if (k.model) names.set(k, take({ kind: k }, k.name));
  // a place answers to its other names too, where nothing else has them
  for (const p of names.keys()) for (const o of p.others ?? []) { const s = slugOf(o); if (s && !by.has(s)) by.set(s, { place: p }); }
  return { by, names };
}

/** What stands in `place` for its GLB: `models` (`{hash, name, kind, licence, at}`), and `left` out, each with why. */
export function partsOf({ kinds }, place) {
  const models = [], left = [];
  for (const [ref, ns] of place.things) {
    const k = kinds.find((x) => x.kind === ref);
    if (k.model) models.push({ hash: k.model, name: k.name, kind: k.kind, licence: k.licence, at: ns.map((n) => k.at[n]) });
    else left.push({ name: k.name, count: ns.length, why: k.why });
  }
  return { models, left };
}

const RIGHTS = 'Being able to download a model is not a licence to reuse it. `licence` is what its maker wrote; null means not stated: ask the world\'s god before you publish or sell it.';
/** `/w/<world>/things.json`. `url` is the world's address, ending in `/`. */
export function thingsJson(things, { name, url, readAt }) {
  const { names } = addresses(things), upload = (h) => `${url}v2/uploads/${h}`;
  return {
    contract: 'things/1', world: name, url, readAt,
    how: 'GET a `glb` address: no sign-in, no key. A place\'s GLB is everything in it that has a model file, joined into one. Metres, Y up; `at` is where each stands in the world, as [position [x, y, z], turn [x, y, z, w]]. A place\'s GLB has its own middle at 0, 0, 0: its first node\'s `extras.worldOrigin` is where that stands in the world.',
    left: '`no-model-file`: seen in the world, drawn there from simple shapes or from the built-in library, so there is no file of it to take. `licence`: its maker keeps it to this world.',
    rights: RIGHTS,
    places: things.places.map((p) => {
      const { models, left } = partsOf(things, p), n = (list) => list.reduce((s, x) => s + (x.at?.length ?? x.count), 0);
      return { name: p.name, otherNames: p.others, about: p.about, outline: p.outline, glb: names.has(p) ? `${url}things/${names.get(p)}.glb` : null, inGlb: n(models), notInGlb: left };
    }),
    things: things.kinds.map((k) => ({ name: k.name, kind: k.kind, about: k.about, licence: k.licence, count: k.count, glb: k.model ? upload(k.model) : null, ...(k.model ? { at: k.at } : { why: k.why }) })),
  };
}

/** The lines a world's llms.txt says about taking its things; null when it has no file to give. */
export const thingsLines = (url) => ['## Take things from here', '',
  `A model a creator put in this world can be downloaded as a GLB, with no sign-in, unless its maker reserved it.`, '',
  `- [What stands here](${url}things.json): each named place and thing, with its GLB address, position and licence when stated.`,
  `- One place as one file: \`${url}things/<name>.glb\`, with the name in lower case and hyphens. An unknown name answers with the names there are.`, ''];

/**
 * The reader. `list(world)` answers `{things, readAt}`, and `glb(world, place)` `{bytes, etag, left}`; both may throw an
 * Error with `status` and `code`. `world` is `{key, stream, uploads, replica, name, url}`: its public stream and the
 * folder of its uploads, as its page reads them, and the page's replica (`{js, wasm}`).
 */
export function worldThings({ keepMs = 60_000, readMs = 30_000, mostJobs = 2, keepBytes = 96 * 1024 * 1024, log = () => {} } = {}) {
  const lists = new Map(), files = new Map(), flights = new Map();
  let running = 0;
  const refuse = (status, code, message) => Object.assign(new Error(message), { status, code });
  const job = (data) => new Promise((ok, no) => {
    if (running >= mostJobs) return no(refuse(503, 'things.busy', 'Many models are being made just now. Ask again in a few seconds.'));
    const w = new Worker(new URL('./things-worker.mjs', import.meta.url), { workerData: { ...data, readMs }, resourceLimits: { maxOldGenerationSizeMb: 512 } });
    running++;
    const fail = (why) => { log(`things of ${data.world.key}: ${why}`); no(refuse(502, 'things.unread', 'The world could not be read just now. Ask again in a minute.')); };
    const timer = setTimeout(() => { fail('read-timeout'); void w.terminate(); }, readMs + 2000);
    w.once('exit', () => { running--; clearTimeout(timer); fail('worker-exit'); });   // after an answer this settles nothing
    w.once('error', (e) => fail(e?.message ?? 'worker-error'));
    w.once('message', (m) => { w.removeAllListeners('exit'); w.once('exit', () => { running--; }); clearTimeout(timer); if (m.tooLarge) no(refuse(413, 'things.too-large', 'This place is too large for one file. Take its things one by one from things.json.')); else if (m.error) fail(m.error); else ok(m); void w.terminate(); });
  });
  /** One job at a time for each key, shared by every ask that comes meanwhile. */
  const once = (key, run) => { let f = flights.get(key); if (!f) flights.set(key, f = run().finally(() => flights.delete(key))); return f; };
  const list = async (world) => {
    const had = lists.get(world.key);
    if (had && had.stream === world.stream && Date.now() - had.at < keepMs) return had;
    return once(`list ${world.key}`, async () => {
      const { things } = await job({ do: 'list', world });
      for (const [k, v] of lists) if (Date.now() - v.at >= keepMs) lists.delete(k);
      const got = { stream: world.stream, at: Date.now(), readAt: new Date().toISOString(), things };
      lists.set(world.key, got);
      return got;
    });
  };
  return {
    list,
    async glb(world, place, parts) {
      const key = `glb ${world.key} ${JSON.stringify([place.name, place.outline, parts])}`, had = files.get(key);
      if (had) { files.delete(key); files.set(key, had); return had; }
      return once(key, async () => {
        const m = await job({ do: 'glb', world, place: { name: place.name, about: place.about, outline: place.outline }, parts });
        const got = { bytes: Buffer.from(m.bytes.buffer, m.bytes.byteOffset, m.bytes.byteLength), etag: m.etag, left: m.left };
        files.set(key, got);
        for (let sum = [...files.values()].reduce((n, f) => n + f.bytes.length, 0); sum > keepBytes && files.size > 1;) { const [k, f] = files.entries().next().value; files.delete(k); sum -= f.bytes.length; }
        return got;
      });
    },
  };
}
