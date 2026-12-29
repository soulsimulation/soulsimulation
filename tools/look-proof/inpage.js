// Runs in the page before any of its scripts (#9590). It adds nothing to the page's picture: it holds the page's clock,
// pins the camera the page drew with, reads the canvas in the frame that drew it, and times frames. `window.__lookProof`.
(() => {
  const P = (window.__lookProof = { renderers: [], scenes: [], at: null, steps: null, pin: null, frames: 0, draws: 0, want: null, timing: null, last: null });
  const realNow = performance.now.bind(performance), realDate = Date.now.bind(Date), raf = window.requestAnimationFrame.bind(window);
  // the page's clock: real until `hold`, then one instant until `release`, then on from where it stopped
  let skew = 0;
  P.now = () => (P.at === null ? realNow() - skew : P.at);
  performance.now = () => P.now();
  Date.now = () => Math.round(realDate() - realNow() + P.now());
  P.hold = () => { if (P.at === null) P.at = realNow() - skew; };
  P.release = () => { if (P.at !== null) { skew = realNow() - P.at; P.at = null; } };
  // decorative motion reads the wall clock as timeOrigin + now: one fixed origin, so two runs hold it at the same instant
  Object.defineProperty(performance, 'timeOrigin', { configurable: true, get: () => 1_800_000_000_000 });
  // a held clock can be stepped: `n` drawn frames, `ms` each
  P.step = (n, ms) => { P.steps = { n, ms }; return P.waitFrames(n + 1); };

  // three.js tells its developer tools about each renderer and scene it makes: the only way in, and one that needs no page change
  const hook = new EventTarget();
  hook.addEventListener('observe', (e) => {
    const o = e.detail;
    if (o?.isScene) P.scenes.push(o);
    else if (o?.shadowMap && o.domElement) { P.renderers.push(o); watch(o); }
  });
  window.__THREE_DEVTOOLS__ = hook;

  const size = (s) => { let n = 0; s.traverse(() => n++); return n; };
  P.scene = () => (P.main ??= P.scenes.slice().sort((a, b) => size(b) - size(a))[0]);
  P.renderer = () => P.renderers.find((r) => r.domElement.isConnected) ?? P.renderers[0];
  const lens = (c) => ({ p: c.position.toArray(), q: c.quaternion.toArray(), fov: c.fov, aspect: c.aspect, zoom: c.zoom, m: c.projectionMatrix.toArray() });
  // Pins the page's own camera. The page sets its lens before it chooses its levels of detail, and draws after: a lens changed
  // only at the draw showed one view with the detail of another, differing from one load to the next. So the lens is ours at once.
  const own = (camera) => { if (camera && !Object.getOwnPropertyDescriptor(camera, 'fov')?.get) Object.defineProperty(camera, 'fov', { configurable: true, enumerable: true, get: () => P.pin.fov, set() {} }); };
  P.aim = (pin) => { P.pin = pin; own(window.__soulsEntity?.camera); };
  function watch(r) {
    const orig = r.render.bind(r);
    r.render = (scene, camera) => {
      if (P.main && scene === P.main && camera === window.__soulsEntity?.camera) {   // the page's own camera only: a probe or a mirror draws the scene with another
        const pin = P.pin;
        if (pin) {
          own(camera);
          camera.position.fromArray(pin.eye); camera.up.set(0, 1, 0); camera.lookAt(pin.at[0], pin.at[1], pin.at[2]);
          camera.zoom = 1; if (camera.view) camera.view.enabled = false; camera.updateProjectionMatrix();
          camera.updateMatrixWorld(true);
        }
        P.camera = camera;
      }
      P.draws++;
      return orig(scene, camera);
    };
  }

  // ---- frames: each of the page's animation callbacks, timed and, when asked, read back in the same task as its draw
  // `gap`: least milliseconds between frames while nothing is timed (the browser runs with its frame limit off)
  P.gap = 30; let ranAt = 0, frameOf = 0;
  window.requestAnimationFrame = (cb) => { const run = () => {
    const wait = P.timing ? 0 : P.gap - (realNow() - ranAt);
    if (wait > 1) return void setTimeout(() => raf(run), wait);
    ranAt = realNow();
    if (P.at !== null && P.steps?.n > 0 && P.frames !== frameOf) { P.steps.n--; P.at += P.steps.ms; frameOf = P.frames; }
    const before = P.draws, T = P.timing, t0 = realNow();
    if (T) T.begin();
    try { cb(P.now()); } finally {
      const drew = P.draws > before;
      if (T) T.end(drew, t0);
      if (drew) { P.frames++; if (P.camera) P.last = lens(P.camera); if (P.want) { const w = P.want; P.want = null; w(); } }
    }
  }; return raf(run); };
  P.waitFrames = (n) => new Promise((res) => { const to = P.frames + n, tick = () => (P.frames >= to ? res(P.frames) : raf(tick)); tick(); });
  P.shot = () => new Promise((res, rej) => { P.want = () => { try { res({ png: P.renderer().domElement.toDataURL('image/png'), lens: P.last }); } catch (e) { rej(e); } }; });

  // ---- frame time. Left alone with its frame limit off, the browser queues hundreds of frames for the GPU, and the interval
  // is the script's alone. So each frame ends by reading one pixel back, which waits until the GPU has drawn it: the
  // interval is then script and GPU one after the other, the GPU's own clock times this frame and no other, and the
  // script's time (`cpu`) holds no waiting.
  P.time = (count, warm = 20) => new Promise((res) => {
    const gl = P.renderer().getContext(), ext = gl.getExtension('EXT_disjoint_timer_query_webgl2');
    const out = { interval: [], cpu: [], gpu: [], disjoint: 0 }, px = new Uint8Array(4), pending = [];
    const read = () => { const was = gl.getParameter(gl.READ_FRAMEBUFFER_BINDING); gl.bindFramebuffer(gl.READ_FRAMEBUFFER, null); gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, px); gl.bindFramebuffer(gl.READ_FRAMEBUFFER, was); };
    const poll = () => { if (gl.getParameter(ext.GPU_DISJOINT_EXT)) { out.disjoint++; for (const p of pending.splice(0)) gl.deleteQuery(p); }
      while (pending.length && gl.getQueryParameter(pending[0], gl.QUERY_RESULT_AVAILABLE)) { const p = pending.shift(); out.gpu.push(gl.getQueryParameter(p, gl.QUERY_RESULT) / 1e6); gl.deleteQuery(p); } };
    let n = 0, last = 0, q = null;
    const finish = () => { P.timing = null; const t1 = realNow(), drain = () => { if (ext) poll(); if (pending.length && realNow() - t1 < 1500) raf(drain); else res(out); }; raf(drain); };
    P.timing = {
      begin() { if (ext && !gl.getQuery(ext.TIME_ELAPSED_EXT, gl.CURRENT_QUERY)) { q = gl.createQuery(); gl.beginQuery(ext.TIME_ELAPSED_EXT, q); } },
      end(drew, t0) {
        if (q) { gl.endQuery(ext.TIME_ELAPSED_EXT); if (drew && n >= warm) pending.push(q); else gl.deleteQuery(q); q = null; }
        if (!drew) return;
        const script = realNow() - t0; read(); n++;
        const now = realNow();
        if (n > warm) { out.cpu.push(script); out.interval.push(now - last); }
        last = now;
        if (n >= warm + count) finish();
      },
    };
  });

  // ---- one instant for every run: the page's clock and the seconds its sky has been moving, both landed on fixed values
  const skySeconds = () => { let v = null; P.scene().traverse((o) => { const u = [o.material].flat()[0]?.uniforms; if (v === null && u?.uBow?.value?.isVector4) v = u.uBow.value.z; }); return v; };
  P.align = async (clockMs, skyS) => {
    P.hold(); await P.waitFrames(3);
    const s = skySeconds(), first = 0.1;                       // the page takes at most 0.1 s from one frame
    if (s === null) { P.at = Math.max(P.at, clockMs); await P.waitFrames(3); return { sky: null, clock: P.at }; }
    let goal = skyS; while (goal < s + 2 * first) goal += 30;
    const rest = goal - s - first, n = Math.ceil(rest / 0.095), ms = (rest * 1000) / n;
    let end = clockMs + (goal - skyS) * 1000; while (end - rest * 1000 < P.at + 200) end += 60_000;
    P.at = end - rest * 1000; await P.waitFrames(2);
    const gap = P.gap; P.gap = 0; await P.step(n, ms); P.gap = gap; P.at = end; await P.waitFrames(2);
    return { sky: skySeconds(), clock: P.at };
  };
  /** Waits until two frames, `every` ms apart, are the same picture: nothing is loading, easing or moving. */
  P.still = async (every = 250, tries = 12) => {
    let a = await P.shot();
    for (let i = 1; i <= tries; i++) { await new Promise((r) => setTimeout(r, every)); await P.waitFrames(6); const b = await P.shot(); if (b.png === a.png) return { ...b, still: true, checks: i }; a = b; }
    return { ...a, still: false, checks: tries };
  };
  P.gpuName = () => { const gl = P.renderer().getContext(), x = gl.getExtension('WEBGL_debug_renderer_info'); return String(gl.getParameter(x ? x.UNMASKED_RENDERER_WEBGL : gl.RENDERER)); };
})();
