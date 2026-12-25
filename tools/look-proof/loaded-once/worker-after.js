
// Phone arrival round 2 (lane L3): a GLB's embedded PNG/JPEG/WebP images are decoded here as GLTFLoader's
// ImageBitmapLoader would (same bytes, premultiplyAlpha 'none', colorSpaceConversion 'none'). On the main thread each one
// first cost a Blob copy of its bytes (~0.15 s of a 4x phone on Mars) and a decode scheduled behind the parse.
async function decodeImages(buf, n) {
  try {
    if (typeof createImageBitmap !== 'function' || n < 28) return [];
    const dv = new DataView(buf);
    if (dv.getUint32(0, true) !== 0x46546C67 || dv.getUint32(4, true) !== 2 || dv.getUint32(16, true) !== 0x4E4F534A) return [];
    const jl = dv.getUint32(12, true), bin = 20 + jl;
    if (bin + 8 > n || dv.getUint32(bin + 4, true) !== 0x004E4942) return [];
    const json = JSON.parse(new TextDecoder().decode(new Uint8Array(buf, 20, jl))), b0 = bin + 8, b1 = b0 + dv.getUint32(bin, true);
    if (b1 > n || (json.buffers && json.buffers[0] && json.buffers[0].uri !== undefined)) return [];
    const jobs = (json.images || []).map((im, i) => {
      const bv = im && im.bufferView !== undefined && json.bufferViews ? json.bufferViews[im.bufferView] : null;
      if (!bv || (bv.buffer || 0) !== 0 || !/^image\/(png|jpeg|webp)$/.test(im.mimeType || '')) return null;
      const off = b0 + (bv.byteOffset || 0); if (off + bv.byteLength > b1) return null;
      return createImageBitmap(new Blob([new Uint8Array(buf, off, bv.byteLength)], { type: im.mimeType }), { premultiplyAlpha: 'none', colorSpaceConversion: 'none' }).then((b) => [i, b], () => null);
    }).filter(Boolean);
    return (await Promise.all(jobs)).filter(Boolean);
  } catch (e) { return []; }
}
// Header waits include the native connection queue shared with page asset downloads; allow a finite minute.
// #10596: a request that hangs is asked for again beside it after 4 s, but only once the host has been silent that long:
// while it sends anything, a file is waiting its turn on a slow line. A file that waits QUEUE_MS is asked for in any case.
// The browser's cache holds a second request for the same address back until the first has its answer (up to 20 s), and
// when that one is cut off, throws away the copy the first is writing. So the second goes past the cache (no-store).
// Body deadlines measure twelve seconds of inactivity,
// not total transfer time, so a slow connection that keeps delivering bytes can finish without a size/quality change.
const HEDGE_MS = 4000, QUEUE_MS = 20000, HEADER_WAIT_MS = 60000, STALL_MS = 12000;
// #10314: a CDN that sends heads and then no bytes. Until it has sent the first byte of any file of this page, a body
// waits only as long as a head does; after that a file may wait its turn on a slow line, and only STALL_MS holds.
let cdnSends = false;
const running = new Map(), heard = { cdn: 0, own: 0 };   // when each host last sent this worker anything
const abortError = () => new DOMException('asset request aborted', 'AbortError');
function cancelResponse(r) { try { if (r.body) void r.body.cancel().catch(() => {}); } catch (_) {} }
function headers(run, job) {
  const ctl = new AbortController(); job.requests.add(ctl);
  const release = () => job.requests.delete(ctl);
  const promise = new Promise((resolve, reject) => {
    let settled = false, timer;
    const finish = (error, r) => {
      if (settled) { if (r) cancelResponse(r); return; }
      settled = true; clearTimeout(timer); ctl.signal.removeEventListener('abort', aborted);
      if (error) { release(); reject(error); } else resolve({ r, ctl, release });
    };
    const aborted = () => finish(ctl.signal.reason || abortError());
    ctl.signal.addEventListener('abort', aborted, { once: true });
    timer = setTimeout(() => { const e = new Error('headers stalled for ' + HEADER_WAIT_MS / 1000 + ' s'); finish(e); ctl.abort(e); }, HEADER_WAIT_MS);
    if (job.cancelled) { ctl.abort(abortError()); return; }
    Promise.resolve().then(() => { ctl.signal.throwIfAborted(); return run(ctl.signal); }).then((r) => {
      // A failed hedge must not beat a successful sibling that is still waiting for its headers.
      if (!r.ok) { const e = Object.assign(new Error('HTTP ' + r.status), { status: r.status }); cancelResponse(r); finish(e); ctl.abort(e); }
      else { heard[run.cdn ? 'cdn' : 'own'] = Date.now(); finish(null, r); }
    }, (e) => finish(e));
  });
  return { ctl, promise };
}
function hedged(a, b, job) {
  return new Promise((resolve, reject) => {
    const ctl = []; let settled = false, out = 1, timer;
    const win = (i) => (got) => {
      if (settled) { got.ctl.abort(); cancelResponse(got.r); got.release(); return; }
      settled = true; clearTimeout(timer); if (ctl[1 - i]) ctl[1 - i].abort();
      resolve({ ...got, cdn: i === 0 && a.cdn === true });
    };
    const lose = (e) => { if (--out === 0 && !settled) { settled = true; clearTimeout(timer); reject(e); } };
    const launch = (run, i) => { const r = headers(run, job); ctl[i] = r.ctl; r.promise.then(win(i), lose); };
    launch(a, 0);
    const host = a.cdn ? 'cdn' : 'own', began = Date.now();
    const look = () => {
      if (settled) return;
      const now = Date.now(), left = Math.min(heard[host] + HEDGE_MS, began + QUEUE_MS) - now;
      if (left > 0) { timer = setTimeout(look, left); return; }
      out++; launch(b, 1);
    };
    timer = setTimeout(look, HEDGE_MS);
  });
}
// Every reader is released; abort/timeout settles even if a fetch/reader ignores its signal.
async function body(id, got, max, job) {
  let timer, reader, rejectStopped, stoppedOnce = false;
  const stopped = new Promise((_, reject) => { rejectStopped = reject; });
  // There can be no read yet when an already-cancelled request enters this function.
  void stopped.catch(() => {});
  const stop = (error) => { if (stoppedOnce) return; stoppedOnce = true; rejectStopped(error); got.ctl.abort(error); try { if (reader) void reader.cancel().catch(() => {}); } catch (_) {} };
  const aborted = () => stop(got.ctl.signal.reason || abortError());
  const stalled = () => stop(new Error('body stalled'));
  const arm = () => { clearTimeout(timer); timer = setTimeout(stalled, STALL_MS); };
  const armFirst = () => { timer = setTimeout(() => { if (cdnSends) timer = setTimeout(stalled, STALL_MS - HEDGE_MS); else stalled(); }, HEDGE_MS); };
  try {
    got.ctl.signal.throwIfAborted();
    if (!got.r.body) return null;
    reader = got.r.body.getReader(); got.ctl.signal.addEventListener('abort', aborted, { once: true });
    const parts = []; let loaded = 0, last = 0; if (got.cdn && !cdnSends) armFirst(); else arm();
    for (;;) {
      const { done, value } = await Promise.race([reader.read(), stopped]); if (done) break;
      if (!value.byteLength) continue;
      if (got.cdn) cdnSends = true;
      heard[got.cdn ? 'cdn' : 'own'] = Date.now();
      arm(); loaded += value.byteLength;
      if (loaded > max) { stop(new Error('asset length mismatch')); return null; }
      parts.push(value);
      const now = Date.now(); if (now - last > 100 && !job.cancelled) { last = now; self.postMessage({ id, loaded }); }
    }
    const out = new Uint8Array(loaded); let o = 0; for (const p of parts) { out.set(p, o); o += p.byteLength; }
    return out;
  } catch (e) { return null; } finally {
    clearTimeout(timer); got.ctl.signal.removeEventListener('abort', aborted);
    try { if (reader) reader.releaseLock(); else cancelResponse(got.r); } catch (_) {}
    got.release();
  }
}
async function fromCdn(id, cdn, got, job) {
  self.postMessage({ id, total: cdn.bytes });
  const out = await body(id, got, cdn.bytes, job);
  if (!out || out.byteLength !== cdn.bytes || job.cancelled) return null;
  const hash = Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256', out)), (b) => b.toString(16).padStart(2, '0')).join('');
  return hash === cdn.sha256 ? out : null;
}
self.onmessage = async (ev) => {
  if (ev.data.cdnSends) { cdnSends = true; return; }   // the page's own CDN fetches (cdn-assets.ts)
  const { id, url, cdn, images: decode, cancel } = ev.data;
  if (cancel) {
    const job = running.get(id); if (!job) return;
    job.cancelled = true; running.delete(id);
    for (const ctl of job.requests) ctl.abort(abortError());
    job.requests.clear(); return;
  }
  const job = { cancelled: false, requests: new Set() }; running.set(id, job);
  const send = async (out, viaCdn) => {
    if (job.cancelled) return;
    const images = decode ? await decodeImages(out.buffer, out.byteLength) : [];
    if (job.cancelled) { for (const [, bitmap] of images) bitmap.close(); return; }
    try { self.postMessage({ id, loaded: out.byteLength, buffer: out.buffer, images, ...(viaCdn ? { cdn: true } : {}) }, [out.buffer, ...images.map((x) => x[1])]); }
    catch (e) { for (const [, bitmap] of images) bitmap.close(); throw e; }
  };
  try {
    const original = (signal) => fetch(url, { credentials: 'same-origin', signal });
    const again = (signal) => fetch(url, { credentials: 'same-origin', cache: 'no-store', signal });
    let got = null;
    if (cdn) {
      const fromEdge = Object.assign((signal) => fetch(cdn.url, { mode: 'cors', credentials: 'omit', referrerPolicy: 'no-referrer', signal }), { cdn: true });
      got = await hedged(fromEdge, original, job).catch(() => null);
      if (job.cancelled) return;
      if (got && got.cdn) { const verified = await fromCdn(id, cdn, got, job); if (verified) return await send(verified, true); got = null; }
    }
    for (let attempt = 0; ; attempt++) {
      if (job.cancelled) return;
      if (!got) got = await hedged(original, again, job);
      if (job.cancelled) return;
      const r = got.r;
      const enc = r.headers.get('content-encoding'), len = Number(r.headers.get('content-length'));
      self.postMessage({ id, total: !enc && Number.isFinite(len) && len > 0 ? len : null });
      const out = await body(id, got, Infinity, job);
      if (out) return await send(out, false);
      if (attempt) throw new Error('stalled for ' + STALL_MS / 1000 + ' s');
      got = null;
    }
  } catch (e) { if (!job.cancelled) self.postMessage({ id, error: String(e && e.message || e), ...(e && e.status ? { status: e.status } : {}) }); }
  finally { if (running.get(id) === job) running.delete(id); for (const ctl of job.requests) ctl.abort(); job.requests.clear(); }
};