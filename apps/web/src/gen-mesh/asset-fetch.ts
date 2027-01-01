// Phone arrival (lane d3): GLB bytes are downloaded in a worker. three's FileLoader pumps every response body through a
// main-thread ReadableStream, and the browser only buffers a little of each response, so while the page's main thread
// is in a long task (a phone builds the terrain and every thing's holder for ~2 s at arrival) the downloads stall and the
// arrival card waits for them afterwards. A worker drains them meanwhile; the main thread only parses the finished
// ArrayBuffer (GLTFLoader.parseAsync, same decoders). The byte bar (asset-bytes.ts) and the loader's LoadingManager
// (download counts) see the same start/progress/end as before. Without Worker/Blob support, or `?assetworker=0`, the
// caller keeps FileLoader.
import { assetBytes } from '../start/asset-bytes.ts';
import { cdnRoute, onCdnByte, type CdnRoute } from '../start/cdn-assets.ts';
import { sculptureTurn } from '../start/slow-line.ts';
import { modelLoads } from './model-loads.ts';

const OFF = typeof location !== 'undefined' && new URLSearchParams(location.search).get('assetworker') === '0';
const NO_IMAGES = typeof location !== 'undefined' && new URLSearchParams(location.search).get('workerImages') === '0';   // A/B: images decoded by GLTFLoader
export const SRC = `
// Phone arrival round 2 (lane L3): a GLB's embedded PNG/JPEG/WebP images are decoded here as GLTFLoader's
// ImageBitmapLoader would (same bytes, premultiplyAlpha 'none', colorSpaceConversion 'none'). On the main thread each one
// first cost a Blob copy of its bytes (~0.15 s of a 4x phone on Mars) and a decode scheduled behind the parse.
// #8120: with \`cap\` (a phone) one picture of the page at a time, shrunk to it before the next is unpacked: a 2048 picture is 16 MB unpacked, and a
// world's models came with all of theirs at once.
let turn = Promise.resolve();
async function oneByOne(jobs, cap) {
  const mine = turn, out = []; let done; turn = new Promise((r) => { done = r; });
  try {
    await mine;
    for (const job of jobs) {
      const got = await job(); if (!got) continue;
      const [i, b] = got, k = cap / Math.max(b.width, b.height);
      if (k >= 1) { out.push(got); continue; }
      const small = await createImageBitmap(b, { resizeWidth: Math.max(1, Math.round(b.width * k)), resizeHeight: Math.max(1, Math.round(b.height * k)), resizeQuality: 'high', premultiplyAlpha: 'none', colorSpaceConversion: 'none' }).catch(() => null);
      if (small) { b.close(); out.push([i, small]); } else out.push(got);
    }
    return out;
  } finally { done(); }
}
async function decodeImages(buf, n, cap) {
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
      if (!bv || (bv.buffer || 0) !== 0 || !/^image\\/(png|jpeg|webp)$/.test(im.mimeType || '')) return null;
      const off = b0 + (bv.byteOffset || 0); if (off + bv.byteLength > b1) return null;
      return () => createImageBitmap(new Blob([new Uint8Array(buf, off, bv.byteLength)], { type: im.mimeType }), { premultiplyAlpha: 'none', colorSpaceConversion: 'none' }).then((b) => [i, b], () => null);
    }).filter(Boolean);
    if (cap) return await oneByOne(jobs, cap);
    return (await Promise.all(jobs.map((job) => job()))).filter(Boolean);
  } catch (e) { return []; }
}
// Header waits include the native connection queue shared with page asset downloads; allow a finite minute.
// The second request starts after 4 s: to the world's own copy when the first went to the CDN, else to the same address.
// #10596: to the same address only once nothing has come from anywhere for that long (while anything comes, a file is waiting
// its turn on a slow line), or after QUEUE_MS in any case. Chromium's cache holds a second request for the same address back
// for up to 20 s, and cutting that one off throws away the copy the first is writing. So it goes past the cache (no-store).
// Body deadlines measure twelve seconds of inactivity,
// not total transfer time, so a slow connection that keeps delivering bytes can finish without a size/quality change.
const HEDGE_MS = 4000, QUEUE_MS = 20000, HEADER_WAIT_MS = 60000, STALL_MS = 12000;
// #10314: a CDN that sends heads and then no bytes. Until it has sent the first byte of any file of this page, a body
// waits only as long as a head does; after that a file may wait its turn on a slow line, and only STALL_MS holds.
let cdnSends = false;
let heard = 0;   // when anything last came to this worker, from either host
const running = new Map();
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
      else { heard = Date.now(); finish(null, r); }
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
    const began = Date.now();
    const look = () => {
      if (settled) return;
      const left = a.cdn ? 0 : Math.min(heard + HEDGE_MS, began + QUEUE_MS) - Date.now();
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
      heard = Date.now();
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
  const { id, url, cdn, images: decode, cap, cancel } = ev.data;
  if (cancel) {
    const job = running.get(id); if (!job) return;
    job.cancelled = true; running.delete(id);
    for (const ctl of job.requests) ctl.abort(abortError());
    job.requests.clear(); return;
  }
  const job = { cancelled: false, requests: new Set() }; running.set(id, job);
  const send = async (out, viaCdn) => {
    if (job.cancelled) return;
    const images = decode ? await decodeImages(out.buffer, out.byteLength, cap) : [];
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
};`;

