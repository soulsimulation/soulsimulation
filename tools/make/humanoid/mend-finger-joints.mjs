// The tops of the Ultimate Modular Women pack were built with each finger one bone too far back (#11301), and the pack's
// files are no longer at hand: this takes the built parts to where build-kit.mjs would put them now.
//   node tools/make/humanoid/mend-finger-joints.mjs <part.glb>…   (rewrites them, and their rows in kit.json; a part whose fingers are right is left alone)
// A point held by one bone goes back by the difference between that bone and the right one: exact. Where several share it,
// their moves summed by weight are one matrix, and its inverse takes the point back: within what the two skeletons differ.
import { readFileSync, writeFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { basename } from 'node:path';
import { THREE, parseGlb } from './three.mjs';
import { fingerNames } from './finger-joints.mjs';

const KIT = new URL('../../../apps/web/public-assets/modular/humanoid/', import.meta.url), kit = JSON.parse(readFileSync(new URL('kit.json', KIT), 'utf8'));
const rigs = {};
for (const frame of Object.keys(kit.frames)) { let s; (await parseGlb(readFileSync(new URL(`rig-${frame}.glb`, KIT)))).scene.traverse((o) => { if (o.isSkinnedMesh) s = o.skeleton; }); rigs[frame] = { names: s.bones.map((b) => b.name), ib: s.boneInverses }; }

for (const file of process.argv.slice(2)) {
  const [, slot, id, frame] = /^([a-z]+)-(.+)\.(masc|fem)\.glb$/.exec(basename(file)), { names, ib } = rigs[frame];
  const raw = Buffer.from(readFileSync(file)), jl = raw.readUInt32LE(12), json = JSON.parse(raw.subarray(20, 20 + jl).toString()), at = json.meshes[0].primitives[0].attributes;
  const row = (name, size, get, set, bytes) => { const a = json.accessors[at[name]], v = json.bufferViews[a.bufferView], o = 28 + jl + (v.byteOffset ?? 0) + (a.byteOffset ?? 0), step = v.byteStride ?? size * bytes;
    return { count: a.count, a, get: (i) => Array.from({ length: size }, (_, k) => raw[get](o + i * step + k * bytes)), set: (i, x) => x.forEach((y, k) => raw[set](y, o + i * step + k * bytes)) }; };
  const P = row('POSITION', 3, 'readFloatLE', 'writeFloatLE', 4), N = row('NORMAL', 3, 'readInt8', 'writeInt8', 1), J = row('JOINTS_0', 4, 'readUInt8', 'writeUInt8', 1), W = row('WEIGHTS_0', 4, 'readUInt8', 'writeUInt8', 1);
  const used = new Set(); for (let i = 0; i < J.count; i++) J.get(i).forEach((j, k) => { if (W.get(i)[k]) used.add(names[j]); });
  const right = fingerNames(used), to = names.map((n) => used.has(n) ? names.indexOf(right(n)) : names.indexOf(n));
  // where a point stands that rode bone j, from where it belongs
  const off = to.map((t, j) => t === j ? null : ib[j].clone().invert().multiply(ib[t]));
  let moved = 0; const box = new THREE.Box3();
  for (let i = 0; i < P.count; i++) {
    const j = J.get(i), w = W.get(i), p = new THREE.Vector3(...P.get(i));
    if (j.some((x, k) => w[k] && off[x])) {
      const sum = new Array(16).fill(0); j.forEach((x, k) => (off[x] ?? new THREE.Matrix4()).elements.forEach((e, q) => { sum[q] += e * w[k] / 255; }));
      const back = new THREE.Matrix4().fromArray(sum).invert(); moved++;
      N.set(i, new THREE.Vector3(...N.get(i)).applyMatrix3(new THREE.Matrix3().getNormalMatrix(back)).normalize().toArray().map((x) => Math.round(x * 127)));
      P.set(i, p.applyMatrix4(back).toArray()); J.set(i, j.map((x, k) => w[k] ? to[x] : x));
    }
    box.expandByPoint(new THREE.Vector3(...P.get(i)));
  }
  console.log(`${basename(file)}: ${moved} of ${P.count} points moved`); if (!moved) continue;
  for (const k of ['min', 'max']) if (P.a[k]) P.a[k] = box[k].toArray();
  let text = JSON.stringify(json); text += ' '.repeat((4 - Buffer.byteLength(text) % 4) % 4);
  const out = Buffer.concat([raw.subarray(0, 20), Buffer.from(text), raw.subarray(20 + jl)]);
  out.writeUInt32LE(out.length, 8); out.writeUInt32LE(out.length - 20 - (raw.length - 20 - jl), 12); writeFileSync(file, out);
  const entry = kit.parts[slot]?.[id], round = (v) => v.toArray().map((x) => +x.toFixed(4));
  if (entry) Object.assign(entry.files[frame], { bytes: out.length, sha256: createHash('sha256').update(out).digest('hex') }), Object.assign(entry.landmarks[frame], { min: round(box.min), max: round(box.max) });
}
writeFileSync(new URL('kit.json', KIT), JSON.stringify(kit, null, 1) + '\n');
