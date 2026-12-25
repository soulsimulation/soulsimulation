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
  const size = (a) => { const v = a.find((x) => x && typeof x === 'object' && (ArrayBuffer.isView(x) || x.width)); return ArrayBuffer.isView(v) ? v.byteLength : v ? v.width * v.height * 4 : 0; };
  for (const k of ['texImage2D', 'texSubImage2D', 'texImage3D', 'texSubImage3D', 'compressedTexImage2D', 'compressedTexSubImage2D']) wrap(k, 'pictures sent', ['texture', size]);
  wrap('generateMipmap', 'pictures sent'); wrap('texStorage2D', 'pictures sent');
  wrap('bufferData', 'shapes sent', ['buffer', (a) => typeof a[1] === 'number' ? 0 : a[1]?.byteLength]); wrap('bufferSubData', 'shapes sent', ['buffer', (a) => a[2]?.byteLength]);
  for (const k of ['readPixels', 'getBufferSubData', 'finish', 'clientWaitSync', 'getSyncParameter']) wrap(k, 'read back');
  for (const k of ['drawElements', 'drawArrays', 'drawElementsInstanced', 'drawArraysInstanced', 'drawRangeElements']) wrap(k, 'draw calls');
  { const own = G.getExtension; G.getExtension = function (n) { const e = own.call(this, n); if (e && /multi_draw/i.test(n) && !e.__first) { e.__first = 1; for (const k of Object.keys(Object.getPrototypeOf(e))) if (typeof e[k] === 'function') { const f = e[k]; e[k] = function (...a) { const t = now(); f.apply(e, a); add('draw calls', t); }; } } return e; }; }
  // workers: from the question to the answer
  const Own = window.Worker; let count = 0; if (Own) window.Worker = class extends Own {
    constructor(url, o) { super(url, o); const name = `${++count} ${String(url).split('/').pop().slice(0, 40)}`, me = { name, began: Math.round(now()), asked: 0, answered: 0, busy: 0, first: null, last: null }; let open = 0, from = 0; F.workers.push(me);
      const post = super.postMessage.bind(this); this.postMessage = (...a) => { me.asked++; if (!open++) from = now(); me.first ??= Math.round(now()); const t = now(); post(...a); if (now() - t > 4) F.sent.push([Math.round(t), +(now() - t).toFixed(1), `handed to ${name}`]); };
      this.addEventListener('message', () => { me.answered++; me.last = Math.round(now()); if (open && !--open) me.busy += now() - from; }); }
  };
  try { new PerformanceObserver((l) => { for (const e of l.getEntries()) F.long.push([Math.round(e.startTime), Math.round(e.duration)]); }).observe({ type: 'longtask', buffered: true }); } catch { /* not told */ }
  // when is each result there: the page's own probes, looked at every 50 ms
  const ask = (n) => { try { return typeof window[n] === 'function' ? window[n]() : undefined; } catch { return undefined; } };
  const gate = () => window.__arrivalGate?.pending?.() === false && !!window.__soulsEntity;
  const tests = {
    'near files drawn': gate, 'card gone': () => performance.getEntriesByName('sim:card-done').length > 0,
    'ground, first': () => ask('__lookGround')?.maps > 0, 'ground, whole': () => { const g = ask('__lookGround'); return g?.maps > 0 && !g.making; }, 'far land': () => !!ask('__lookGround')?.far,
    'plants': () => { const p = ask('__grownPlants'); return !!p?.length && p.every((k) => k.ready || !k.placed); }, 'clay': () => { const c = ask('__ceramicShapes'); return !!c && c.held > 0 && !c.busy; },
  };
  const look = () => { const t = Math.round(now()); for (const [k, f] of Object.entries(tests)) { let ok = false; try { ok = !!f(); } catch { /* not there */ } if (ok) F.there[k] ??= t; else delete F.there[k]; } setTimeout(look, 50); }; look();
  const hold = () => { window.__tryHour?.(window.__firstHour); setTimeout(hold, 250); }; if (window.__firstHour) hold(); // the hour stands still, so that the same work comes each time
  const go = (t) => { F.pictures.push(Math.round(t)); if (F.pictures.length < 6000) requestAnimationFrame(go); }; requestAnimationFrame(go);
})();
