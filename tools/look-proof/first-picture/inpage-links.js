// Trial (#10212): each program the card is asked for: when it was linked, ready, first drawn with, thrown away; its name, length and whether the look's text is in it.
(() => {
  const F = window.__first; if (!F) return; const G = WebGL2RenderingContext.prototype, now = () => Math.round(performance.now()), all = F.links = [], of = new WeakMap(), text = new WeakMap(), kind = new WeakMap(), parts = new WeakMap(); let used = null, gl = null;
  const get = G.getProgramParameter, open = [];
  const put = (name, f) => { const own = G[name]; G[name] = function (...a) { f.call(this, a); return own.apply(this, a); }; };
  { const own = G.createShader; G.createShader = function (k) { const s = own.call(this, k); if (s) kind.set(s, k); return s; }; }
  put('shaderSource', ([s, t]) => text.set(s, t)); put('attachShader', ([p, s]) => parts.set(p, [...(parts.get(p) ?? []), s]));
  const hash = (t) => { let h = 5381; for (let i = 0; i < t.length; i++) h = Math.imul(h, 33) ^ t.charCodeAt(i); return (h >>> 0).toString(36); };
  put('linkProgram', function ([p]) { gl = this; const s = (parts.get(p) ?? []).map((x) => text.get(x) ?? '').join('\n'), frag = text.get((parts.get(p) ?? []).find((x) => kind.get(x) === 0x8B30)) ?? '', def = [...s.matchAll(/^#define (\w+)/gm)].map((m) => m[1]).filter((d) => /^(USE_|DOUBLE|FLAT|OPAQUE|TONE)/.test(d));
    const one = { name: /#define SHADER_NAME (.*)/.exec(s)?.[1] ?? '', type: /#define SHADER_TYPE (.*)/.exec(s)?.[1] ?? '', chars: s.length, look: /uLook|uGround|uPane|uClay|uSunIn|uHall/.test(frag), hash: hash(s), defines: [...new Set(def)].join(' '), by: (new Error().stack ?? '').split('\n').slice(3, 16).map((l) => /([\w-]+\.js):(\d+):(\d+)/.exec(l)?.slice(1, 4).join(':')).filter(Boolean).join(' '), linked: now(), ready: null, drawn: null, gone: null };
    all.push(one); of.set(p, one); open.push([p, one]); });
  put('useProgram', ([p]) => { used = p ? of.get(p) : null; }); put('deleteProgram', ([p]) => { const o = of.get(p); if (o) o.gone = now(); });
  for (const k of ['drawElements', 'drawArrays', 'drawElementsInstanced', 'drawArraysInstanced', 'drawRangeElements']) put(k, () => { if (used && used.drawn === null) used.drawn = now(); });
  { const own = G.getExtension; G.getExtension = function (n) { const e = own.call(this, n); if (e && /multi_draw/i.test(n) && !e.__links) { e.__links = 1; for (const k of ['multiDrawElementsWEBGL', 'multiDrawArraysWEBGL', 'multiDrawElementsInstancedWEBGL', 'multiDrawArraysInstancedWEBGL']) if (typeof e[k] === 'function') { const f = e[k]; e[k] = function (...a) { if (used && used.drawn === null) used.drawn = now(); return f.apply(e, a); }; } } return e; }; }
  const look = () => { for (let i = open.length; i--;) { const [p, o] = open[i]; if (o.gone !== null || !gl || get.call(gl, p, 0x91B1)) { if (o.gone === null) o.ready = now(); open.splice(i, 1); } } setTimeout(look, 100); }; look();
})();
