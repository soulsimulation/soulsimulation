// Which messages wait for the page, and what each costs who reads it: every read of a message's data, with its sort. From one read to the
// next in the same task is what the reader before did with it.
(() => {
  const P = window.__h, own = Object.getOwnPropertyDescriptor(MessageEvent.prototype, 'data'), seen = new WeakMap(); P.reads = []; let n = 0, task = 0, last = -1;
  const ch = new MessageChannel(); ch.port1.start?.();
  const sort = (d) => d && typeof d === 'object' ? String(d.t ?? d.type ?? d.kind ?? Object.keys(d).slice(0, 4).join('+')).slice(0, 40) : typeof d;
  Object.defineProperty(MessageEvent.prototype, 'data', { configurable: true, enumerable: true, get() {
    const t = performance.now(), d = own.get.call(this), took = performance.now() - t; if (P.reads.length > 40000) return d;
    const key = d && typeof d === 'object' ? d : this; let id = seen.get(key); if (id === undefined) seen.set(key, id = n++);
    if (last < 0) { last = 0; task++; Promise.resolve().then(() => { last = -1; }); }
    P.reads.push([Math.round(t * 10) / 10, id, sort(d), Math.round(took * 10) / 10, this.isTrusted ? 1 : 0, task]); return d;
  } });
})();
