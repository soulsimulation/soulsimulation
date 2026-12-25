// In the page, before its scripts (#10581): what goes to the card, what waits for shaders, what the workers do, when each result is there. Nothing of the page is changed; without this file it knows nothing of it.
(() => {
  if (window.top !== window || !/^https?:$/.test(location.protocol) || location.pathname.endsWith('/__blank')) return;
  const now = () => performance.now(), F = window.__first = { origin: performance.timeOrigin, card: {}, sent: [], workers: [], there: {}, states: [], long: [], pictures: [], shapes: { texture: 0, buffer: 0 }, programs: 0, kinds: 0 };
  const G = WebGL2RenderingContext.prototype, salt = window.__firstSalt, kinds = new WeakMap(), texts = new Set();
  const add = (k, t) => { const ms = now() - t; F.card[k] = (F.card[k] ?? 0) + ms; if (ms > 4) F.sent.push([Math.round(t), +ms.toFixed(1), k]); };
  const wrap = (name, kind, bytes) => { const own = G[name]; G[name] = function (...a) { const t = now(); try { return own.apply(this, a); } finally { add(kind, t); if (bytes) F.shapes[bytes[0]] += bytes[1](a) || 0; } }; };
  { const own = G.createShader; G.createShader = function (k) { const s = own.call(this, k); if (s) kinds.set(s, k); return s; }; }
  // a first visit: every program gets a line the machine has never seen (the same line all through one run, so that the visits after it are repeat visits)
  { const own = G.shaderSource; G.shaderSource = function (s, src) { const t = now(); if (!texts.has(src)) { texts.add(src); F.kinds++; }
    const frag = kinds.get(s) === 0x8B30, at = src.lastIndexOf('void main('), b = src.indexOf('{', at) + 1; if (salt && at > 0 && (frag || src.includes('#version 300 es'))) src = `${src.slice(0, b)}\n${frag ? `if ( gl_FragCoord.x == -${salt} ) discard;` : `if ( float( gl_VertexID ) == -${salt} ) { gl_Position = vec4( 0.0 ); return; }`}\n${src.slice(b)}`; own.call(this, s, src); add('shader text', t); }; }
  wrap('compileShader', 'shader asked for'); { const own = G.linkProgram; G.linkProgram = function (p) { F.programs++; const t = now(); own.call(this, p); add('shader asked for', t); }; }
  { const own = G.getProgramParameter; G.getProgramParameter = function (p, k) { const t = now(), v = own.call(this, p, k); add(k === 0x91B1 ? 'shader: is it ready' : 'shader waited for', t); return v; }; }
  for (const k of ['getProgramInfoLog', 'getShaderInfoLog', 'getShaderParameter', 'getUniformLocation', 'getActiveUniform', 'getAttribLocation', 'getActiveAttrib']) wrap(k, 'shader waited for');
  // a piece of a large array is counted as the piece: its width, height and depth, not the array it lies in
  const parts = { 0x1908: 4, 0x8D99: 4, 0x1907: 3, 0x8D98: 3, 0x8227: 2, 0x8228: 2 }, packed = new Set([0x8C3B, 0x8C3E, 0x8368, 0x8033, 0x8034, 0x8363, 0x84FA]), dims = { texImage2D: [3, 4, 0, 6], texSubImage2D: [4, 5, 0, 6], texImage3D: [3, 4, 5, 7], texSubImage3D: [5, 6, 7, 8] };
  const size = (k) => (a) => { const v = a.find((x) => x && typeof x === 'object' && (ArrayBuffer.isView(x) || x.width)); if (!v) return 0; if (!ArrayBuffer.isView(v)) return v.width * v.height * 4; const d = dims[k]; return d ? Math.min(v.byteLength, a[d[0]] * a[d[1]] * (d[2] ? a[d[2]] : 1) * v.BYTES_PER_ELEMENT * (packed.has(a[d[3] + 1]) ? 1 : parts[a[d[3]]] ?? 1)) : v.byteLength; };
  for (const k of ['texImage2D', 'texSubImage2D', 'texImage3D', 'texSubImage3D', 'compressedTexImage2D', 'compressedTexSubImage2D']) wrap(k, 'pictures sent', ['texture', size(k)]);
  wrap('generateMipmap', 'pictures sent'); wrap('texStorage2D', 'pictures sent');
  const piece = (v, from = 0, length = 0) => !v || typeof v === 'number' ? 0 : length ? length * (v.BYTES_PER_ELEMENT ?? 1) : v.byteLength - from * (v.BYTES_PER_ELEMENT ?? 1);
  wrap('bufferData', 'shapes sent', ['buffer', (a) => piece(a[1], a[3], a[4])]); wrap('bufferSubData', 'shapes sent', ['buffer', (a) => piece(a[2], a[3], a[4])]);
  for (const k of ['readPixels', 'getBufferSubData', 'finish', 'clientWaitSync', 'getSyncParameter']) wrap(k, 'read back');
  for (const k of ['drawElements', 'drawArrays', 'drawElementsInstanced', 'drawArraysInstanced', 'drawRangeElements']) wrap(k, 'draw calls');
  { const own = G.getExtension; G.getExtension = function (n) { const e = own.call(this, n); if (e && /multi_draw/i.test(n) && !e.__first) { e.__first = 1; for (const k of Object.keys(Object.getPrototypeOf(e))) if (typeof e[k] === 'function') { const f = e[k]; e[k] = function (...a) { const t = now(); f.apply(e, a); add('draw calls', t); }; } } return e; }; }
  // only on the visit that counts: what goes to the card, or to a worker, a second time with the very same content
  const twice = window.__firstCount ? F.twice = { programs: new Map(), textures: new Map(), vertex: new Map(), fragment: new Map(), asks: new Map() } : null;
  if (twice) {
    const hash = (v) => { const b = ArrayBuffer.isView(v) ? new Uint8Array(v.buffer, v.byteOffset, v.byteLength) : new Uint8Array(v), w = b.byteOffset % 4 ? null : new Uint32Array(b.buffer, b.byteOffset, b.byteLength >> 2); let h = 0x811c9dc5 ^ b.byteLength, k = 0x9e3779b9; if (w) for (let i = 0; i < w.length; i++) { h = Math.imul(h ^ w[i], 16777619); k = Math.imul(k + w[i], 0x85ebca6b) ^ (k >>> 13); } else for (let i = 0; i < b.length; i++) h = Math.imul(h ^ b[i], 16777619); return `${b.byteLength}:${h >>> 0}:${k >>> 0}`; };
    const put = (kind, key, bytes, what) => { const had = twice[kind].get(key); if (had) had.n++; else twice[kind].set(key, { n: 1, bytes, what }); }, stack = () => (new Error().stack ?? '').split('\n').slice(3, 9).map((l) => /([\w-]+\.js):(\d+):(\d+)/.exec(l)?.slice(1, 4).join(':')).filter(Boolean).join(' '), images = new WeakMap(); let pictures = 0;
    const texts = new WeakMap(), parts = new WeakMap(); { const own = G.shaderSource; G.shaderSource = function (s, t) { texts.set(s, t); own.call(this, s, t); }; } { const own = G.attachShader; G.attachShader = function (p, s) { parts.set(p, [...(parts.get(p) ?? []), texts.get(s)]); own.call(this, p, s); }; }
    { const own = G.linkProgram; G.linkProgram = function (p) { const all = (parts.get(p) ?? []).join('\u0000'); (parts.get(p) ?? []).forEach((t, i) => put(i ? 'fragment' : 'vertex', t, t.length, /#define SHADER_NAME (\S+)/.exec(t)?.[1] ?? '')); put('programs', all, all.length, `${/#define SHADER_NAME (\S+)/.exec(all)?.[1] ?? ''} ${/#define SHADER_TYPE (\S+)/.exec(all)?.[1] ?? ''}`); own.call(this, p); }; }
    for (const k of ['texImage2D', 'texSubImage2D', 'texSubImage3D', 'compressedTexImage2D', 'compressedTexSubImage2D']) { const own = G[k]; G[k] = function (...a) { const v = a.find((x) => x && typeof x === 'object' && (ArrayBuffer.isView(x) || x.width)); if (v) { if (ArrayBuffer.isView(v)) { if (v.byteLength > 4096) put('textures', hash(v), size(k)(a), stack()); } else { if (!images.has(v)) images.set(v, ++pictures); put('textures', `picture ${images.get(v)}`, v.width * v.height * 4, `${v.constructor.name} ${v.width}x${v.height} ${stack()}`); } } return own.apply(this, a); }; }
    twice.ask = (name, m) => { const seen = [], go = (x) => { if (ArrayBuffer.isView(x) || x instanceof ArrayBuffer) seen.push(hash(x)); else if (x && typeof x === 'object') for (const [k, y] of Object.entries(x)) { if (k !== 'id') { seen.push(k); go(y); } } else seen.push(String(x)); }; try { go(m); put('asks', `${name}|${seen.join()}`, 0, name); } catch { /* not counted */ } };
    F.told = () => Object.fromEntries(['programs', 'vertex', 'fragment', 'textures', 'asks'].map((k) => { const all = [...twice[k].values()], more = all.filter((x) => x.n > 1); return [k, { sent: all.reduce((n, x) => n + x.n, 0), kinds: all.length, bytes: all.reduce((n, x) => n + x.n * x.bytes, 0), again: more.reduce((n, x) => n + (x.n - 1) * x.bytes, 0), most: more.sort((a, b) => (b.n - 1) * (b.bytes || 1) - (a.n - 1) * (a.bytes || 1)).slice(0, 14) }]; }));
  }
  // workers: from the question to the answer
  const Own = window.Worker; let count = 0; if (Own) window.Worker = class extends Own {
    constructor(url, o) { super(url, o); const name = `${++count} ${String(url).split('/').pop().slice(0, 40)}`, me = { name, began: Math.round(now()), asked: 0, answered: 0, busy: 0, first: null, last: null }; let open = 0, from = 0; F.workers.push(me);
      const post = super.postMessage.bind(this); this.postMessage = (...a) => { twice?.ask(String(url).split('/').pop().replace(/-[\w-]{8}\.js.*/, ''), a[0]); me.asked++; if (!open++) from = now(); me.first ??= Math.round(now()); const t = now(); post(...a); if (now() - t > 4) F.sent.push([Math.round(t), +(now() - t).toFixed(1), `handed to ${name}`]); };
      this.addEventListener('message', () => { me.answered++; me.last = Math.round(now()); if (open && !--open) me.busy += now() - from; }); }
  };
  try { new PerformanceObserver((l) => { for (const e of l.getEntries()) F.long.push([Math.round(e.startTime), Math.round(e.duration)]); }).observe({ type: 'longtask', buffered: true }); } catch { /* not told */ }
  // when is each result there: the page's own probes, looked at every 50 ms
  const ask = (n) => { try { return typeof window[n] === 'function' ? window[n]() : undefined; } catch { return undefined; } };
  const gate = () => window.__arrivalGate?.pending?.() === false && !!window.__soulsEntity;
  const tests = {
    'near files drawn': gate, 'card gone': () => performance.getEntriesByName('sim:card-done').length > 0,
    'ground, first': () => ask('__lookGround')?.maps > 0, 'ground, whole': () => { const g = ask('__lookGround'); return g?.maps > 0 && !g.making; }, 'far land': () => !!ask('__lookGround')?.far,
    'plants': () => { const p = ask('__grownPlants'); return !!p?.length && p.every((k) => k.ready || !k.placed); }, 'hall known': () => !!ask('__lookHall')?.known, 'walls lit': () => ask('__lookHall')?.walled >= 1, 'round glass': () => !!ask('__lookHall')?.mirror, 'clay': () => { const c = ask('__ceramicShapes'); return !!c && c.held > 0 && !c.busy; },
  };
  const look = () => { const t = Math.round(now()); for (const [k, f] of Object.entries(tests)) { let ok = false; try { ok = !!f(); } catch { /* not there */ } if (ok) F.there[k] ??= t; else delete F.there[k]; } setTimeout(look, 50); }; look();
  const hold = () => { window.__tryHour?.(window.__firstHour); setTimeout(hold, 250); }; if (window.__firstHour) hold(); // the hour stands still, so that the same work comes each time
  const go = (t) => { F.pictures.push(Math.round(t)); if (F.pictures.length < 6000) requestAnimationFrame(go); }; requestAnimationFrame(go);
})();
