// #10216: several GLBs, each standing in one or more places, as one GLB (glTF 2.0). Every mesh, material and picture is
// kept once however often its model stands there, and nothing is decoded or changed, so a compressed model stays as its
// maker sent it. A model it cannot join whole (`why`) is left out and named, never half-joined.
const MAGIC = 0x46546c67, JSON_CHUNK = 0x4e4f534a, BIN_CHUNK = 0x004e4942;
/** The extensions whose references to other parts of the file `join` renumbers, or that have none. */
const KNOWN = new Set(['EXT_meshopt_compression', 'KHR_meshopt_compression', 'EXT_texture_webp', 'EXT_texture_avif', 'KHR_texture_basisu', 'KHR_mesh_quantization', 'KHR_texture_transform',
  'KHR_draco_mesh_compression', 'KHR_materials_anisotropy', 'KHR_materials_clearcoat', 'KHR_materials_dispersion', 'KHR_materials_emissive_strength', 'KHR_materials_ior', 'KHR_materials_iridescence',
  'KHR_materials_sheen', 'KHR_materials_specular', 'KHR_materials_transmission', 'KHR_materials_unlit', 'KHR_materials_volume', 'KHR_materials_pbrSpecularGlossiness']);
const LISTS = ['buffers', 'bufferViews', 'accessors', 'images', 'samplers', 'textures', 'materials', 'meshes'];

/** A GLB's JSON and its binary chunk. */
export function readGlb(b) {
  if (b.length < 20 || b.readUInt32LE(0) !== MAGIC || b.readUInt32LE(4) !== 2) throw new Error('not-a-glb');
  let json = null, bin = Buffer.alloc(0);
  for (let at = 12; at + 8 <= b.length;) {
    const size = b.readUInt32LE(at), type = b.readUInt32LE(at + 4), chunk = b.subarray(at + 8, at + 8 + size);
    if (type === JSON_CHUNK) json = JSON.parse(chunk.toString('utf8')); else if (type === BIN_CHUNK) bin = chunk;
    at += 8 + size + (size % 4 ? 4 - (size % 4) : 0);
  }
  if (!json) throw new Error('not-a-glb');
  return { json, bin };
}
export function writeGlb(json, bin) {
  const pad = (b, fill) => (b.length % 4 ? Buffer.concat([b, Buffer.alloc(4 - (b.length % 4), fill)]) : b);
  const j = pad(Buffer.from(JSON.stringify(json)), 0x20), d = pad(bin, 0), head = Buffer.alloc(12), a = Buffer.alloc(8), c = Buffer.alloc(8);
  head.writeUInt32LE(MAGIC, 0); head.writeUInt32LE(2, 4); head.writeUInt32LE(28 + j.length + d.length, 8);
  a.writeUInt32LE(j.length, 0); a.writeUInt32LE(JSON_CHUNK, 4); c.writeUInt32LE(d.length, 0); c.writeUInt32LE(BIN_CHUNK, 4);
  return Buffer.concat([head, a, j, c, d]);
}

/** Why a model cannot be joined whole, or null. */
function whyNot(j) {
  if (j.skins?.length) return 'has-a-skeleton';
  if ([...(j.images ?? []), ...(j.buffers ?? [])].some((x) => x.uri !== undefined)) return 'names-another-file';
  const odd = (j.extensionsUsed ?? []).find((x) => !KNOWN.has(x));
  return odd ? `uses-${odd}` : null;
}

/** `v` with every texture reference in a material renumbered by `to`. */
const textured = (v, to) => (Array.isArray(v) ? v.map((x) => textured(x, to)) : v && typeof v === 'object'
  ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, k.endsWith('Texture') && Number.isInteger(x?.index) ? { ...textured(x, to), index: to(x.index) } : textured(x, to)])) : v);

/**
 * `models`: `{bytes, name, kind?, licence?, at: [[position, turn], ...]}` (metres; a glTF turn `[x, y, z, w]`). The file's
 * origin is `origin` (`[x, z]`) on the ground; `without` is what the caller already left out. Answers `{bytes, left}`.
 */
