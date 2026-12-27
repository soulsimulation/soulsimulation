(() => {
  const P = window.__h = { frames: [], long: [], tasks: [], stand: [], gl: {}, programs: 0, marks: [], t0: performance.now() };
  try { performance.setResourceTimingBufferSize(20000); } catch {}
  try { new PerformanceObserver((l) => { for (const e of l.getEntries()) P.tasks.push([Math.round(e.startTime), Math.round(e.duration)]); }).observe({ type: 'longtask', buffered: true }); } catch {}
  let cur = {};
  const size = (a) => { for (let i = a.length - 1; i >= 0; i--) { const v = a[i]; if (ArrayBuffer.isView(v)) return v.byteLength; if (v instanceof ArrayBuffer) return v.byteLength; if (v && v.width && v.height && typeof v !== 'number') return v.width * v.height * 4; } return 0; };
  const proto = WebGL2RenderingContext.prototype;
  for (const k of Object.getOwnPropertyNames(proto)) {
    let f; try { f = proto[k]; } catch { continue; } if (typeof f !== 'function' || k === 'constructor') continue;
    const up = /^(tex|compressedTex|buffer|generateMipmap)/.test(k);
    proto[k] = function (...a) { const t = performance.now(); try { return f.apply(this, a); } finally { const d = performance.now() - t, c = (cur[k] ??= [0, 0, 0, 0]); c[0]++; c[1] += d; if (d > c[3]) c[3] = d; if (up) c[2] += size(a); if (k === 'linkProgram') { P.programs++; (P.linkedAt ??= []).push(Math.round(t)); } } };
  }
  // every visit is a first one: a number in each program that no visit before had, or the system's own store of finished programs answers
  const salt = (1 + Math.random()).toFixed(12), src = proto.shaderSource, link = proto.linkProgram, ask = proto.getProgramParameter, attach = proto.attachShader, texts = new WeakMap(), made = new WeakMap(); P.blocked = [];
  proto.shaderSource = function (sh, text) { const e = text.lastIndexOf('}'), out = /gl_Position/.test(text) ? `gl_Position.x += ${salt}e-20;` : /gl_FragColor/.test(text) ? `gl_FragColor.r += ${salt}e-20;` : ''; if (window.__cold !== false && e > 0 && out) text = text.slice(0, e) + out + text.slice(e); texts.set(sh, text); return src.call(this, sh, text); };
  proto.attachShader = function (p, sh) { const m = made.get(p) ?? {}; m.name = [m.name, /SHADER_NAME (.*)/.exec(texts.get(sh) ?? '')?.[1]].filter(Boolean)[0]; const d = [...(texts.get(sh) ?? '').matchAll(/#define (USE_\w+|FLAT_SHADED|NUM_\w+ \d+)/g)].map((x) => x[1]); m.defs = [...new Set([...(m.defs ?? []), ...d])]; m.size = (m.size ?? 0) + (texts.get(sh) ?? '').length; made.set(p, m); return attach.call(this, p, sh); };
  proto.linkProgram = function (p) { const m = made.get(p); if (m) m.t = performance.now(); return link.call(this, p); };
  proto.getProgramParameter = function (p, what) { const t = performance.now(), r = ask.call(this, p, what), d = performance.now() - t; if (d > 15) { const m = made.get(p) ?? {}; P.blocked.push([Math.round(t), Math.round(d), m.name, Math.round(t - (m.t ?? 0)), what, m.size, m.defs?.join(' '), P.drawing?.()]); } return r; };
  // whose draw it was: the names from the drawn thing up to the scene
  const watchDraws = (R) => { const own = R.renderBufferDirect; let o = null, sh = false, mat = null; R.renderBufferDirect = function (c, sc, g, m, ob, gr) { o = ob; sh = !sc; mat = m; try { return own.call(this, c, sc, g, m, ob, gr); } finally { o = null; } }; P.drawing = () => { if (!o) return 'no draw'; const a = []; for (let q = o; q && a.length < 7; q = q.parent) a.push(q.name || q.type); return `${sh ? 'shadow ' : ''}${mat?.type}:${mat?.name ?? ''} ${a.join('<')} ${JSON.stringify(Object.keys(o.userData)).slice(0, 80)}`; }; };
  P.squares = []; P.waits = 0; let had = new Set(); let prev = 0, cam = null, lastStand = '';
  const cuts = P.cuts = [];
  const tick = (t) => {
    requestAnimationFrame(tick);
    const now = performance.now(), dt = prev ? now - prev : 0; prev = now;
    const w = window.__soulsEntity; if (w?.renderer && !P.drawing) watchDraws(w.renderer); const c = w?.camera?.position, S = w?.scene ?? w?.layer?.group?.parent;
    let moved = 0; if (c) { if (cam) moved = Math.hypot(c.x - cam[0], c.y - cam[1], c.z - cam[2]); cam = [c.x, c.y, c.z]; if (moved > 8) cuts.push([Math.round(now), cam.map((v) => Math.round(v)), Math.round(moved)]); }
    P.frames.push([Math.round(now), Math.round(dt * 10) / 10]); if (c && P.frames.length % 30 === 0) (P.where ??= []).push([Math.round(now), Math.round(c.x), Math.round(c.y), Math.round(c.z)]);
    const L = w?.layer, real = L?.sectors; if (real?.has) { for (const k of real.keys()) if (!had.has(k)) P.squares.push([Math.round(now), k, L.land?.rough?.(k) ? 1 : 0]); for (const k of had) if (!real.has(k)) P.squares.push([Math.round(now), k, -1]); had = new Set(real.keys()); if (L.groundMade?.size) P.waits++; }
    if (dt > 60) { const gl = Object.entries(cur).filter(([, v]) => v[1] > 2 || v[2] > 200000).sort((a, b) => b[1][1] - a[1][1]).slice(0, 12).map(([k, v]) => [k, v[0], Math.round(v[1] * 10) / 10, v[2], Math.round(v[3] * 10) / 10]); P.long.push({ t: Math.round(now), dt: Math.round(dt), gl, glMs: Math.round(Object.values(cur).reduce((n, v) => n + v[1], 0)), cam: cam?.map((v) => Math.round(v)), moved: Math.round(moved), calls: w?.renderer?.info?.render?.calls, geos: w?.renderer?.info?.memory?.geometries, texs: w?.renderer?.info?.memory?.textures, progs: w?.renderer?.info?.programs?.length }); }
    for (const [k, v] of Object.entries(cur)) { const g = (P.gl[k] ??= [0, 0, 0]); g[0] += v[0]; g[1] += v[1]; g[2] += v[2]; } cur = {};
    if (P.frames.length % 10 === 0 && w) { try { const root = S ?? w.layer?.root?.parent; let caps = 0, skinned = 0; root?.traverse?.((o) => { if (o.isMesh && o.geometry?.type === 'CapsuleGeometry' && o.visible) caps++; if (o.isSkinnedMesh && o.visible) skinned++; }); const s = `${caps}/${skinned}`; if (s !== lastStand) { lastStand = s; P.stand.push([Math.round(now), caps, skinned]); } } catch (e) { P.standError = String(e); } }
  };
  requestAnimationFrame(tick);
  P.report = () => ({ ...P, marks: performance.getEntriesByType('mark').map((m) => [m.name, Math.round(m.startTime)]), report: undefined,
    paint: performance.getEntriesByType('paint').map((e) => [e.name, Math.round(e.startTime)]),
    resources: performance.getEntriesByType('resource').map((e) => [e.name.replace(location.origin, ''), Math.round(e.startTime), Math.round(e.responseEnd), Math.round((e.encodedBodySize || 0) / 1024), e.initiatorType]), keys: Object.keys(window.__soulsEntity ?? {}) });
})();
