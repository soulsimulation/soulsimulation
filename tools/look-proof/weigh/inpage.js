// Counts what a page hands to the graphics card, from outside the page: every WebGL2 call that makes, fills or frees
// a picture, a shape or a drawing surface. Runs before the page's own code. window.__weigh.report() gives the sums.
(() => {
  const P = WebGL2RenderingContext.prototype, GLs = new Map(), nativeGet = P.getParameter;
  const W = (window.__weigh = { seen: false, frames: 0, uploads: 0, uploadBytes: 0, peak: 0, card: 0 });
  const st = (gl) => { let s = GLs.get(gl); if (!s) GLs.set(gl, s = { tex: new Map(), buf: new Map(), rb: new Map(), unit: 0, bound: new Map(), bb: new Map(), rbo: null, vao: null, vaos: new Map(), prog: null, progs: new Map(), locs: new WeakMap() }); return s; };
  const grow = (o, n) => { W.card += n - (o.bytes || 0); o.bytes = n; if (W.card > W.peak) W.peak = W.card; };
  // bytes a point, by the card's inner format
  const B = { 0x8229: 1, 0x822B: 2, 0x8231: 1, 0x8051: 3, 0x8058: 4, 0x8C41: 3, 0x8C43: 4, 0x822D: 2, 0x822F: 4, 0x881B: 6, 0x881A: 8, 0x822E: 4, 0x8230: 8, 0x8815: 12, 0x8814: 16, 0x8C3A: 4, 0x8C3D: 4, 0x8059: 4, 0x81A5: 2, 0x81A6: 4, 0x8CAC: 4, 0x88F0: 4, 0x8CAD: 8, 0x8D7C: 4, 0x8D8E: 4, 0x8236: 4, 0x8D82: 16, 0x8D70: 16, 0x8D76: 8, 0x823A: 4, 0x1908: 4, 0x1907: 3, 0x1903: 1, 0x8233: 2, 0x8234: 2, 0x8232: 1, 0x8235: 4, 0x823B: 8, 0x823C: 8, 0x8D7D: 3, 0x8056: 2, 0x8057: 2, 0x8D62: 2, 0x1902: 4, 0x84F9: 4, 0x8D48: 1 };
  const blockB = (f) => (f === 0x83F0 || f === 0x83F1 || f === 0x8C4C || f === 0x8C4D || f === 0x9274 || f === 0x9275 || f === 0x8D64 || f === 0x9276 || f === 0x9277 || f === 0x9270 ? 0.5 : f === 0x8E8C || f === 0x8E8D || f === 0x83F2 || f === 0x83F3 || f === 0x9278 || f === 0x9279 || f === 0x93B0 || f === 0x93D0 ? 1 : 0);
  const per = (f) => B[f] ?? (blockB(f) || 4), size = (f, w, h, d, levels) => { let n = 0; for (let i = 0; i < levels; i++) n += Math.max(1, w >> i) * Math.max(1, h >> i) * d * per(f); return Math.round(n); };
  const base = (t) => (t >= 0x8515 && t <= 0x851A ? 0x8513 : t), full = (w, h) => 1 + Math.floor(Math.log2(Math.max(w, h, 1)));
  const at = (s, t) => { const o = s.bound.get(s.unit + '|' + base(t)); return o ? s.tex.get(o) : null; };
  const fnv = (u8, h = 0x811c9dc5) => { const n = u8.byteLength, step = n > 4e6 ? 7 : 1, u = (u8.byteOffset & 3) ? null : new Uint32Array(u8.buffer, u8.byteOffset, n >> 2); if (u) for (let i = 0; i < u.length; i += step) h = Math.imul(h ^ u[i], 0x01000193); else for (let i = 0; i < n; i += step) h = Math.imul(h ^ u8[i], 0x01000193); return (h >>> 0).toString(36) + ':' + n; };
  let small = null;
  const look = (im) => { try { const w = im.width || im.videoWidth, h = im.height || im.videoHeight; if (!w || im instanceof HTMLVideoElement) return null; small ??= new OffscreenCanvas(96, 48).getContext('2d', { willReadFrequently: true }); small.clearRect(0, 0, 96, 48); small.drawImage(im, 0, 0, 48, 48); small.drawImage(im, w >> 2, h >> 2, Math.min(48, w), Math.min(48, h), 48, 0, 48, 48); return fnv(new Uint8Array(small.getImageData(0, 0, 96, 48).data.buffer)) + `:${w}x${h}`; } catch { return null; } };
  const wrap = (name, before, after) => { const f = P[name]; if (!f) return; P[name] = function (...a) { let s; try { s = st(this); before?.(s, a, this); } catch (e) { W.err = String(e); } const r = f.apply(this, a); try { after?.(s, a, r, this); } catch (e) { W.err = String(e); } return r; }; };
  wrap('createTexture', null, (s, a, r) => s.tex.set(r, { id: s.tex.size, at: performance.now() }));
  wrap('deleteTexture', (s, [t]) => { const o = s.tex.get(t); if (o) { grow(o, 0); s.tex.delete(t); } });
  wrap('activeTexture', (s, [u]) => { s.unit = u - 0x84C0; });
  wrap('bindTexture', (s, [t, x]) => { s.bound.set(s.unit + '|' + t, x); const o = x && s.tex.get(x); if (o) o.target = t; });
  const alloc = (s, t, levels, f, w, h, d) => { const o = at(s, t); if (!o) return; Object.assign(o, { w, h, d, f, levels }); grow(o, size(f, w, h, d, levels)); };
  wrap('texStorage2D', (s, [t, l, f, w, h]) => alloc(s, t, l, f, w, h, base(t) === 0x8513 ? 6 : 1));
  wrap('texStorage3D', (s, [t, l, f, w, h, d]) => alloc(s, t, l, f, w, h, d));
  const filled = (s, t, src, level) => { const o = at(s, t); if (!o || level || !src) return; const isData = ArrayBuffer.isView(src); W.uploads++; W.uploadBytes += isData ? src.byteLength : (src.width * src.height * 4 || 0); o.fills = (o.fills || 0) + 1; if (o.fills > 6) { o.sig = null; o.changing = true; return; }
    const sig = isData ? fnv(new Uint8Array(src.buffer, src.byteOffset, src.byteLength)) : look(src); o.sig = base(t) === 0x8513 ? (o.sig || '') + sig : sig; o.src = isData ? 'data' : src.constructor.name; (o.kept ??= []).push(new WeakRef(isData ? src.buffer : src)); };
  wrap('texImage2D', (s, a) => { const [t, level, f] = a, src = a[a.length - 1], im = a.length < 9 ? src : null, w = im ? im.width || im.videoWidth : a[3], h = im ? im.height || im.videoHeight : a[4]; if (!level) { const ff = f === 0x1908 && a.length > 8 && a[7] === 0x1406 ? 0x8814 : f; alloc(s, t, 1, ff, w, h, base(t) === 0x8513 ? 6 : 1); } filled(s, t, typeof src === 'object' ? src : null, level); });
  wrap('texSubImage2D', (s, a) => { const src = a.find((x, i) => i > 5 && x && typeof x === 'object'); filled(s, a[0], src, a[1]); });
  wrap('texSubImage3D', (s, a) => { const src = a.find((x, i) => i > 7 && x && typeof x === 'object'); filled(s, a[0], src, a[1]); });
  wrap('compressedTexSubImage2D', (s, a) => { const src = a.find((x) => ArrayBuffer.isView(x)); filled(s, a[0], src, a[1]); });
  wrap('generateMipmap', (s, [t]) => { const o = at(s, t); if (o && o.w && o.levels === 1) { o.levels = full(o.w, o.h); grow(o, size(o.f, o.w, o.h, o.d, o.levels)); } });
  wrap('framebufferTexture2D', (s, a) => { const o = s.tex.get(a[3]); if (o) o.surface = true; });
  wrap('framebufferTextureLayer', (s, a) => { const o = s.tex.get(a[2]); if (o) o.surface = true; });
  wrap('createRenderbuffer', null, (s, a, r) => s.rb.set(r, {}));
  wrap('bindRenderbuffer', (s, a) => { s.rbo = a[1]; });
  wrap('renderbufferStorage', (s, [, f, w, h]) => { const o = s.rb.get(s.rbo); if (o) { Object.assign(o, { w, h, f, n: 1 }); grow(o, w * h * per(f)); } });
  wrap('renderbufferStorageMultisample', (s, [, n, f, w, h]) => { const o = s.rb.get(s.rbo); if (o) { Object.assign(o, { w, h, f, n }); grow(o, w * h * per(f) * Math.max(1, n)); } });
  wrap('deleteRenderbuffer', (s, [r]) => { const o = s.rb.get(r); if (o) { grow(o, 0); s.rb.delete(r); } });
  wrap('createBuffer', null, (s, a, r) => s.buf.set(r, { id: s.buf.size }));
  wrap('deleteBuffer', (s, [b]) => { const o = s.buf.get(b); if (o) { grow(o, 0); s.buf.delete(b); } });
  const V = (s) => { let v = s.vaos.get(s.vao); if (!v) s.vaos.set(s.vao, v = { attr: new Map(), index: null }); return v; };
  wrap('bindVertexArray', (s, [v]) => { s.vao = v; });
  wrap('deleteVertexArray', (s, [v]) => { s.vaos.delete(v); });
  wrap('bindBuffer', (s, [t, b]) => { s.bb.set(t, b); if (t === 0x8893) V(s).index = b; });
  wrap('bufferData', (s, a) => { const o = s.buf.get(s.bb.get(a[0])), d = a[1]; if (!o) return; o.fills = (o.fills || 0) + 1; o.target = a[0]; const v = ArrayBuffer.isView(d) ? d : d instanceof ArrayBuffer ? new Uint8Array(d) : null; grow(o, v ? v.byteLength : d || 0); if (!v) return; W.uploads++; W.uploadBytes += v.byteLength;
    o.kind = v.constructor.name; if (o.fills > 6) { o.sig = null; o.changing = true; return; } o.sig = fnv(new Uint8Array(v.buffer, v.byteOffset, v.byteLength)); o.kept = [new WeakRef(v.buffer)]; o.whole = v.buffer.byteLength;
    if (a[0] === 0x8893 && v instanceof Uint32Array) { let m = 0; for (let i = 0; i < v.length; i++) if (v[i] > m) m = v[i]; o.max = m; }
    if (v instanceof Float32Array) { let lo = Infinity, hi = -Infinity; for (let i = 0; i < v.length; i += 3) { const x = v[i]; if (x < lo) lo = x; if (x > hi) hi = x; } o.lo = lo; o.hi = hi; } });
  wrap('bufferSubData', (s, a) => { const o = s.buf.get(s.bb.get(a[0])), v = a[2]; if (o && v) { o.sub = (o.sub || 0) + 1; W.uploadBytes += a[4] ? a[4] * (v.BYTES_PER_ELEMENT || 1) : (v.byteLength || 0) - (a[3] || 0) * (v.BYTES_PER_ELEMENT || 1); } });
  wrap('useProgram', (s, [p]) => { s.prog = p; });
  const PR = (s, p) => { let o = s.progs.get(p); if (!o) s.progs.set(p, o = { attr: new Map(), sam: new Map(), types: new Map() }); return o; };
  wrap('getAttribLocation', null, (s, [p, n], r) => { PR(s, p).attr.set(r, n); });
  wrap('getActiveUniform', null, (s, [p], r) => { if (r) PR(s, p).types.set(r.name.replace('[0]', ''), r.type); });
  wrap('getUniformLocation', null, (s, [p, n], r) => { if (r) s.locs.set(r, { p, n: n.replace(/\[0\]$/, '') }); });
  const TGT = { 0x8B5E: 0x0DE1, 0x8B62: 0x0DE1, 0x8B60: 0x8513, 0x8DC5: 0x8513, 0x8B5F: 0x806F, 0x8DC1: 0x8C1A, 0x8DC4: 0x8C1A, 0x8DCA: 0x0DE1, 0x8DD2: 0x0DE1, 0x8DD7: 0x8C1A, 0x8DCF: 0x8C1A, 0x8DCB: 0x806F, 0x8DD3: 0x806F };
  const sampler = (s, loc, units) => { const l = loc && s.locs.get(loc); if (!l) return; const p = PR(s, l.p), t = TGT[p.types.get(l.n)]; if (t) p.sam.set(l.n, { t, units: [...units] }); };
  wrap('uniform1i', (s, [l, v]) => sampler(s, l, [v])); wrap('uniform1iv', (s, [l, v]) => sampler(s, l, v));
  const pointer = (s, i, n, type, norm, stride) => { const b = s.buf.get(s.bb.get(0x8892)); V(s).attr.set(i, s.bb.get(0x8892)); if (!b) return; const nm = s.prog && PR(s, s.prog).attr.get(i); if (nm) (b.names ??= new Set()).add(nm); b.n = n; b.type = type; b.stride = stride; };
  wrap('vertexAttribPointer', (s, [i, n, t, m, st]) => pointer(s, i, n, t, m, st)); wrap('vertexAttribIPointer', (s, [i, n, t, st]) => pointer(s, i, n, t, false, st));
  const drawn = (tris) => (s, a) => { W.draws = (W.draws || 0) + 1; W.tris = (W.tris || 0) + tris(a); if (!W.seen || !s.prog) return; const v = V(s); for (const b of v.attr.values()) { const o = s.buf.get(b); if (o) o.seen = true; } const ix = s.buf.get(v.index); if (ix) ix.seen = true; for (const { t, units } of PR(s, s.prog).sam.values()) for (const u of units) { const o = s.tex.get(s.bound.get(u + '|' + t)); if (o) o.seen = true; } };
  wrap('drawElements', drawn((a) => (a[0] === 4 ? a[1] / 3 : 0))); wrap('drawArrays', drawn((a) => (a[0] === 4 ? a[2] / 3 : 0)));
  wrap('drawElementsInstanced', drawn((a) => (a[0] === 4 ? (a[1] / 3) * a[4] : 0))); wrap('drawArraysInstanced', drawn((a) => (a[0] === 4 ? (a[2] / 3) * a[3] : 0)));
  const tick = () => { W.frames++; requestAnimationFrame(tick); }; requestAnimationFrame(tick);

  const add = (o, k, b, n = 1) => { const x = (o[k] ??= { n: 0, MB: 0 }); x.n += n; x.MB += b / 1e6; };
  const dups = (list) => { const by = new Map(); for (const o of list) if (o.sig && o.bytes > 1000) { const k = `${o.sig}|${o.w}x${o.h}|${o.f}|${o.target}`; (by.get(k) ?? by.set(k, []).get(k)).push(o); } const twice = [...by.values()].filter((l) => l.length > 1); return { groups: twice.length, extra: twice.reduce((n, l) => n + l.length - 1, 0), extraMB: twice.reduce((n, l) => n + l.slice(1).reduce((m, o) => m + o.bytes, 0), 0) / 1e6, largest: twice.map((l) => ({ times: l.length, MB: +(l[0].bytes / 1e6).toFixed(2), what: l[0].w ? `${l[0].w}x${l[0].h} ${l[0].src}` : `${l[0].kind} ${[...(l[0].names ?? [])]}` })).sort((a, b) => b.MB * (b.times - 1) - a.MB * (a.times - 1)).slice(0, 12) }; };
  // Which things hold the pictures that no draw of this view used: by thing, with its distance and why it is not drawn.
  W.unseen = () => { const e = window.__soulsEntity, r = e?.renderer, by = new Map(), done = new Set(); if (!r) return null;
    const s = GLs.get(r.getContext()), eye = e.camera.position, all = { n: 0, MB: 0, found: 0 }; for (const o of s.tex.values()) if (o.bytes && !o.surface && !o.seen) { all.n++; all.MB += o.bytes / 1e6; }
    const level = new Map(), things = new Map(); for (const [id, d] of e.layer?.drawn ?? []) if (d?.obj) things.set(d.obj, id);
    const visit = (o, own, shown) => { const id = things.get(o); if (id) own = { id, obj: o }; shown &&= o.visible; const lod = o.name === 'lod0' || o.name === 'lod1' ? o.name : own?.lod; if (own && lod !== own.lod) own = { ...own, lod, on: o.visible };
      for (const m of o.material ? [o.material].flat() : []) for (const [slot, t] of Object.entries(m)) { if (!t?.isTexture) continue; const c = s.tex.get(r.properties.get(t).__webglTexture); if (!c || c.surface) continue; { const l = level.get(c) ?? level.set(c, { MB: c.bytes / 1e6, lod: own?.lod ?? 'none', on: false }).get(c); l.on ||= own?.lod ? own.on : true; } if (c.seen) continue;
        const first = !done.has(c); done.add(c); if (first) { all.found += c.bytes / 1e6; } const k = own ? own.id : 'no thing: ' + (o.name || o.parent?.name || o.type), x = by.get(k) ?? by.set(k, { MB: 0, n: 0, slots: {}, shown: false }).get(k); x.shown ||= shown; if (!first) continue;
        x.MB += c.bytes / 1e6; x.n++; x.slots[slot + ' ' + c.w] = (x.slots[slot + ' ' + c.w] ?? 0) + 1; if (own && !x.far) { x.far = +own.obj.getWorldPosition(eye.clone()).distanceTo(eye).toFixed(1); x.name = own.obj.name || own.obj.userData?.ref || own.obj.userData?.kind || ''; } }
      for (const c of o.children) visit(c, own, shown); };
    visit(e.scene, null, true); const levels = {}; for (const l of level.values()) { const k = `${l.lod} ${l.on ? 'on' : 'switched off'}`, x = (levels[k] ??= { n: 0, MB: 0 }); x.n++; x.MB += l.MB; } return { all, levels, things: [...by].map(([id, x]) => ({ id, ...x, MB: +x.MB.toFixed(1) })).sort((a, b) => b.MB - a.MB).slice(0, 150) }; };
  // What every thing or named part of the scene holds, on the card and in the page: its shapes and its materials' pictures, each counted once.
  W.items = () => { const e = window.__soulsEntity, r = e?.renderer; if (!r) return null; const s = GLs.get(r.getContext()), things = new Map(), by = new Map(), one = [], done = new Set(), seenTex = new Set(); for (const [id, d] of e.layer?.drawn ?? []) if (d?.obj) things.set(d.obj, id);
    const into = (key, o) => by.get(key) ?? by.set(key, { key, example: o.name || o.type, objects: 0, shapes: 0, pictures: 0, pageShapes: 0, pagePictures: 0, points: 0 }).get(key);
    const visit = (o, path) => { const id = things.get(o); if (id) path = [`thing ${id} ${o.name || o.userData?.ref || ''}`]; else if (o.name && path.length < 4 && !path[0]?.startsWith('thing')) path = [...path, o.name]; const key = path.join(' > ') || o.type, x = into(key, o); if (o.geometry) x.objects++;
      const buf = (a, n) => { const d = a?.isInterleavedBufferAttribute ? a.data : a; if (!d || done.has(d)) return; done.add(d); const bpe = d.array?.BYTES_PER_ELEMENT ?? 4, page = d.array?.byteLength ?? 0, card = Math.max(page, (d.count ?? 0) * (d.stride ?? d.itemSize ?? 1) * bpe); x.shapes += card / 1e6; x.pageShapes += page / 1e6; if (card > 4e5) one.push({ MB: card / 1e6, page: page / 1e6, what: 'shape ' + n, type: d.array?.constructor.name, count: d.count, key, name: o.name || o.type, instances: o.count }); };
      const g = o.geometry; if (g && !done.has(g)) { done.add(g); x.points += g.attributes?.position?.count ?? 0; for (const [n, a] of Object.entries(g.attributes ?? {})) buf(a, n); if (g.index) buf(g.index, 'corner list'); for (const l of Object.values(g.morphAttributes ?? {})) for (const a of l) buf(a, 'morph'); } if (o.instanceMatrix) buf(o.instanceMatrix, 'places of copies'); if (o.instanceColor) buf(o.instanceColor, 'colours of copies');
      const tex = (t, slot) => { if (!t?.isTexture) return; const c = s.tex.get(r.properties.get(t).__webglTexture), im = t.source?.data; if (im && !done.has(t.source)) { done.add(t.source); const b = im instanceof ImageBitmap ? im.width * im.height * 4 : im.data?.byteLength ?? 0; x.pagePictures += b / 1e6; } if (!c || seenTex.has(c)) return; seenTex.add(c); x.pictures += c.bytes / 1e6; if (c.bytes > 4e5) one.push({ MB: c.bytes / 1e6, what: 'picture ' + slot, size: `${c.w}x${c.h}${c.d > 1 ? 'x' + c.d : ''}`, f: c.f?.toString(16), levels: c.levels, key, name: o.name || o.type, surface: !!c.surface }); };
      for (const m of o.material ? [o.material].flat() : []) { for (const [k, t] of Object.entries(m)) tex(t, k); for (const [k, u] of Object.entries(r.properties.get(m)?.uniforms ?? m.uniforms ?? {})) for (const t of [u?.value].flat()) tex(t, 'uniform ' + k); }
      for (const c of o.children) visit(c, path); };
    visit(e.scene, []); const rest = [...s.tex.values()].filter((c) => c.bytes && !seenTex.has(c)).sort((a, b) => b.bytes - a.bytes).slice(0, 40).map((c) => ({ MB: c.bytes / 1e6, size: `${c.w}x${c.h}${c.d > 1 ? 'x' + c.d : ''}`, f: c.f?.toString(16), levels: c.levels, surface: !!c.surface, src: c.src }));
    const total = (x) => x.shapes + x.pictures + x.pageShapes + x.pagePictures, groups = [...by.values()], sum = (k) => groups.reduce((n, x) => n + x[k], 0); return { sums: { shapes: sum('shapes'), pictures: sum('pictures'), pageShapes: sum('pageShapes'), pagePictures: sum('pagePictures') }, groups: groups.sort((a, b) => total(b) - total(a)).slice(0, 120), one: one.sort((a, b) => b.MB - a.MB).slice(0, 80), rest }; };
  // forget what was drawn so far: from here on "seen" means seen from now
  W.fresh = () => { for (const s of GLs.values()) for (const m of [s.tex, s.buf]) for (const o of m.values()) o.seen = false; W.seen = true; };
  W.report = () => { const out = []; for (const [gl, s] of GLs) {
    const tex = [...s.tex.values()].filter((o) => o.bytes), pics = tex.filter((o) => !o.surface), buf = [...s.buf.values()].filter((o) => o.bytes), r = { canvas: `${gl.canvas?.width}x${gl.canvas?.height}`, pictures: {}, surfaces: {}, shapes: {}, bySize: {}, formats: {} };
    if (!tex.length && !buf.length) continue;
    for (const o of pics) { add(r.pictures, 'all', o.bytes); add(r.pictures, o.seen ? 'used in this view' : 'not used in this view', o.bytes); add(r.bySize, `${o.w}x${o.h}${o.d > 1 ? 'x' + o.d : ''}`, o.bytes); add(r.formats, `${o.f?.toString(16)} ${o.src ?? 'empty'}`, o.bytes); }
    for (const o of tex.filter((o) => o.surface)) add(r.surfaces, `${o.w}x${o.h}${o.d > 1 ? 'x' + o.d : ''} ${o.f?.toString(16)}`, o.bytes);
    for (const o of s.rb.values()) if (o.bytes) add(r.surfaces, `buffer ${o.w}x${o.h} ${o.f.toString(16)} x${o.n}`, o.bytes);
    for (const o of buf) { add(r.shapes, 'all', o.bytes); add(r.shapes, o.seen ? 'used in this view' : 'not used in this view', o.bytes); add(r.shapes, o.target === 0x8893 ? `index ${o.kind}` : `${[...(o.names ?? ['?'])].sort().join('/')} ${o.kind ?? 'empty'}${o.n ? 'x' + o.n : ''}`, o.bytes); if (o.max !== undefined && o.max < 65536) add(r.shapes, '-> index 32 that fits 16', o.bytes); }
    r.equalPictures = dups(pics); r.equalShapes = dups(buf);
    // the page's own copies still alive (run after a garbage collection)
    const alive = new Set(); let bitmaps = 0, bitmapN = 0, el = 0; for (const o of [...pics, ...buf]) for (const k of o.kept ?? []) { const x = k.deref(); if (!x || alive.has(x)) continue; alive.add(x); if (!(x instanceof ArrayBuffer)) { const b = (x.width || 0) * (x.height || 0) * 4; if (x instanceof ImageBitmap) { bitmaps += b; if (b) bitmapN++; } else el += b; } }
    const bufs = [...alive].filter((x) => x instanceof ArrayBuffer); r.kept = { shapesAndDataMB: bufs.reduce((n, x) => n + x.byteLength, 0) / 1e6, arrays: bufs.length, bitmapsMB: bitmaps / 1e6, bitmaps: bitmapN, otherImagesMB: el / 1e6 };
    const shapeBytes = buf.reduce((n, o) => n + (o.kept?.[0]?.deref() ? o.bytes : 0), 0); r.kept.ofShapesOnCardMB = shapeBytes / 1e6; r.programs = s.progs.size; out.push(r); }
    return { contexts: out, cardMB: W.card / 1e6, peakMB: W.peak / 1e6, uploads: W.uploads, uploadMB: W.uploadBytes / 1e6, draws: W.draws, err: W.err }; };
})();