type Job = { url: string; resolve: (b: ArrayBuffer) => void; reject: (e: Error) => void; cleanup: () => void; posted: boolean; early?: (bytes: number) => void };
let worker: Worker | null | undefined;
const stats = { delivered: 0, images: 0, failed: false, cdn: 0, get pending() { return jobs.size; } };   // probes (tools/page/speed)
if (typeof window !== 'undefined') (window as unknown as { __assetWorker?: unknown }).__assetWorker = stats;
const jobs = new Map<number, Job>();
let next = 1;
function start(): Worker | null {
  if (worker !== undefined) return worker;
  try {
    if (OFF || typeof Worker === 'undefined' || typeof Blob === 'undefined' || typeof URL === 'undefined' || typeof location === 'undefined') return (worker = null);
    const w = new Worker(URL.createObjectURL(new Blob([SRC], { type: 'text/javascript' })));
    w.onmessage = (ev: MessageEvent<{ id: number; total?: number | null; loaded?: number; buffer?: ArrayBuffer; images?: [number, ImageBitmap][]; error?: string; status?: number; cdn?: boolean }>) => {
      const m = ev.data, job = jobs.get(m.id);
      if (!job || worker !== w) { for (const [, bitmap] of m.images ?? []) bitmap.close(); return; }
      if (m.error !== undefined) { jobs.delete(m.id); job.cleanup(); assetBytes.done(job.url, false); job.reject(Object.assign(new Error(`asset fetch failed: ${m.error} (${job.url})`), m.status ? { status: m.status } : {})); return; }
      if (m.total !== undefined) assetBytes.headers(job.url, m.total);
      if (m.loaded !== undefined) assetBytes.progress(job.url, m.loaded);
      if (m.total ?? m.loaded) job.early?.((m.total ?? m.loaded)!);
      if (m.buffer) { jobs.delete(m.id); job.cleanup(); assetBytes.done(job.url, true); stats.delivered++; if (m.cdn) stats.cdn++; stats.images += m.images?.length ?? 0; if (m.images?.length) decoded.set(m.buffer, new Map(m.images)); job.resolve(m.buffer); }
    };
    // a worker that cannot run (blocked blob: URLs) fails every pending job; later loads use FileLoader
    w.onerror = () => { if (worker !== w) return; worker = null; stats.failed = true; w.terminate(); for (const [id, job] of jobs) { jobs.delete(id); job.cleanup(); assetBytes.done(job.url, false); job.reject(Object.assign(new Error(`asset worker unavailable (${job.url})`), { unavailable: true })); } };
    onCdnByte(() => { try { w.postMessage({ cdnSends: true }); } catch { /* the worker may already have failed */ } });
    return (worker = w);
  } catch { return (worker = null); }
}

/** Images the worker decoded for a GLB it delivered (image index -> bitmap), for GLTFLoader (gltf-assets.ts). */
const decoded = new WeakMap<ArrayBuffer, Map<number, ImageBitmap>>();
export function decodedImagesOf(buffer: ArrayBuffer): Map<number, ImageBitmap> | null { return decoded.get(buffer) ?? null; }

/** Start the worker early (the viewer's mount): its startup needs a main-thread turn, which a phone's arrival build
 *  would otherwise not give it until its downloads are already late. */
export function warmAssetWorker() { start(); }

/** The bytes of `url` (same origin), downloaded off the main thread; null when no worker is available. `early` (#10877): the file has to wait until it is
 *  read. It hears how large the file is, and the images stay packed, for in memory they are many times the file (GLTFLoader decodes them then). */
export function fetchInWorker(url: string, signal?: AbortSignal, early?: (bytes: number) => void): Promise<ArrayBuffer> | null {
  if (signal?.aborted) return Promise.reject(signal.reason ?? new DOMException('asset request aborted', 'AbortError'));
  const w = start(); if (!w) return null;
  const abs = new URL(url, location.href).href, id = next++;
  assetBytes.start(abs);
  // The CDN manifest decides first (it is loaded at boot, like the page transport waits for it); then the worker fetches.
  return new Promise<ArrayBuffer>((resolve, reject) => {
    const cancel = () => {
      const job = jobs.get(id); if (!job) return;
      jobs.delete(id); job.cleanup(); assetBytes.done(abs, false);
      if (job.posted) { try { w.postMessage({ id, cancel: true }); } catch { /* the worker may already have failed */ } }
      reject(signal?.reason ?? new DOMException('asset request aborted', 'AbortError'));
    };
    let giveBack = () => {};
    const cleanup = () => { signal?.removeEventListener('abort', cancel); giveBack(); };
    const job = { url: abs, resolve, reject, cleanup, posted: false, early };
    jobs.set(id, job); signal?.addEventListener('abort', cancel, { once: true });
    if (signal?.aborted) { cancel(); return; }
    void cdnRoute(abs).catch(() => null).then((cdn: CdnRoute | null) => {
      if (jobs.get(id) !== job) return;   // cancelled or the worker failed while the manifest was loading
      giveBack = sculptureTurn(abs, () => {   // on a slow line, after what the first picture needs
        try { job.posted = true; w.postMessage({ id, url: abs, ...(cdn ? { cdn } : {}), images: !NO_IMAGES && !early, ...(modelLoads.cap ? { cap: modelLoads.cap } : {}) }); }
        catch {
          jobs.delete(id); cleanup(); assetBytes.done(abs, false);
          reject(Object.assign(new Error(`asset worker unavailable (${abs})`), { unavailable: true }));
        }
      });
      if (jobs.get(id) !== job) giveBack();   // refused at once: its turn was not noted yet
    });
  });
}
