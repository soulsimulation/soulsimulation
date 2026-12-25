// Runs in the page before its scripts (#10212). Leads the camera along a line, a small step for each drawn picture, and says what
// came or went between two pictures at a size that shows. `window.__glide`.
(() => {
  if (window.top !== window) return;
  const G = window.__glide = { on: false, threw: {}, said: [], long: [], toCanvas: 0, toOther: 0, draws: 0, frame: 0, events: [], squares: [], pics: [], scene: null };
  const hook = window.__THREE_DEVTOOLS__ ??= new EventTarget();
  let drawn = new Map(), casts = new Map();   // this picture's: object -> geometry; shadow camera -> casters
  hook.addEventListener('observe', (ev) => {
    const r = ev.detail; if (!r?.shadowMap || !r.domElement || r.__glided) return; r.__glided = true;
    const direct = r.renderBufferDirect, render = r.render;
    r.renderBufferDirect = function (camera, scene, geometry, material, object, group) {
      if (G.on) { if (scene === null) { let s = casts.get(camera); if (!s) casts.set(camera, s = new Set()); s.add(object); } else if (camera === window.__soulsEntity?.camera && scene === G.scene) drawn.set(object, geometry.id); }
      return direct.call(this, camera, scene, geometry, material, object, group);
    };
    r.render = function (scene, camera) { if (camera === window.__soulsEntity?.camera && scene.children.length > 5) { G.scene = scene; G.renderer = r; G.draws++; }
      try { return render.call(this, scene, camera); } catch (e) { const k = String(e?.stack ?? e).slice(0, 700); G.threw[k] = (G.threw[k] ?? 0) + 1; throw e; } };
    // what reaches the canvas itself: draws while no frame buffer is bound
    const gl = r.getContext(), bind = gl.bindFramebuffer.bind(gl); let to = null; gl.bindFramebuffer = (t, f) => { if (t !== gl.READ_FRAMEBUFFER) to = f; bind(t, f); };
    for (const k of ['drawElements', 'drawArrays', 'drawElementsInstanced', 'drawArraysInstanced']) { const d = gl[k].bind(gl); gl[k] = (...a) => { if (to === null) G.toCanvas++; else G.toOther++; d(...a); }; }
    for (const k of ['webglcontextlost', 'webglcontextrestored']) r.domElement.addEventListener(k, () => G.said.push([Math.round(performance.now()), k]));
    G.direct = () => { const was = to; gl.bindFramebuffer(gl.FRAMEBUFFER, null); const w = gl.drawingBufferWidth, h = gl.drawingBufferHeight, p = new Uint8Array(w * 4); let s = 0; for (let y = 1; y < 24; y++) { gl.readPixels(0, Math.floor(h * y / 24), w, 1, gl.RGBA, gl.UNSIGNED_BYTE, p); for (let i = 0; i < p.length; i++) s = (Math.imul(s, 31) + p[i]) | 0; } gl.bindFramebuffer(gl.FRAMEBUFFER, was); return s; };
  });
  addEventListener('error', (e) => G.said.push([Math.round(performance.now()), `error: ${String(e.error?.stack ?? e.message).slice(0, 700)}`])); addEventListener('unhandledrejection', (e) => G.said.push([Math.round(performance.now()), `rejected: ${String(e.reason?.stack ?? e.reason).slice(0, 500)}`]));
  try { new PerformanceObserver((l) => { for (const e of l.getEntries()) G.long.push([Math.round(e.startTime), Math.round(e.duration)]); }).observe({ type: 'longtask', buffered: true }); } catch { /* none */ }
  const raf = window.requestAnimationFrame.bind(window);
  // `own`: the canvas copied in the very task that drew it, the only time its content is sure (the page keeps no drawing buffer)
  const own = document.createElement('canvas'); own.width = 1280; own.height = 720; const og = own.getContext('2d');
  window.requestAnimationFrame = (cb) => raf((t) => { const b = G.draws, c = G.toCanvas; G.frameAt = t; cb(t); if (G.draws > b) { if (G.watch) { og.drawImage(G.renderer.domElement, 0, 0, 1280, 720); G.drew = { canvas: G.toCanvas - c, drawnAt: t }; } after(); } });
  const W = 960, H = 540, small = document.createElement('canvas'); small.width = W; small.height = H; const sg = small.getContext('2d', { willReadFrequently: true });
  const big = [0, 1].map(() => { const c = document.createElement('canvas'); c.width = 1920; c.height = 1080; return c; }); let turn = 0, last = null, lastDrawn = null, lastCasts = new Map(), lastLight = null, spare = null;
  const luma = () => { sg.drawImage(G.renderer.domElement, 0, 0, W, H); const d = sg.getImageData(0, 0, W, H).data, l = new Uint8Array(W * H); for (let i = 0, k = 0; i < l.length; i++, k += 4) l[i] = d[k] * 0.3 + d[k + 1] * 0.59 + d[k + 2] * 0.11; return l; };
  /** The darkest and the lightest within R points of each: what the camera's own step may have moved there. */
  function around(a, reach) {
    const lo = new Uint8Array(W * H), hi = new Uint8Array(W * H), lo2 = new Uint8Array(W * H), hi2 = new Uint8Array(W * H);
    for (let y = 0; y < H; y++) for (let x = 0, i = y * W, R = reach[y]; x < W; x++, i++) { let m = 255, n = 0; for (let k = Math.max(0, x - R), e = Math.min(W - 1, x + R); k <= e; k++) { const v = a[y * W + k]; if (v < m) m = v; if (v > n) n = v; } lo[i] = m; hi[i] = n; }
    for (let y = 0; y < H; y++) { const R = reach[y], a0 = Math.max(0, y - R), a1 = Math.min(H - 1, y + R); for (let x = 0, i = y * W; x < W; x++, i++) { let m = 255, n = 0; for (let k = a0; k <= a1; k++) { const p = k * W + x; if (lo[p] < m) m = lo[p]; if (hi[p] > n) n = hi[p]; } lo2[i] = m; hi2[i] = n; } }
    return [lo2, hi2];
  }
  /** Places that changed by more than the step explains, in points of a 1080-line picture, largest first. */
  function changed(a, b, R, T) {
    const [lo, hi] = around(a, R), [lo2, hi2] = around(b, R), m = new Int16Array(W * H); let all = 0;
    for (let i = 0; i < m.length; i++) { let e = b[i] < lo[i] - T ? b[i] - lo[i] : b[i] > hi[i] + T ? b[i] - hi[i] : 0; if (!e) e = a[i] < lo2[i] - T ? lo2[i] - a[i] : a[i] > hi2[i] + T ? hi2[i] - a[i] : 0; if (e) { m[i] = e; all++; } }
    const out = [], st = new Int32Array(W * H);
    for (let s = 0; s < m.length; s++) { if (!m[s]) continue; const up = m[s] > 0; let n = 0, sum = 0, x0 = W, x1 = 0, y0 = H, y1 = 0, top = 0; st[top++] = s; const v0 = m[s]; m[s] = 0; let val = v0;
      while (top) { const p = st[--top], x = p % W, y = (p / W) | 0; n++; if (x < x0) x0 = x; if (x > x1) x1 = x; if (y < y0) y0 = y; if (y > y1) y1 = y;
        for (let dy = -2; dy <= 2; dy++) for (let dx = -2; dx <= 2; dx++) { const X = x + dx, Y = y + dy; if (X < 0 || Y < 0 || X >= W || Y >= H) continue; const q = Y * W + X; if (m[q] && m[q] > 0 === up) { sum += Math.abs(m[q]); m[q] = 0; st[top++] = q; } } }
      if (n >= 30) out.push({ x: x0 * 2, y: y0 * 2, w: (x1 - x0 + 1) * 2, h: (y1 - y0 + 1) * 2, area: n * 4, by: Math.round((sum + Math.abs(val)) / n), to: up ? 'lighter' : 'darker' }); }
    return { all: all * 4, blobs: out.sort((p, q) => q.area * q.by - p.area * p.by).slice(0, 8) };
  }
  /** How far one step may move what stands on the ground in each row of the small picture, points: 1 and the way itself, 14 at most. */
  const reaches = (cam, step) => { const out = new Uint8Array(H), e = cam.position, h = e.y - G.ground; for (let y = 0; y < H; y++) { const p = e.clone().set(0, 1 - 2 * (y + 0.5) / H, 0.5).unproject(cam).sub(e).normalize(), far = p.y < 0 ? h / -p.y : 1e6; out[y] = Math.min(14, 2 + Math.ceil(step * 560 / Math.min(far, 60 * Math.max(1, h / 8)))); } return out; };
  const name = (o) => { const n = []; for (let p = o; p && n.length < 4; p = p.parent) if (p.name) n.push(String(p.name).slice(0, 60)); const m = Array.isArray(o.material) ? o.material[0] : o.material; return `${n.join(' < ')} [${m?.name || m?.type}]`; };
  let known = null; const suns = () => { if (known?.scene !== G.scene) { const l = []; G.scene.traverse((o) => { if (o.isDirectionalLight && o.castShadow) l.push(o); }); known = { scene: G.scene, l }; } return known.l; };
  const lights = () => suns().map((l) => ({ half: +l.shadow.camera.right.toFixed(1), at: l.target.position.toArray().map((v) => +v.toFixed(1)), m: l.shadow.matrix.clone() }));
  const ball = (o) => { const g = o.geometry, s = o.isInstancedMesh ? o.boundingSphere : g?.boundingSphere; if (!s) return null; const c = s.center.clone().applyMatrix4(o.matrixWorld), e = o.matrixWorld.elements; return { c, r: s.radius * Math.max(Math.hypot(e[0], e[1], e[2]), Math.hypot(e[4], e[5], e[6]), Math.hypot(e[8], e[9], e[10])) }; };
  const show = (o, cam) => { const b = ball(o); if (!b) return { n: name(o) }; const d = b.c.distanceTo(cam.position), p = b.c.clone().project(cam); return { n: name(o), r: +b.r.toFixed(2), d: +d.toFixed(1), px: Math.round(2 * b.r * 1304 / Math.max(d, 0.1)), at: b.c.toArray().map((v) => +v.toFixed(1)), scr: p.z < 1 ? [Math.round((p.x + 1) * 960), Math.round((1 - p.y) * 540)] : null }; };
  const list = (a, b, cam) => [...a].filter((o) => !b.has(o)).map((o) => show(o, cam)).sort((p, q) => (q.px ?? 0) - (p.px ?? 0)).slice(0, 12);
  /** Where the ground under this point of the picture lies in the sun's square: inside where all of x and y are 0 to 1. */
  const inSquare = (x, y, cam, L) => { if (!L) return null; const p = cam.position.clone().set(x / 960 - 1, 1 - y / 540, 0.5).unproject(cam), e = cam.position, k = (G.ground - e.y) / (p.y - e.y); if (!(k > 0)) return 'sky'; const g = p.sub(e).multiplyScalar(k).add(e), dist = g.distanceTo(e), world = g.toArray().map((v) => +v.toFixed(1)); g.applyMatrix4(L.m); return { ground: world, dist: +dist.toFixed(1), u: +g.x.toFixed(3), v: +g.y.toFixed(3) }; };
  /** What the page makes, thing by thing and copy by copy: which stand somewhere now that did not one sample ago, went, or changed shape, all
   *  of them inside the view both times. px = height of its box on a 1080-line picture. A shader that shrinks a thing is not seen here. */
  const T = G.things = { every: 0, stood: 0, fps: null, events: [], crops: [], samples: 0, seen: 0 }; let was = null, wasPic = null;
  /** How large ground-cover.ts's shader leaves a tuft: its own rule, FADE and LOD there. */
  const ease = (a, b, v) => { const t = Math.min(1, Math.max(0, (v - a) / (b - a))); return t * t * (3 - 2 * t); }, grass = (n, d, rank) => { const [d0, far, exp, most] = /: tall/.test(n) ? [16, 90, 1.45, 1.6] : /: tuft/.test(n) ? [8, 28, 1.4, 1.35] : [16, 70, 1.25, 1.5], k = Math.pow(d0 / Math.max(d, d0), exp) * (1 - ease(far * 0.75, far, d)); return k > 1e-4 ? (1 - ease(k * 0.7, k, rank)) * Math.min(most, Math.pow(Math.max(k, 1e-3), -0.3)) : 0; };
  const boxOf = (g) => { if (!g.boundingBox) g.computeBoundingBox(); return g.boundingBox; };
  function sample(here, cam) {
    if (!G.scene) return; T.samples++; const V = cam.position.constructor, M = cam.matrixWorld.constructor, now = new Map(), mw = new M(), im = new M(), v = new V(), vp = new M().multiplyMatrices(cam.projectionMatrix, cam.matrixWorldInverse), eye = cam.position.clone();
    const put = (o, m, g, n, i = -1) => { const b = boxOf(g); if (!b || b.isEmpty()) return; let lo = 9, hi = -9, ok = true, cx = 0, cy = 0; const c = b.getCenter(new V()).applyMatrix4(m);
      for (let k = 0; k < 8; k++) { v.set(k & 1 ? b.max.x : b.min.x, k & 2 ? b.max.y : b.min.y, k & 4 ? b.max.z : b.min.z).applyMatrix4(m); const w = vp.elements[3] * v.x + vp.elements[7] * v.y + vp.elements[11] * v.z + vp.elements[15]; if (w <= 0.05) { ok = false; break; } v.applyMatrix4(vp); lo = Math.min(lo, v.y); hi = Math.max(hi, v.y); cx += v.x / 8; cy += v.y / 8; }
      const key = `${Math.round(c.x * 8)},${Math.round(c.z * 8)}`, d = c.distanceTo(eye), k = /^look ground stones (\d)/.exec(n)?.[1], q = k ? Math.min(1, Math.max(0, (d / [8, 18, 38, 78][k] - 0.72) / 0.28)) : 0, cover = i >= 0 && g.attributes.coverRank ? grass(n, d, g.attributes.coverRank.array[i]) : 1, fade = 1 - q * q * (3 - 2 * q), px = ok ? (hi - lo) * 540 * fade * cover : 0, e = now.get(key); if (e) { e.g.add(g.id); if (px > e.px) { e.px = px; e.n = n; } } else now.set(key, { n, px, d, fade, whole: ok ? (hi - lo) * 540 * d : 0, stone: !!k, x: cx, y: cy, in: ok && Math.abs(cx) < 0.94 && Math.abs(cy) < 0.94, g: new Set([g.id]), c: [c.x, c.y, c.z] }); };
    // figures: each by its own number, for they walk; as tall as a person of 1.7 m times its scale
    const people = new Map(); for (const o of here.keys()) { if (!o.isSkinnedMesh || o.userData.shadowProxy || /shadow-proxy/.test(`${o.name} ${o.material?.name}`)) continue; const c = new V().setFromMatrixPosition(o.matrixWorld), tall = 1.7 * Math.hypot(o.matrixWorld.elements[4], o.matrixWorld.elements[5], o.matrixWorld.elements[6]); c.y += tall / 2; const d = c.distanceTo(eye), w = v.copy(c).applyMatrix4(cam.matrixWorldInverse).z, q = c.clone().applyMatrix4(vp); people.set(o.id, { n: `figure ${nameOf(o)}`, px: w < 0 ? tall * 1304 / d : 0, d, x: q.x, y: q.y, in: w < 0 && Math.abs(q.x) < 0.94 && Math.abs(q.y) < 0.94, c: c.toArray() }); }
    T.people = Math.max(T.people ?? 0, [...people.values()].filter((e) => e.in).length);
    for (const o of here.keys()) { if (!o.isMesh || !o.geometry?.attributes?.position || o.isSkinnedMesh || o.isBatchedMesh || o.userData.shadowProxy || o.material?.name === 'shadow-proxy') continue; const n = nameOf(o);
      if (/sky|cloud|entity-terrain|soft ground|horizon|dome of stars|drifting|look ground (shade|tails)/i.test(n)) continue;
      if (o.isInstancedMesh) { const a = o.instanceMatrix.array; for (let i = 0; i < o.count; i++) { if (a[i * 16] === 0 && a[i * 16 + 5] === 0 && a[i * 16 + 10] === 0) continue; im.fromArray(a, i * 16); mw.multiplyMatrices(o.matrixWorld, im); put(o, mw, o.geometry, n, i); } } else put(o, o.matrixWorld, o.geometry, n); }
    if (!T.way) T.way = []; T.seen = now.size; T.eyes = [...(T.eyes ?? []), eye.toArray().map((q) => +q.toFixed(1))]; const R = G.renderer.domElement, pic = document.createElement('canvas'); pic.width = 1920; pic.height = 1080; pic.getContext('2d').drawImage(R, 0, 0, 1920, 1080);
    if (was) { const old = was.now, inside = (c, m) => { v.set(...c); const w = m.elements[3] * v.x + m.elements[7] * v.y + m.elements[11] * v.z + m.elements[15]; if (w <= 0.05) return false; v.applyMatrix4(m); return Math.abs(v.x) < 0.94 && Math.abs(v.y) < 0.94; };
      const note = (how, e, spot) => { const ev = { how, n: e.n, px: +e.px.toFixed(1), d: +e.d.toFixed(1), f: G.frame, eye: eye.toArray().map((q) => +q.toFixed(1)), c: e.c.map((q) => +q.toFixed(1)) }; T.events.push(ev); if (e.px < 10) return; const same = T.crops.filter((q) => q.n === e.n && q.how === how); if (same.length >= 2) { const low = same.reduce((p, q) => (q.px < p.px ? q : p)); if (low.px >= e.px) return; T.crops.splice(T.crops.indexOf(low), 1); }
        const X = Math.round((spot.x + 1) * 960), Y = Math.round((1 - spot.y) * 540), W2 = 640, H2 = 400, x = Math.max(0, Math.min(1920 - W2, X - W2 / 2)), y = Math.max(0, Math.min(1080 - H2, Y - H2 / 2)), k = document.createElement('canvas'); k.width = W2; k.height = H2 * 2 + 6; const g = k.getContext('2d'); g.drawImage(wasPic, x, y, W2, H2, 0, 0, W2, H2); g.drawImage(pic, x, y, W2, H2, 0, H2 + 6, W2, H2); g.strokeStyle = '#f0f'; for (const q of [0, H2 + 6]) g.strokeRect(X - x - e.px / 2 - 8, Y - y - e.px / 2 - 8 + q, e.px + 16, e.px + 16); T.crops.push({ ...ev, k }); };
      for (const [key, e] of now) { const o = old.get(key); if (!o) { if (e.in && inside(e.c, was.vp) && near(old, key) < 0) note('comes', e, e); } else if (e.in && o.in && e.px >= 4 && ![...e.g].some((id) => o.g.has(id))) note('changes shape', e, e); }
      // a stone that stood there and is larger now than coming nearer makes it: `px` = by how much
      for (const [key, e] of now) { const o = old.get(key); if (o && e.stone && o.stone && e.in && o.in && o.whole) { const by = (e.whole - o.whole) / e.d * e.fade; if (by > 2) note('grows', { ...e, px: by }, e); } }
      for (const [id, e] of people) if (!was.people.has(id) && e.in && inside(e.c, was.vp)) note('comes', e, e);
      for (const [id, e] of was.people) if (!people.has(id) && e.in && inside(e.c, vp)) note('goes', e, e);
      for (const [key, e] of old) if (!now.has(key) && e.in && inside(e.c, vp) && near(now, key) < 0) note('goes', e, e); }
    was = { now, vp, people }; wasPic = pic; if (T.samples % 15 === 2 && T.way.length < 4) T.way.push(pic);
  }
  /** A thing that moved a little is no new one. */
  const near = (map, key) => { const [x, z] = key.split(',').map(Number); for (let a = -3; a <= 3; a++) for (let b = -3; b <= 3; b++) if (map.has(`${x + a},${z + b}`)) return 1; return -1; };
  const nameOf = (o) => { const n = []; if (o.userData.part) n.push(o.userData.part); for (let p = o; p && n.length < 4; p = p.parent) if (p.name) n.push(String(p.name).slice(0, 50)); return n.join(' < '); };
  G.takeThings = async () => { const out = T.crops.sort((a, b) => b.px - a.px).map(({ k, ...e }) => ({ ...e, u: k.toDataURL('image/jpeg', 0.9) })), r = { events: T.events, samples: T.samples, seen: T.seen, people: T.people ?? 0, counts: T.counts ?? [], fps: T.fps, crops: out, eyes: T.eyes, spots: Object.entries(T.spots ?? {}).map(([n, k]) => [n, k.toDataURL('image/jpeg', 0.93)]), way: (T.way ?? []).map((c) => c.toDataURL('image/jpeg', 0.88)), look: window.__soulsLookNext?.on ?? window.__soulsLookNext?.state?.() ?? null }; T.way = []; T.eyes = []; T.spots = {}; T.gone = 0; T.people = 0; T.counts = []; T.events = []; T.crops = []; T.samples = 0; was = wasPic = null; return r; };
  function after() {
    const here = drawn, shade = casts; drawn = new Map(); casts = new Map(); if (!G.on || G.busy) return;
    if (T.every && G.live) { // the line at its true speed, on the ordinary page: a sample every quarter of a second, and the clock stands meanwhile
      const now = performance.now(); if (now - (T.last ?? 0) >= 250) { sample(here, window.__soulsEntity.camera); T.last = performance.now(); T.stood += T.last - now; G.t0 += T.last - now; }
      G.frame++; const t = (performance.now() - G.t0) / 1000 * G.line.speed / G.long; if (t >= 1) { G.on = false; T.fps = +(G.frame / (G.long / G.line.speed)).toFixed(1); G.finished?.(); return; } G.steps = 1001;
      // chosen spots: this picture and the one 0.75 m on, the same piece round a place of the world as `crops` shows
      const gone = (T.gone ?? 0) * G.long; (G.line.spots ?? []).forEach((s, i) => { for (const [n, at] of [[0, s.at - 0.75], [1, s.at]]) if (gone >= at && !(T.spots ??= {})[`${i}-${n}`]) { const cam = window.__soulsEntity.camera, v = cam.position.clone().fromArray(s.c).project(cam), k = document.createElement('canvas'); k.width = 640; k.height = 400; k.getContext('2d').drawImage(G.renderer.domElement, Math.max(0, Math.min(1280, (v.x + 1) * 960 - 320)), Math.max(0, Math.min(680, (1 - v.y) * 540 - 200)), 640, 400, 0, 0, 640, 400); T.spots[`${i}-${n}`] = k; } });
      T.gone = t; pin(t * 1000); return; }
    if (T.every) { const spot = (G.line.spots ?? []).findIndex((s) => Math.round(s.at / G.line.step) === G.frame);
      if (spot >= 0 || G.frame % T.every === 0) sample(here, window.__soulsEntity.camera);
      if (spot >= 0) { const st = [...was.now.values()].filter((e) => e.stone && e.in), n = (far, px) => st.filter((e) => e.d < far && e.px >= px).length; (T.spots ??= {})[`${spot}-whole`] = wasPic; (T.counts ??= []).push({ spot, eye: T.eyes.at(-1), near5: n(5, 1), near10: n(10, 1), over4px: n(1e9, 4), over10px: n(1e9, 10), all: n(1e9, 0.5) }); } if (++G.frame >= G.steps) { G.on = false; G.finished?.(); return; } pin(G.frame); return; }
    const cam = window.__soulsEntity.camera, R = G.renderer.domElement, c = big[turn ^= 1], prev = big[turn ^ 1]; c.getContext('2d').drawImage(R, 0, 0, 1920, 1080);
    const now = G.live ? 1 : luma(), L = lights();
    if (last && G.frame >= G.skip) {
      const d = G.live ? { all: 0, blobs: [] } : changed(last, now, reaches(cam, G.line.step), G.over), came = list(here.keys(), lastDrawn, cam), went = list(lastDrawn.keys(), here, cam), other = [...here].filter(([o, g]) => lastDrawn.has(o) && lastDrawn.get(o) !== g).map(([o]) => show(o, cam)).slice(0, 8);
      const sc = []; for (const [k, s] of shade) { const was = lastCasts.get(k); if (was) { const on = list(s, was, cam), off = list(was, s, cam); if (on.length || off.length) sc.push({ half: +k.right.toFixed(1), n: s.size, on, off }); } }
      const top = d.blobs[0], fresh = came.filter((o) => o.scr && o.scr[0] > 0 && o.scr[0] < 1920 && o.scr[1] > 0 && o.scr[1] < 1080 && o.d > o.r && !/Derived|soft ground|^road|entity-terrain/.test(o.n) && !went.some((w) => w.at && o.at && Math.hypot(...w.at.map((v, i) => v - o.at[i])) < Math.max(0.5, o.r * 0.5))), score = G.live ? fresh.reduce((s, o) => s + o.px * o.px, 0) : d.blobs.reduce((s, b) => s + b.area * b.by, 0);
      if (top || came.length || went.length || other.length || sc.length) { for (const b of d.blobs.slice(0, 4)) { b.was = inSquare(b.x + b.w / 2, b.y + b.h * 0.7, cam, lastLight?.[0]); b.is = inSquare(b.x + b.w / 2, b.y + b.h * 0.7, cam, L[0]); }
        const e = { f: G.frame, eye: cam.position.toArray().map((v) => +v.toFixed(2)), all: d.all, score, blobs: d.blobs, t: Math.round(performance.now() - G.t0), fresh, came, went, other, shadow: sc, sun: L.map(({ half, at }) => ({ half, at })), sunWas: lastLight?.map(({ half, at }) => ({ half, at })) }; G.events.push(e);
        // two pictures one after the other of the changes that weigh most, none within a second of a heavier one
        const kept = G.pics, close = kept.find((p) => Math.abs(p.f - G.frame) < 12); if (score > 3000 && (close ? score > close.score : kept.length < G.keep || score > Math.min(...kept.map((p) => p.score)))) { const p = { f: G.frame, score, a: null, b: null, wait: [] }; if (close) kept.splice(kept.indexOf(close), 1); else if (kept.length >= G.keep) kept.splice(kept.indexOf(kept.reduce((m, q) => (q.score < m.score ? q : m))), 1); kept.push(p); for (const [k, v] of [['a', prev], ['b', c]]) p.wait.push(new Promise((ok) => v.toBlob((x) => { p[k] = x; ok(); }, 'image/jpeg', 0.92))); } }
    }
    G.squares.push([G.frame, ...L.map((l) => l.half)]);
    last = now; lastDrawn = here; for (const [k, s] of shade) lastCasts.set(k, s); lastLight = L;
    if (G.live) { G.frame++; const t = (performance.now() - G.t0) / 1000 * G.line.speed / G.long; if (t >= 1) { G.on = false; G.finished?.(); return; } G.steps = 1001; pin(t * 1000); return; }
    if (++G.frame >= G.steps) { G.on = false; G.finished?.(); return; }
    pin(G.frame);
  }
  const mix = (a, b, t) => a.map((v, i) => v + (b[i] - v) * t);
  /** `above`: metres over the ground at the start and at the end, in place of the line's own heights. */
  const high = (p, t) => { const a = G.line.above; if (!a) return p; let y = 0; try { y = window.__soulsEntity.layer.model.terrain.sample(p[0], p[2]); } catch { /* no ground there */ } p[1] = (Number.isFinite(y) ? y : 0) + a[0] + (a[1] - a[0]) * t; G.ground = p[1] - (a[0] + (a[1] - a[0]) * t); return p; };
  /** The orbit target `ahead` metres along the line of sight, as when a visitor walks there. */
  const pin = (f) => { const t = G.steps > 1 ? f / (G.steps - 1) : 0, eye = high(mix(G.line.from, G.line.to, t), t), at = G.line.down ? G.line.to.map((v, i) => (i === 1 ? eye[1] - 10 * Math.tan(G.line.down * Math.PI / 180) : eye[i] + (v - G.line.from[i]) / Math.hypot(G.line.to[0] - G.line.from[0], G.line.to[2] - G.line.from[2]) * 10)) : mix(G.line.look, G.line.lookTo ?? G.line.look.map((v, i) => v + G.line.to[i] - G.line.from[i]), t), n = Math.hypot(...at.map((v, i) => v - eye[i])), ahead = G.line.ahead ?? 12; const to = at.map((v, i) => eye[i] + (v - eye[i]) / n * ahead); window.__shotCamera = { eye, at: to }; if (G.live) { const w = window.__soulsEntity; w.camera.position.fromArray(eye); w.controls.target.fromArray(to); w.controls.update?.(); } };
  /** A line to the figure of number `k`, by how far they stand from the camera now: from 45 m off, as seen from here, up to 3 m. */
  G.toFigure = (k) => { const cam = window.__soulsEntity.camera, V = cam.position.constructor, all = []; G.scene.traverse((o) => { if (o.isSkinnedMesh && o.userData && !o.userData.shadowProxy && !/shadow-proxy/.test(o.name)) { const p = new V().setFromMatrixPosition(o.matrixWorld); if (!all.some((q) => q.distanceTo(p) < 0.5)) all.push(p); } });
    all.sort((a, b) => a.distanceTo(cam.position) - b.distanceTo(cam.position)); const p = all[Math.min(k, all.length - 1)]; if (!p) return { n: 0 }; const x = cam.position.x - p.x, z = cam.position.z - p.z, n = Math.hypot(x, z) || 1, at = (m) => [p.x + x / n * m, 0, p.z + z / n * m]; return { n: all.length, from: at(45), to: at(3), look: [p.x, p.y + 1, p.z], lookTo: [p.x, p.y + 1, p.z] }; };
  G.place = (line, t = 0) => { G.line = line; G.steps = 1001; pin(Math.round(t * 1000)); };
  G.run = (line, o) => new Promise((ok) => { last = null; lastDrawn = null; lastCasts = new Map(); lastLight = null; Object.assign(G, { line, frame: 0, events: [], squares: [], pics: [], skip: 6, reach: 3, over: 9, keep: 10, ground: line.ground ?? 0, ...o, finished: ok, t0: performance.now() }); pin(0); G.on = true; });
  /** Pictures `from`..`from + n` of `all` along a line, each once for every width of the soft end (0: hard), at the same place and as good as the same moment. */
  G.ride = async (line, { from, n, all, rims }) => { const small = document.createElement('canvas'); small.width = 1280; small.height = 720; const out = []; Object.assign(G, { line, steps: all, ground: line.ground ?? 0 });
    for (let i = from; i < Math.min(all, from + n); i++) { pin(i); if (i === from) await frames(12); for (const r of rims) { globalThis.__rim = r > 0; globalThis.__rimWide = r; const d0 = G.draws, o0 = G.toOther; G.watch = true; await frames(3); small.getContext('2d').drawImage(await grab(), 0, 0, 1280, 720); const log0 = { drawnAt: G.drew.drawnAt, copiedAt: G.copiedAt }, u = small.toDataURL('image/jpeg', 0.9), v = own.toDataURL('image/jpeg', 0.9), w = window.__soulsEntity, a = window.__shotCamera?.eye;
      out.push({ i, r, u, v, log: { ...log0, t: Math.round(performance.now()), tick: w.depictedTick, eye: w.camera.position.toArray().map((v) => +v.toFixed(2)), asked: a?.map((v) => +v.toFixed(2)), lost: G.renderer.getContext().isContextLost(), draws: G.draws - d0, other: G.toOther - o0, canvas: G.drew.canvas } }); } } return { out, threw: G.threw, said: G.said.splice(0), long: G.long.splice(0), light: suns().map((l) => [l.shadow.camera.right, l.shadow.intensity]) }; };
  const url = (b) => new Promise((ok) => { const f = new FileReader(); f.onload = () => ok(f.result); f.readAsDataURL(b); });
  G.take = async () => { const out = []; for (const p of G.pics.sort((a, b) => a.f - b.f)) { await Promise.all(p.wait); out.push({ f: p.f, score: p.score, a: await url(p.a), b: await url(p.b) }); } return out; };
  const frames = (n) => new Promise((ok) => { const to = G.draws + n, look = () => (G.draws >= to ? ok() : raf(look)); look(); });
  const grab = async () => { const c = big[0]; await new Promise((ok) => { const b = G.draws, look = window.requestAnimationFrame; const go = () => look(() => { if (G.draws > b) { c.getContext('2d').drawImage(G.renderer.domElement, 0, 0, 1920, 1080); G.copiedAt = G.frameAt; ok(); } else go(); }); go(); }); return c; };
  /** The camera stands: the picture as it is, and with the sun's square as wide as it ever gets. What only the second has is missing today. */
  G.wide = async (line, t) => { G.place(line, t); G.ground = line.ground ?? 0; await frames(140); const shot = async () => { let ok; const p = new Promise((r) => { ok = r; }); snap = ok; return p; }; const a = await shot(); const sun = suns()[0], cam = sun.shadow.camera, was = { left: cam.left, right: cam.right, top: cam.top, bottom: cam.bottom }, r = sun.shadow.radius, nb = sun.shadow.normalBias; Object.assign(cam, { left: -160, right: 160, top: 160, bottom: -160 }); cam.updateProjectionMatrix(); sun.shadow.normalBias = 0.3125; sun.shadow.radius = 1.25; await frames(40); const b = await shot(); Object.assign(cam, was); cam.updateProjectionMatrix(); sun.shadow.radius = r; sun.shadow.normalBias = nb; await frames(10); return { half: was.right, eye: window.__shotCamera.eye.map((v) => +v.toFixed(1)), ...changed(a.l, b.l, new Uint8Array(H).fill(2), 9), a: a.url, b: b.url }; };
  /** A film from the card on: the first view for `wait` s, then the camera turns round on its place in `turn` s and stays. */
  G.film = async ({ look, wait = 4, turn = 1.4, all = 20 }) => { const w = window.__soulsEntity, eye = w.camera.position.toArray(), at = w.controls.target.toArray(), way = (p) => { const d = p.map((v, i) => v - eye[i]), n = Math.hypot(...d); return [Math.atan2(d[0], d[2]), Math.asin(d[1] / n)]; };
    const a = way(at), b = way(look); let round = b[0] - a[0]; while (round > Math.PI) round -= 2 * Math.PI; while (round < -Math.PI) round += 2 * Math.PI;
    const types = ['video/webm;codecs=vp8', 'video/webm'], kind = types.find((t) => MediaRecorder.isTypeSupported(t)), rec = new MediaRecorder(G.renderer.domElement.captureStream(30), { mimeType: kind, videoBitsPerSecond: 16_000_000 }), parts = []; rec.ondataavailable = (ev) => parts.push(ev.data); rec.start(500);
    const t0 = performance.now(), d0 = G.draws, late = []; let was = t0;
    await new Promise((ok) => { const step = () => { const now = performance.now(), t = (now - t0) / 1000; late.push(now - was); was = now; if (t >= all) return ok(); const k = Math.min(1, Math.max(0, (t - wait) / turn)), e = k * k * (3 - 2 * k), yaw = a[0] + round * e, up = a[1] + (b[1] - a[1]) * e;
      { const to = [eye[0] + 12 * Math.sin(yaw) * Math.cos(up), eye[1] + 12 * Math.sin(up), eye[2] + 12 * Math.cos(yaw) * Math.cos(up)]; window.__shotCamera = { eye, at: to }; w.camera.position.fromArray(eye); w.controls.target.fromArray(to); w.controls.update?.(); } raf(step); }; step(); });
    const pictures = G.draws - d0; await new Promise((ok) => { rec.onstop = ok; rec.stop(); }); window.__shotCamera = undefined; late.sort((p, q) => p - q);
    return { film: await url(new Blob(parts, { type: kind })), pictures, seconds: (performance.now() - t0) / 1000, longest: Math.round(late.at(-1)) }; };
  /** Plants of the first kit form: with `on` false they throw nothing, as before their mend. Says what throws a shadow of them. */
  G.plants = (on) => { let pools = 0, casters = 0, copies = 0, drawnTwice = 0; const kinds = {};
    G.scene.traverse((o) => { const inst = o.userData?.instancer; if (!inst) return;
      for (const p of inst.placed()) { const plant = p.meshes.some((m) => /^kit plant /.test(m.material?.name ?? '')) && p.def?.make?.args?.v !== 2; if (!plant || !p.slots.size) continue; pools++; copies += p.slots.size; let n = 0;
        for (const m of p.meshes) { m.userData.__cast ??= m.castShadow; m.castShadow = on && m.userData.__cast; if (m.castShadow) n++; }
        casters += n; kinds[p.def?.name] = [p.slots.size, n, p.meshes.map((m) => `${m.material.name}:${m.userData.undrawn ? 'covered' : ''}`).join()]; if (p.meshes.some((m) => m.userData.undrawn)) drawnTwice++; } });
    for (const l of suns()) l.userData.stillChanged = (l.userData.stillChanged ?? 0) + 1; return { pools, copies, casters, covered: drawnTwice, kinds }; };
  G.still = async () => { await frames(12); return (await grab()).toDataURL('image/jpeg', 0.93); }; G.sunNow = () => { const l = suns()[0], d = l.position.clone().sub(l.target.position).normalize(), sheets = []; G.scene.traverse((o) => { if (o.isMesh && /^(pitch|road) /.test(o.name)) sheets.push([o.name, o.castShadow]); }); return { degrees: +(Math.asin(d.y) * 180 / Math.PI).toFixed(1), to: [-d.x, -d.z].map((v) => +v.toFixed(2)), sheets: sheets.length, casting: sheets.filter((s) => s[1]).map((s) => s[0]).slice(0, 12) }; }; G.lightsNow = () => suns().map((l) => [l.shadow.camera.right, l.shadow.intensity, l.shadow.normalBias]);
  let snap = null; const tick = () => { raf(tick); }; tick();
  const orig = window.requestAnimationFrame; window.requestAnimationFrame = (cb) => orig((t) => { const b = G.draws; cb(t); if (snap && G.draws > b) { const s = snap; snap = null; s({ l: luma(), url: G.renderer.domElement.toDataURL('image/jpeg', 0.92) }); } });
})();