export function joinGlbs({ name, models, origin = [0, 0], extras = {}, without = [] }) {
  const out = Object.fromEntries(LISTS.map((k) => [k, []])), chunks = [], left = [], used = new Set(), needed = new Set(), credits = new Set(), top = [];
  const nodes = [{ name, children: top, extras: { ...extras, worldOrigin: [origin[0], 0, origin[1]] } }];
  let size = 0;
  out.buffers.push({ byteLength: 0 });
  for (const m of models) {
    let glb = null, why = m.bytes ? null : 'no-longer-served';
    if (!why) try { glb = readGlb(m.bytes); why = whyNot(glb.json); } catch { why = 'unreadable'; }
    if (why) { left.push({ name: m.name, count: m.at.length, why }); continue; }
    const { json: j, bin } = glb, base = Object.fromEntries(LISTS.map((k) => [k, out[k].length])), to = (k) => (i) => i + base[k];
    // its first buffer is the binary chunk, laid after the others'; one with no bytes of its own (a compressed view's fallback) stays its own
    const own = bin.length > 0 && !j.buffers?.[0]?.extensions, start = size;
    if (own) { chunks.push(bin); size += bin.length; if (size % 4) { chunks.push(Buffer.alloc(4 - (size % 4))); size += 4 - (size % 4); } }
    const buffer = (i) => (own && i === 0 ? 0 : base.buffers + i - (own ? 1 : 0)), shift = (i) => (own && i === 0 ? start : 0);
    out.buffers.push(...(j.buffers ?? []).slice(own ? 1 : 0));
    for (const v of j.bufferViews ?? []) {
      const n = { ...v, buffer: buffer(v.buffer), byteOffset: (v.byteOffset ?? 0) + shift(v.buffer) };
      for (const x of ['EXT_meshopt_compression', 'KHR_meshopt_compression']) { const c = v.extensions?.[x]; if (c) n.extensions = { ...n.extensions, [x]: { ...c, buffer: buffer(c.buffer), byteOffset: (c.byteOffset ?? 0) + shift(c.buffer) } }; }
      out.bufferViews.push(n);
    }
    const view = (v) => (v?.bufferView === undefined ? v : { ...v, bufferView: v.bufferView + base.bufferViews });
    out.accessors.push(...(j.accessors ?? []).map((a) => ({ ...view(a), ...(a.sparse ? { sparse: { ...a.sparse, indices: view(a.sparse.indices), values: view(a.sparse.values) } } : {}) })));
    out.images.push(...(j.images ?? []).map(view));
    out.samplers.push(...(j.samplers ?? []));
    out.textures.push(...(j.textures ?? []).map((t) => ({ ...t, ...(t.source === undefined ? {} : { source: to('images')(t.source) }), ...(t.sampler === undefined ? {} : { sampler: to('samplers')(t.sampler) }),
      ...(t.extensions ? { extensions: Object.fromEntries(Object.entries(t.extensions).map(([k, x]) => [k, x?.source === undefined ? x : { ...x, source: to('images')(x.source) }])) } : {}) })));
    out.materials.push(...(j.materials ?? []).map((x) => textured(x, to('textures'))));
    const each = (o) => Object.fromEntries(Object.entries(o).map(([k, i]) => [k, to('accessors')(i)]));
    out.meshes.push(...(j.meshes ?? []).map((x) => ({ ...x, primitives: x.primitives.map((p) => ({ ...p, attributes: each(p.attributes), ...(p.indices === undefined ? {} : { indices: to('accessors')(p.indices) }),
      ...(p.material === undefined ? {} : { material: to('materials')(p.material) }), ...(p.targets ? { targets: p.targets.map(each) } : {}),
      ...(p.extensions?.KHR_draco_mesh_compression ? { extensions: { ...p.extensions, KHR_draco_mesh_compression: view(p.extensions.KHR_draco_mesh_compression) } } : {}) })) })));
    for (const x of j.extensionsUsed ?? []) used.add(x);
    for (const x of j.extensionsRequired ?? []) needed.add(x);
    for (const c of [m.licence, j.asset?.copyright]) if (c) credits.add(`${m.name}: ${c}`);
    const copy = (i, depth = 0) => {
      if (depth > 64) throw new Error('nodes-too-deep');
      const { children, mesh, camera: _c, skin: _s, ...n } = j.nodes[i], at = nodes.push(null) - 1;
      const kids = (children ?? []).map((c) => copy(c, depth + 1));
      nodes[at] = { ...n, ...(mesh === undefined ? {} : { mesh: to('meshes')(mesh) }), ...(kids.length ? { children: kids } : {}) };
      return at;
    };
    const roots = j.scenes?.[j.scene ?? 0]?.nodes ?? [];
    for (const [i, [p, q]] of m.at.entries()) {
      const at = nodes.push(null) - 1;
      top.push(at);
      nodes[at] = { name: m.at.length > 1 ? `${m.name} ${i + 1}` : m.name, translation: [p[0] - origin[0], p[1], p[2] - origin[1]], rotation: unit(q), children: roots.map((r) => copy(r)), ...(m.kind ? { extras: { kind: m.kind } } : {}) };
    }
  }
  out.buffers[0].byteLength = size;
  // the file says what it lacks and what it allows, wherever it is passed on
  const lacks = [...without, ...left];
  if (lacks.length) nodes[0].extras.leftOut = lacks;
  if (!size) out.buffers.shift();
  const json = { asset: { version: '2.0', generator: 'Souls', ...(credits.size ? { copyright: [...credits].join('; ') } : {}) }, scene: 0, scenes: [{ name, nodes: [0] }], nodes: nodes.map((n) => (n.children && !n.children.length ? (({ children: _, ...x }) => x)(n) : n)),
    ...(used.size ? { extensionsUsed: [...used] } : {}), ...(needed.size ? { extensionsRequired: [...needed] } : {}), ...Object.fromEntries(LISTS.filter((k) => out[k].length).map((k) => [k, out[k]])) };
  return { bytes: writeGlb(json, Buffer.concat(chunks)), left };
}
const unit = (q) => { const l = Math.hypot(...q); return l > 0 ? q.map((v) => v / l) : [0, 0, 0, 1]; };
