// TRIAL, never merged (#9142): stills and uncut takes of a world's record, on a machine without ffmpeg. As capture.mjs
// takes a range with --step (the page's own clock run on one output frame at a time, every frame its own moment, played
// at the world's own speed), but the page encodes the frames itself (WebCodecs): H.264 as it is, else VP9 in an IVF file.
import { createWriteStream, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join, resolve } from 'node:path';
import { worldArrived } from '../tools/playtest/lib/arrival.mjs';
import { launchArgs } from '../tools/playtest/lib/platform.mjs';
import { rangeShot } from '../tools/launch-video/scene.mjs';
import { takeUrl } from '../tools/launch-video/capture.mjs';
import { chromeLease } from '../tools/god-skill/lib/chrome-lease.mjs';

const root = resolve(import.meta.dirname, '..'), CANVAS = 'canvas[aria-label="Live 3D view of the world"]';
const PRESERVE = () => { const orig = HTMLCanvasElement.prototype.getContext; HTMLCanvasElement.prototype.getContext = function (type, attrs) { if (/webgl/.test(String(type))) attrs = { ...(attrs || {}), preserveDrawingBuffer: true }; return orig.call(this, type, attrs); }; };
const SEEDED = () => { let a = 0x6992; Math.random = () => { a = (a + 0x6d2b79f5) | 0; let t = Math.imul(a ^ (a >>> 15), 1 | a); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; }; };
// The page's own clock wakes a frame every 16 ms, 25 times in 24 film frames: one frame in 24 would step twice as far. From
// window.__byHand on, the page draws exactly once for each frame of the film.
const BY_HAND = () => { const raf = window.requestAnimationFrame.bind(window), caf = window.cancelAnimationFrame.bind(window), due = new Map(); let id = 1e9;
  window.requestAnimationFrame = f => { if (!window.__byHand) return raf(f); due.set(++id, f); return id; };
  window.cancelAnimationFrame = i => { if (!due.delete(i)) caf(i); };
  window.__drawOnce = () => { const now = [...due.values()]; due.clear(); for (const f of now) f(performance.now()); return now.length; }; };
const wait = ms => new Promise(r => setTimeout(r, ms));

/** One take after another in one browser. A take: {name, from, to (ms), camera, stills?: [seconds from its start]}: with
 *  `stills` only those moments as JPEG, else every frame of the range. */
