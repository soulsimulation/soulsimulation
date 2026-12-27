// The moment after a cut, frame by frame: a small picture of each, and how far each Soul, thing and wide field stands from the ground that is seen there.
window.__look = async (ms) => {
  const w = window.__soulsEntity, L = w.layer, at = w.controls.target, eye = [at.x, at.z], cache = new Map();
  const tri = (mesh, x, z) => { // the ground's height at x,z in one mesh, or null
    const g = mesh.geometry, p = g.attributes.position; if (!mesh.visible || !p) return null; const e = mesh.matrixWorld.elements, lx = x - e[12], lz = z - e[14], ix = g.index?.array, n = Math.min(g.drawRange.count, ix ? ix.length : p.count), key = `${g.uuid},${g.index?.version ?? 0},${p.version},${Math.round(x * 20)},${Math.round(z * 20)}`;
    if (cache.has(key)) return cache.get(key); let best = null;
    for (let i = g.drawRange.start; i + 2 < n; i += 3) { const a = ix ? ix[i] : i, b = ix ? ix[i + 1] : i + 1, c = ix ? ix[i + 2] : i + 2, ax = p.getX(a) - lx, az = p.getZ(a) - lz, bx = p.getX(b) - lx, bz = p.getZ(b) - lz, cx = p.getX(c) - lx, cz = p.getZ(c) - lz;
      if (Math.min(ax, bx, cx) > 0 || Math.max(ax, bx, cx) < 0 || Math.min(az, bz, cz) > 0 || Math.max(az, bz, cz) < 0) continue; const d = (bx - ax) * (cz - az) - (cx - ax) * (bz - az); if (Math.abs(d) < 1e-9) continue;
      const u = (bx * cz - cx * bz) / d, v = (cx * az - ax * cz) / d, q = 1 - u - v; if (u < -1e-6 || v < -1e-6 || q < -1e-6) continue; const y = u * p.getY(a) + v * p.getY(b) + q * p.getY(c) + e[13]; if (best === null || y > best) best = y; }
    cache.set(key, best); return best; };
  const ground = (x, z) => { let y = null; for (const m of L.terrainGroup.children) { if (!m.isMesh) continue; const v = tri(m, x, z); if (v !== null && (y === null || v > y)) y = v; } return y; };
  // three points per wide field near the look's middle, chosen anew when its picture is another one
  const samples = new Map(); const sampleOf = (id, obj) => { const had = samples.get(id); if (had?.obj === obj) return had.pts; const all = []; obj.updateMatrixWorld?.(true); obj.traverse((o) => { const p = o.geometry?.attributes?.position; if (!o.isMesh || o.isInstancedMesh || !p) return; const e = o.matrixWorld.elements, step = 1; for (let i = 0; i < p.count; i += step) { const x = p.getX(i) + e[12], z = p.getZ(i) + e[14], d = Math.hypot(x - eye[0], z - eye[1]); if (d < 90) all.push([d, x, p.getY(i) + e[13], z]); } }); all.sort((a, b) => a[0] - b[0]); const pts = all.length ? [all[0], all[all.length >> 1], all[all.length - 1]] : []; samples.set(id, { obj, pts }); return pts; };
  const wide = new Map(); for (const [id, d] of L.drawn) { const e = L.model.entities.get(id); if (!d.world || !e) continue; if (e.shape?.area || e.shape?.line || e.shape?.path) wide.set(id, String(e.def).slice(0, 26)); }
  const frames = [], t0 = performance.now(), done = () => performance.now() - t0 > ms;
  await new Promise((ok) => { const tick = () => {
    const now = performance.now(), small = document.createElement('canvas'), src = w.renderer.domElement; small.width = 480; small.height = Math.round(480 * src.height / src.width); small.getContext('2d').drawImage(src, 0, 0, small.width, small.height);
    const f = { t: Math.round(now - t0), small, souls: {}, things: {}, fields: {}, squares: L.sectors.size, following: !!L.following, filling: !!L.filling, under: L.sectors.has(`${Math.floor(eye[0] / 256 + 1e-6)},${Math.floor(eye[1] / 256 + 1e-6)}`), rough: [...L.sectors.keys()].filter((k) => L.land?.rough?.(k)).length };
    for (const r of w.residents()) if (Math.hypot(r.p[0] - eye[0], r.p[2] - eye[1]) < 90) { const g = ground(r.p[0], r.p[2]); if (g !== null) f.souls[r.id] = [+(r.p[1] - g).toFixed(3), +r.p[0].toFixed(2), +r.p[2].toFixed(2)]; }
    let n = 0; for (const [id, d] of L.drawn) { if (!d.world || !d.obj) continue; if (wide.has(id)) { const pts = sampleOf(id, d.obj); if (pts.length) f.fields[id] = pts.map(([, x, y, z]) => { const g = ground(x, z); return g === null ? null : +(y - g).toFixed(3); }); } else if (n < 25) { const p = d.obj.position; if (Math.hypot(p.x - eye[0], p.z - eye[1]) < 40) { const g = ground(p.x, p.z); if (g !== null) { f.things[id] = +(p.y - g).toFixed(3); n++; } } } }
    f.took = Math.round(performance.now() - now); frames.push(f); if (done()) ok(); else requestAnimationFrame(tick); }; requestAnimationFrame(tick); });
  const pics = []; for (const f of frames) { pics.push(f.small.toDataURL('image/jpeg', 0.7)); delete f.small; }
  return { names: Object.fromEntries(wide), frames, pics };
};
