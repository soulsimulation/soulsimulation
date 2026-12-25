// How many bytes is one file with a stand-in for every model of a world? Each from its light version (or its own), one mesh, no texture,
// a colour a corner, simplified to N triangles, meshopt-packed as the page's own light versions are; all of them in one GLB.
import { readFileSync, writeFileSync, readdirSync, existsSync, mkdirSync } from 'node:fs';
import { createRequire } from 'node:module'; import { join } from 'node:path'; import { pathToFileURL } from 'node:url'; import { brotliCompressSync, constants } from 'node:zlib';
const M = process.cwd(), W = M, L = M, OUT = process.env.OUT ?? `${M}/.local/standins`; mkdirSync(OUT, { recursive: true });
globalThis.location = { search: '', href: 'http://x/' };
const pnpm = join(L, 'node_modules/.pnpm'), find = (p) => { const d = readdirSync(pnpm).filter((x) => x.startsWith(p)).sort().pop(); if (!d) throw Error('no ' + p); return join(pnpm, d, 'node_modules'); };
const req = createRequire(join(find('@gltf-transform+functions'), '@gltf-transform/functions/package.json')), { NodeIO, Logger, Document } = req('@gltf-transform/core'), ext = req('@gltf-transform/extensions'), fn = req('@gltf-transform/functions');
const { MeshoptSimplifier, MeshoptEncoder, MeshoptDecoder } = await import(pathToFileURL(join(find('meshoptimizer'), 'meshoptimizer/index.js')).href), sharp = createRequire(join(find('sharp'), 'sharp/package.json'))('sharp'); sharp.concurrency(1);
await Promise.all([MeshoptSimplifier.ready, MeshoptEncoder.ready, MeshoptDecoder.ready]);
const cjs = join(OUT, 'draco.cjs'); writeFileSync(cjs, readFileSync(join(find('three@'), 'three/examples/jsm/libs/draco/gltf/draco_decoder.js')));
const io = new NodeIO().setLogger(new Logger(Logger.Verbosity.ERROR)).registerExtensions(ext.ALL_EXTENSIONS).registerDependencies({ 'draco3d.decoder': await createRequire(import.meta.url)(cjs)(), 'meshopt.encoder': MeshoptEncoder, 'meshopt.decoder': MeshoptDecoder });
const { WorldModel, applyBatch, coreLibrary, correctKitDefines } = await import(`${L}/packages/world-compiler/src/index.ts`), { coreAssets } = await import(`${L}/v2/tools/import-world/export/backup.ts`), core = coreAssets(), all = {};
for (const f of ['index', 'lods.index', 'littlemartians-two.index', 'mars-fidelity.index', 'mars-tops.index']) try { Object.assign(all, JSON.parse(readFileSync(`${W}/worlds/core-assets/${f}.json`)).assets); } catch {}
const file = (s) => { const p = (all[s] ?? core[s])?.path; return p && [`${M}/${p}`, `${W}/${p}`, `${L}/${p}`].find((x) => existsSync(x)); };
const NS = (process.env.N ?? '150,400,1000').split(',').map(Number);
const lin = (v) => { v /= 255; return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; };
for (const world of process.argv.slice(2)) {
  const g = JSON.parse(readFileSync(`${W}/worlds/templates/${world}.json`)), m = new WorldModel({ constants: { ground: 'land', extent: 1000, ...g.constants }, seed: 'count', assets: (s) => core[s] ?? all[s] }); m.library = coreLibrary(); let t = 1;
  if (g.state) applyBatch(m, { ops: [{ op: 'world', state: g.state }], group: 'genesis' }, 'genesis', t++, { trusted: true }); for (const b of g.batches) applyBatch(m, correctKitDefines({ ops: b.ops, group: b.group ?? 'genesis' }).batch, 'genesis', t++, { trusted: true });
  const defs = new Map(); for (const e of m.entities.values()) { const d = m.resolvedDef(e.def); if (d?.make.kind === 'mesh') defs.set(d.make.asset, d); }
  const docs = NS.map(() => { const d = new Document(); d.createBuffer(); d.createScene(); return d; }), skipped = [], tris = NS.map(() => 0), errs = NS.map(() => []), full = []; let textured = 0;
  for (const [sha, d] of defs) { const src = file(d.make.lod1) ?? file(sha); if (!src) { skipped.push(d.name); continue; }
    try {
      const doc = await io.readBinary(new Uint8Array(readFileSync(src))), pos = [], col = [];
      for (const n of doc.getRoot().listNodes()) { const mesh = n.getMesh(); if (!mesh) continue; const w = n.getWorldMatrix();
        for (const p of mesh.listPrimitives()) { if (p.getMode() !== 4) continue; const P = p.getAttribute('POSITION'), U = p.getAttribute('TEXCOORD_0'), C = p.getAttribute('COLOR_0'), mat = p.getMaterial(), f = mat?.getBaseColorFactor() ?? [1, 1, 1, 1], tex = mat?.getBaseColorTexture(), I = p.getIndices(); let px = null;
          if (tex && U) { px = await sharp(tex.getImage()).resize(64, 64, { fit: 'fill' }).removeAlpha().raw().toBuffer(); textured++; }
          const count = I ? I.getCount() : P.getCount(), v = [], u = [], c = []; for (let i = 0; i < count; i++) { const k = I ? I.getScalar(i) : i; P.getElement(k, v); pos.push(w[0] * v[0] + w[4] * v[1] + w[8] * v[2] + w[12], w[1] * v[0] + w[5] * v[1] + w[9] * v[2] + w[13], w[2] * v[0] + w[6] * v[1] + w[10] * v[2] + w[14]);
            let r = f[0], gr = f[1], b = f[2]; if (px) { U.getElement(k, u); const q = 3 * (Math.min(63, Math.floor((u[0] - Math.floor(u[0])) * 64)) + 64 * Math.min(63, Math.floor((u[1] - Math.floor(u[1])) * 64))); r *= lin(px[q]); gr *= lin(px[q + 1]); b *= lin(px[q + 2]); } if (C) { C.getElement(k, c); r *= c[0]; gr *= c[1]; b *= c[2]; } col.push(r, gr, b); } } }
      // one corner per place: the colours that meet there are averaged
      const map = new Map(), P2 = [], C2 = [], N2 = [], idx = new Uint32Array(pos.length / 3), box = [0, 1, 2].map((k) => { let a = Infinity, b = -Infinity; for (let i = k; i < pos.length; i += 3) { a = Math.min(a, pos[i]); b = Math.max(b, pos[i]); } return [a, b]; }), size = Math.max(...box.map(([a, b]) => b - a)), step = size / 4096;
      for (let i = 0; i < idx.length; i++) { const key = `${Math.round(pos[3 * i] / step)},${Math.round(pos[3 * i + 1] / step)},${Math.round(pos[3 * i + 2] / step)}`; let j = map.get(key); if (j === undefined) { map.set(key, j = P2.length / 3); P2.push(pos[3 * i], pos[3 * i + 1], pos[3 * i + 2]); C2.push(0, 0, 0); N2.push(0); } for (let k = 0; k < 3; k++) C2[3 * j + k] += col[3 * i + k]; N2[j]++; idx[i] = j; }
      for (let j = 0; j < N2.length; j++) for (let k = 0; k < 3; k++) C2[3 * j + k] /= N2[j]; const F = new Float32Array(P2), Q = new Float32Array(C2); full.push(idx.length / 3);
      NS.forEach((N, n) => { let [ix, err] = idx.length <= N * 3 ? [idx, 0] : MeshoptSimplifier.simplifyWithAttributes(idx, F, 3, Q, 3, [0.4, 0.4, 0.4], null, N * 3, 1, ['Permissive']); if (ix.length > N * 3 * 1.3) [ix, err] = MeshoptSimplifier.simplifySloppy(idx, F, 3, null, N * 3, 1);
        const used = new Map(), pp = [], cc = [], ii = new Uint16Array(ix.length); ix.forEach((k, a) => { let j = used.get(k); if (j === undefined) { used.set(k, j = pp.length / 3); pp.push(F[3 * k], F[3 * k + 1], F[3 * k + 2]); cc.push(...[0, 1, 2].map((x) => Math.round(255 * Math.min(1, Q[3 * k + x]) ** (1 / 2.2)))); } ii[a] = j; });
        const doc2 = docs[n], buf = doc2.getRoot().listBuffers()[0], acc = (type, arr, norm = false) => doc2.createAccessor().setType(type).setArray(arr).setNormalized(norm).setBuffer(buf);
        const prim = doc2.createPrimitive().setAttribute('POSITION', acc('VEC3', new Float32Array(pp))).setAttribute('COLOR_0', acc('VEC3', new Uint8Array(cc), true)).setIndices(acc('SCALAR', ii)); doc2.getRoot().listScenes()[0].addChild(doc2.createNode(sha.slice(0, 12)).setMesh(doc2.createMesh(sha.slice(0, 12)).addPrimitive(prim))); tris[n] += ix.length / 3; errs[n].push(err); });
    } catch (e) { skipped.push(`${d.name}: ${String(e.message).slice(0, 80)}`); } }
  console.log(`== ${world}: ${defs.size} models, ${full.length} made, ${textured} pictures read, left out ${skipped.length} ${skipped.slice(0, 5).join('; ')}`);
  for (const [n, N] of NS.entries()) { const doc = docs[n]; await doc.transform(fn.reorder({ encoder: MeshoptEncoder }), fn.quantize({ quantizePosition: 11 }), fn.meshopt({ encoder: MeshoptEncoder, level: 'high' })); const out = await io.writeBinary(doc); writeFileSync(join(OUT, `${world}-${N}.glb`), out);
    const s = errs[n].sort((a, b) => a - b); console.log(`  about ${N} triangles each: ${Math.round(tris[n])} in all, ${(out.length / 1024).toFixed(0)} KB, sent packed ${(brotliCompressSync(out, { params: { [constants.BROTLI_PARAM_QUALITY]: 9 } }).length / 1024).toFixed(0)} KB; off by ${(100 * s[s.length >> 1]).toFixed(1)} % of its size in the middle, ${(100 * s[Math.floor(s.length * 0.9)]).toFixed(1)} % for one in ten`); }
}
