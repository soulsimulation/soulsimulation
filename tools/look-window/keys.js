// In the page, before its own scripts: the dark screen while it opens, and the keys. Nothing here writes on the screen.
(() => {
  if (window.top !== window || !/^https?:$/.test(location.protocol)) return;
  const C = window.__lookConfig, T0 = performance.now(), wait = (ms) => new Promise((r) => setTimeout(r, ms));
  const W = window.__lookWindow = { open: false, going: false, missing: [], log: {}, long: [], state: null, bloom: false };
  const cover = document.createElement('div'); cover.style.cssText = `position:fixed;inset:0;z-index:2147483647;background:${C.dark};opacity:1;cursor:none;`;
  const ground = document.createElement('style'); ground.textContent = `html,body{background:${C.dark}!important}`;
  const bare = document.createElement('style'); bare.textContent = 'body *{visibility:hidden!important}canvas.look-seen{visibility:visible!important}*{scrollbar-width:none}';
  const lay = () => { const d = document.documentElement; if (!d) return false; if (!cover.isConnected && !W.open) d.append(cover); if (!ground.isConnected) d.append(ground); if (!bare.isConnected && !W.state?.buttons) d.append(bare); return true; };
  if (!lay()) { const o = new MutationObserver(() => { if (lay()) o.disconnect(); }); o.observe(document, { childList: true }); }
  document.addEventListener('DOMContentLoaded', lay);
  const fade = (to, seconds) => new Promise((done) => { if (to) { cover.style.transition = 'none'; cover.style.opacity = 0; document.documentElement.append(cover); void cover.offsetWidth; } cover.style.transition = `opacity ${seconds}s ease-in-out`; cover.style.opacity = to; setTimeout(done, seconds * 1000 + 60); });
  const say = (t) => void window.__lookSay(t);

  // Both pages are drawn with the same number of pixels, 1920x1080 at most, and neither makes its picture coarser when it is slow: what
  // differs between them is the look. The lens is the first page's.
  function size() {
    const a = window.__soulsAdaptive, r = a?.renderer, c = r?.domElement; if (!c?.clientWidth) return; c.classList.add('look-seen');
    const want = Math.min(devicePixelRatio, 2, Math.sqrt(1920 * 1080 / (c.clientWidth * c.clientHeight))); a.frame = () => {}; if (Math.abs(r.getPixelRatio() - want) > 0.001) { a.ratio = want; r.setPixelRatio(want); }
  }
  function lens() {
    const c = window.__soulsEntity?.camera, fov = W.state?.fov; if (!c || !fov || c.lookLens || Math.abs(c.fov - fov) < 0.01) return; c.lookLens = true;
    Object.defineProperty(c, 'fov', { get: () => fov, set() {}, configurable: true, enumerable: true }); c.updateProjectionMatrix();
  }
  addEventListener('resize', () => setTimeout(size, 50));

  let probe = null, busy = false, laid = '';
  async function apply() {                     // the page forgets these when it mounts again
    lay(); size(); lens(); if (!W.state) return; if (W.state.minute !== null) window.__tryMinute = W.state.minute; else delete window.__tryMinute;
    const p = window.__soulsLookNext, want = JSON.stringify([W.state.mode, W.state.bloom]); if (W.state.mode === 'before' || !p || busy || (p === probe && laid === want)) return; busy = true;
    try { if (p !== probe) await p.set(true); await p.values(null); if (W.state.bloom) await p.values({ bloom: C.bloom }); probe = p; laid = want; } catch (e) { say(`The look did not switch: ${e}`); }
    busy = false;
  }
  setInterval(() => void apply(), 400);

  let last = 0, quick = 0; const beat = (t) => { const ms = t - last; last = t; quick = ms < 120 ? quick + 1 : 0; if (W.open) { W.long.push(+ms.toFixed(1)); if (W.long.length > 900) W.long.shift(); } requestAnimationFrame(beat); }; requestAnimationFrame(beat);
  const asked = (new URLSearchParams(location.search).get('eye') ?? '').split(',').map(Number);
  const near = () => { const c = window.__soulsEntity?.camera; return !!c && Math.hypot(...c.position.toArray().map((v, i) => v - asked[i])) < 1.5; };
  const lamps = () => window.__soulsLiving?.lights ?? 0; let lampsWere = -1, lampsSince = 0;
  // things come in after the page calls itself done: what is drawn, and the shapes it is made of, must have stayed the same for a while
  let drawnWas = '', drawnSince = performance.now(); const drawn = () => { const s = window.__soulsEntity, m = window.__soulsAdaptive?.renderer?.info?.memory; return `${s?.layer?.drawn?.size} ${m?.geometries} ${m?.textures}`; };
  setInterval(() => { const n = drawn(); if (n !== drawnWas) { drawnWas = n; drawnSince = performance.now(); (W.drawnLog ??= []).push([+(drawnSince / 1000).toFixed(1), n]); } }, 150);
  const still = W.still = (ms) => performance.now() - drawnSince > ms && files.busy === 0;
  let files = { busy: 1, for: 0, hour: true };
  const tests = {
    'the world': () => performance.getEntriesByName('sim:card-done').length > 0,
    'the camera': near,
    'files on their way': () => files.busy === 0 && files.for > 1200,
    'everything drawn': () => still(W.state?.mode === 'after' ? 5500 : 2200),   // the new look lays its kept shade over the finished things in the 4 s after them
    'the lamps': () => { const n = lamps(), t = performance.now(); if (n !== lampsWere) { lampsWere = n; lampsSince = t; } return t - lampsSince > 1500 && (C.mostLamps === null || n <= C.mostLamps); },
    'the look': () => W.state?.mode === 'before' || (!!probe && !busy),
  };
  const go = (state, view) => window.__lookGo(state, view);
  (async () => {
    W.state = await window.__lookState(); void apply();
    for (;;) {
      files = await window.__lookQuiet().catch(() => files); const t = performance.now() - T0;
      W.missing = Object.entries(tests).filter(([n, f]) => { let ok = false; try { ok = f(); } catch { /* not there yet */ } if (ok) W.log[n] ??= +(t / 1000).toFixed(1); else delete W.log[n]; return !ok; }).map(([n]) => n);
      if (!W.missing.length) break;
      // everything but the lamps for a while: old and new things lie over each other. A fresh page puts it right.
      if (W.missing.join() === 'the lamps' && t > 25_000 && W.state.again < 2) { say(`The page still draws a building that is gone (${lamps()} lamps): it opens again.`); return go({ ...W.state, again: W.state.again + 1 }, null); }
      if (t > C.seconds.most * 1000 && window.__soulsEntity?.camera) break; await wait(150);
    }
    if (!files.hour && W.state.minute !== null && !/[?&]hour=/.test(location.search)) return go({ ...W.state, byAddress: true }, null);   // this page takes its hour from the address only
    { quick = 0; const until = performance.now() + 12_000; while (quick < 30 && performance.now() < until) await wait(50); }
    if (W.missing.length) say(`Shown without waiting longer for: ${W.missing.join(', ')}.`);
    W.shown = +((performance.now() - T0) / 1000).toFixed(1); void window.__lookShown(W.state, W.shown); await fade(0, C.seconds.in); W.open = true; cover.remove();
  })();

  setInterval(async () => { if (W.open) files = await window.__lookQuiet().catch(() => files); }, 300);
  const view = () => { const w = window.__soulsEntity, c = w.camera; return { position: c.position.toArray(), direction: c.getWorldDirection(c.position.clone()).toArray(), target: w.controls?.target?.toArray() ?? null, fov: c.fov }; };
  W.view = view;
  async function change(state) {               // a new page where the world is another one, in place where only the glow is
    if (state.mode === W.state.mode) { W.state = state; void window.__lookKeep(state); return void apply(); }
    W.going = true; const v = view(); await fade(1, C.seconds.out); await go({ ...state, again: 0 }, v);
  }
  async function hour(minute) {
    W.state = { ...W.state, minute }; void window.__lookKeep(W.state); if (files.hour) return void apply();
    W.going = true; const v = view(); await fade(1, C.seconds.out); await go(W.state, v);
  }
  function place(i) { const w = window.__soulsEntity, p = C.places[i]; if (!p || !w?.controls) return; w.camera.position.fromArray(p.eye); w.controls.target.fromArray(p.at); w.controls.update?.(); say(p.name); }
  function buttons() { W.state = { ...W.state, buttons: !W.state.buttons }; void window.__lookKeep(W.state); if (W.state.buttons) bare.remove(); else lay(); }
  const KEYS = { Space: () => change(C.next(W.state, 'Space')), KeyB: () => change(C.next(W.state, 'KeyB')), KeyU: buttons, ...Object.fromEntries(Object.entries(C.hours).map(([k, [name, m]]) => [k, () => { say(name); return hour(m); }])), ...Object.fromEntries(C.placeKeys.map((k, i) => [k, () => place(i)])) };
  const typing = (e) => /^(INPUT|TEXTAREA|SELECT)$/.test(e.target?.tagName ?? '') || e.target?.isContentEditable;
  for (const kind of ['keydown', 'keyup']) window.addEventListener(kind, (e) => { const f = KEYS[e.code]; if (!f || e.ctrlKey || e.metaKey || e.altKey || typing(e)) return; e.preventDefault(); e.stopImmediatePropagation(); if (kind === 'keydown' && !e.repeat && W.open && !W.going) void f(); }, true);
})();