export async function takes(list, { url, out, size = '1920x1080', fps = 60, mbps = 24, hour = '15:00', say }) {
  const [width, height] = size.split('x').map(Number), { chromium } = createRequire(join(root, 'apps/web/package.json'))('@playwright/test');
  const release = await chromeLease('n32-film'), results = [];
  let browser;
  try {
    for (const t of list) {
      browser = await chromium.launch({ channel: 'chromium', headless: true, args: launchArgs().args });
      const began = Date.now(), errors = [], context = await browser.newContext({ viewport: { width, height }, deviceScaleFactor: 1, serviceWorkers: 'block' });
      try {
        const page = await context.newPage(), shot = rangeShot(t.camera, { fromUs: t.from * 1000, toUs: t.to * 1000, aspect: width / height });
        page.on('pageerror', e => errors.push(String(e).slice(0, 200)));
        await page.addInitScript(PRESERVE); await page.clock.install(); await page.addInitScript(SEEDED); await page.addInitScript(BY_HAND);
        await page.route(u => u.pathname === '/__lv/shot.json', r => r.fulfill({ contentType: 'application/json', body: JSON.stringify(shot) }));
        await page.goto(takeUrl(url, { hour, shot: true }), { waitUntil: 'domcontentloaded' });
        await page.waitForFunction(worldArrived, null, { timeout: 120_000 });
        const drawn = await page.evaluate(q => { const c = document.querySelector(q); return [c.clientWidth, c.clientHeight]; }, CANVAS);
        if (drawn[0] !== width || drawn[1] !== height) await page.setViewportSize({ width: 2 * width - drawn[0], height: 2 * height - drawn[1] });
        await wait(3000);
        await page.waitForFunction(() => !!window.__soulsShot, null, { timeout: 30_000 });
        if (!(await page.evaluate(() => window.__soulsShot.cue()))) throw Error('that stretch is not in the record');
        await wait(4000); // the first moment drawn, everybody there, the camera on its first pose
        const gpu = await page.evaluate(() => { const c = document.createElement('canvas').getContext('webgl2'), x = c?.getExtension('WEBGL_debug_renderer_info'); return x ? c.getParameter(x.UNMASKED_RENDERER_WEBGL) : null; });
        for (let k = 1; ; k++) { try { await page.clock.pauseAt((await page.evaluate(() => Date.now())) + 2000 * k); break; } catch (e) { if (k >= 5 || !/past/.test(e.message)) throw e; } }
        const jpeg = async name => writeFileSync(join(out, name), Buffer.from((await page.evaluate(q => document.querySelector(q).toDataURL('image/jpeg', 0.92), CANVAS)).split(',')[1], 'base64'));
        const seconds = (t.to - t.from) / 1000, ticks = new Set(); let ran = 0, codec = null, bytes = 0;
        const run = async ms => { if (ms > ran) { await page.clock.runFor(ms - ran); ran = ms; } };
        if (t.stills) {
          await jpeg(`${t.name}-0.jpg`); await page.evaluate(() => window.__soulsShot.play());
          for (const at of t.stills.filter(x => x > 0)) { while (ran < at * 1000) await run(Math.min(at * 1000, ran + 100)); await jpeg(`${t.name}-${at}.jpg`); }
        } else {
          codec = await page.evaluate(async ({ q, fps, mbps }) => {
            const c = document.querySelector(q), base = { width: c.width, height: c.height, bitrate: mbps * 1e6, framerate: fps };
            for (const conf of [{ ...base, codec: 'avc1.640033', avc: { format: 'annexb' } }, { ...base, codec: 'avc1.64002a', avc: { format: 'annexb' } }, { ...base, codec: 'vp09.00.51.08' }, { ...base, codec: 'vp8' }]) {
              if (!(await VideoEncoder.isConfigSupported(conf).catch(() => ({}))).supported) continue;
              const ivf = !conf.codec.startsWith('avc'), w = window.__n32 = { parts: [], n: 0, error: null, copy: Object.assign(document.createElement('canvas'), { width: c.width, height: c.height }) };
              w.ctx = w.copy.getContext('2d', { alpha: false });
              w.enc = new VideoEncoder({ error: e => { w.error = String(e); }, output: chunk => {
                const b = new Uint8Array(chunk.byteLength + (ivf ? 12 : 0)); chunk.copyTo(b.subarray(ivf ? 12 : 0));
                if (ivf) { const v = new DataView(b.buffer); v.setUint32(0, chunk.byteLength, true); v.setUint32(4, Math.round(chunk.timestamp * fps / 1e6), true); }
                w.parts.push(b); } });
              w.enc.configure(conf);
              w.frame = () => { w.ctx.drawImage(c, 0, 0); const f = new VideoFrame(w.copy, { timestamp: Math.round(w.n * 1e6 / fps), duration: Math.round(1e6 / fps) }); w.enc.encode(f, { keyFrame: w.n % (fps * 2) === 0 }); f.close(); w.n++; };
              return conf.codec;
            }
            return null;
          }, { q: CANVAS, fps, mbps });
          if (!codec) throw Error('this browser encodes no film');
          const ivf = !codec.startsWith('avc'), file = createWriteStream(join(out, `${t.name}.${ivf ? 'ivf' : 'h264'}`)), n = Math.round(seconds * fps);
          if (ivf) { const h = Buffer.alloc(32); h.write('DKIF'); h.writeUInt16LE(32, 6); h.write(codec === 'vp8' ? 'VP80' : 'VP90', 8); h.writeUInt16LE(width, 12); h.writeUInt16LE(height, 14); h.writeUInt32LE(fps, 16); h.writeUInt32LE(1, 20); h.writeUInt32LE(n, 24); file.write(h); }
          const drain = async last => { const b = Buffer.from(await page.evaluate(async end => { const w = window.__n32; if (end) await w.enc.flush(); if (w.error) throw Error(w.error); const u = new Uint8Array(await new Blob(w.parts.splice(0)).arrayBuffer()); let s = ''; for (let i = 0; i < u.length; i += 0x8000) s += String.fromCharCode(...u.subarray(i, i + 0x8000)); return btoa(s); }, last), 'base64'); bytes += b.length; file.write(b); };
          await page.evaluate(() => { window.__byHand = true; }); await page.clock.runFor(34); // frames already asked for the old way
          await page.evaluate(() => window.__soulsShot.play()); let drew = 0;
          for (let i = 0; i < n; i++) {
            await run(Math.round((i + 1) * 1000 / fps));
            const [d, tick] = await page.evaluate(() => { const d = window.__drawOnce(); window.__n32.frame(); return [d, window.__soulsShot.tick()]; });
            drew += d > 0; ticks.add(tick);
            if (i % 30 === 29) await drain(false);
            if (i % (fps * 10) === 0) { await jpeg(`${t.name}-at${i / fps}.jpg`); say('frame', { name: t.name, i, of: n, wall: (Date.now() - began) / 1000 }); }
          }
          await drain(true); await new Promise(r => file.end(r)); if (drew < n) say('frames that drew nothing', { name: t.name, n: n - drew });
        }
        const r = { name: t.name, seconds, codec, MB: +(bytes / 1e6).toFixed(1), ticks: ticks.size, wall: (Date.now() - began) / 1000, gpu, errors: errors.length, error: errors[0] };
        results.push(r); say('taken', r);
      } catch (e) { say('take failed', { name: t.name, why: String(e.message ?? e).split('\n')[0], errors: errors.slice(0, 2) }); } finally { await browser.close().catch(() => {}); }
    }
  } finally { release(); }
  return results;
}
