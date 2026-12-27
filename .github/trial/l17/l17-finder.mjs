// TRIAL, never merged: pictures in Build's finder, by mouse and by finger (#11506).
import { writeFileSync } from 'node:fs';
export async function finder(c) {
  const { page, god, sleep, say, shot, out, join, build, onScreen, A, facts, save, job, work, roll, cut } = c, [x, z] = A, F = facts.finder = { finds: [] }, phone = (job.size?.[0] ?? 1280) < 600, tag = phone ? 'phone' : 'computer';
  const view = (eye, at) => page.evaluate(([e, a]) => { const s = window.__soulsEntity; s.controls.target.set(...a); s.camera.position.set(...e); s.camera.lookAt(...a); s.controls.update?.(); }, [eye, at]);
  let cdp = null; if (phone) { cdp = await page.context().newCDPSession(page); await cdp.send('Emulation.setTouchEmulationEnabled', { enabled: true, maxTouchPoints: 5 }); }
  const touch = (type, p) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: p ? [{ x: p[0], y: p[1] }] : [] });
  // where the mouse or the finger is, seen in the film
  const mark = (p, on = true) => page.evaluate(([q, o, f]) => { let m = document.getElementById('l17-mark'); if (!m) { m = document.createElement('div'); m.id = 'l17-mark'; document.body.append(m); } const d = f ? 40 : 16; m.style.cssText = `position:fixed;z-index:99999;pointer-events:none;left:${q[0] - d / 2}px;top:${q[1] - d / 2}px;width:${d}px;height:${d}px;border-radius:50%;background:rgba(240,120,60,${o ? .75 : .3});border:2px solid #fff`; }, [p, on, phone]);
  let was = [phone ? 195 : 640, 420];
  const go = async (p) => { const a = was; for (let i = 1; i <= 24; i++) { const k = i / 24, s = k * k * (3 - 2 * k), q = [a[0] + (p[0] - a[0]) * s, a[1] + (p[1] - a[1]) * s]; if (!phone) await page.mouse.move(...q); await mark(q, false); await sleep(14); } was = p; };
  const tap = async (p) => { await go(p); await mark(p); if (phone) { await touch('touchStart', p); await sleep(60); await touch('touchEnd'); } else await page.mouse.click(...p); F.clicks = (F.clicks ?? 0) + 1; await sleep(120); await mark(p, false); };
  const middle = async (sel) => { const b = await page.locator(sel).first().boundingBox(); return b && [b.x + b.width / 2, b.y + b.height / 2]; };
  const tiles = () => page.evaluate(() => { const box = document.querySelector('[data-build-kinds]'), r = box.getBoundingClientRect(); return { panel: document.querySelector('[data-build-bar]').getBoundingClientRect().toJSON(), all: [...box.querySelectorAll('[data-build-pick]')].map((b) => { const t = b.getBoundingClientRect(); return { kind: b.dataset.buildPick.split('@')[0], drawn: !!b.querySelector('img')?.complete, says: b.innerText, seen: t.bottom > r.top + 4 && t.top < r.bottom - 4 }; }) }; });
  const spent = () => page.evaluate(() => window.__kindPictures ? { ...window.__kindPictures.spent } : null);
  const frames = async (n, f) => { await page.evaluate(() => { const r = window.__fr = []; let l = performance.now(); window.__fs = false; const g = () => { const t = performance.now(); r.push(t - l); l = t; if (!window.__fs) requestAnimationFrame(g); }; requestAnimationFrame(g); }); await f(); const r = await page.evaluate(() => { window.__fs = true; return window.__fr; }); r.sort((a, b) => a - b); const o = { n: r.length, median: +r[r.length >> 1].toFixed(1), p95: +r[Math.floor(r.length * .95)].toFixed(1), worst: +r.at(-1).toFixed(1), over50: r.filter((v) => v > 50).length }; (F.frames ??= {})[n] = o; say('frames', n, JSON.stringify(o)); save(); };
  const scroll = async (ms) => { const n = Math.round(ms / 50); for (let i = 0; i < n; i++) { await page.evaluate(([k]) => { const b = document.querySelector('[data-build-kinds]'); b.scrollTop = b.scrollHeight * k; }, [(i + 1) / n]); await sleep(50); } };
  await god('select', '--area', [x - 7, z - 7, x + 7, z + 7].join(','), '--kind', 'eden:bench', '--remove'); await c.fly(x, 1, z, 12); await sleep(3000); await view(phone ? [x, 7, z + 10] : [x, 5, z + 9], [x, 0, z + (phone ? 2.5 : 0.5)]); await sleep(3000);
  await frames('nothing open', () => sleep(4000));
  // opened: what is in view without a key pressed
  const t0 = Date.now(); await build('place'); F.barMs = Date.now() - t0;
  const all = await page.waitForFunction(() => { const b = document.querySelector('[data-build-kinds]'); if (!b) return false; const r = b.getBoundingClientRect(), v = [...b.querySelectorAll('[data-build-pick]')].filter((t) => { const q = t.getBoundingClientRect(); return q.bottom > r.top + 4 && q.top < r.bottom - 4; }); return v.length > 3 && v.every((t) => t.querySelector('img')?.complete) ? v.length : false; }, null, { timeout: 25_000, polling: 50 }).then((h) => h.jsonValue(), () => null);
  F.allInViewMs = Date.now() - t0; F.inView = all; const T = await tiles(); F.first = T.all.slice(0, 24).map((k) => k.kind + (k.drawn ? '' : ' (name)')); F.panel = T.panel; F.spentFirst = await spent(); say('first', F.allInViewMs, all, JSON.stringify(F.first)); await shot(page, join(out, `${tag}-1-opened.png`)); save();
  await sleep(2500); await shot(page, join(out, `${tag}-2-a-moment-later.png`));
  // sixty kinds scrolled through, cold; and again
  await frames('scrolled, cold', () => scroll(8000)); await sleep(3000); F.spentScroll = await spent(); await shot(page, join(out, `${tag}-3-scrolled.png`)); say('spent', JSON.stringify(F.spentScroll)); save();
  await frames('scrolled, again', () => scroll(8000)); await page.evaluate(() => { document.querySelector('[data-build-kinds]').scrollTop = 0; }); await sleep(1500);
  F.kept = await page.evaluate(() => [...window.__kindPictures.made.values()].filter((p) => p.url).length); F.memory = await page.evaluate(() => performance.memory?.usedJSHeapSize ?? null);
  // many kinds, page by page of a search: what is drawn and what stays a name
  F.search = {}; for (const w of ['chair', 'table', 'sign', 'house', 'together', 'tree', 'bread', 'fence']) { await page.locator('[data-build-search]').fill(w); await sleep(3500); const v = await tiles(); F.search[w] = v.all.filter((k) => k.seen).map((k) => k.kind.split(':')[1] + (k.drawn ? '' : ' (name)')); await shot(page, join(out, `${tag}-4-${w}.png`)); }
  F.spentSearch = await spent(); await page.locator('[data-build-search]').fill(''); await sleep(800); save();
  // a kind of the creator's own, made by the agent while Build is open
  writeFileSync(join(work, 'kit.json'), JSON.stringify({ name: 'red-mushroom-stool', shapes: [{ kind: 'cylinder', at: [0, 0.2, 0], r: 0.09, h: 0.4, color: '#f1e6d0' }, { kind: 'sphere', at: [0, 0.42, 0], r: 0.24, color: '#c7362b' }] }));
  const t1 = Date.now(), own = await god('define-kit', join(work, 'kit.json'), '--ns', 'yard'); F.own = { ok: own.answer?.ok ?? null, code: own.answer?.code, detail: String(own.answer?.detail ?? own.err).slice(0, 200), answeredMs: own.end - t1 };
  const at = await page.waitForFunction(() => { const t = [...document.querySelectorAll('[data-build-pick]')].findIndex((b) => b.dataset.buildPick.startsWith('yard:') && b.querySelector('img')?.complete); return t >= 0 ? t + 1 : false; }, null, { timeout: 20_000, polling: 50 }).then((h) => h.jsonValue(), () => null);
  F.own.drawnMs = Date.now() - own.end; F.own.place = at; say('own', JSON.stringify(F.own)); await shot(page, join(out, `${tag}-5-own.png`)); save();
  // the film: three things found and placed, one by its picture at the top, one of the creator's own, one by a word
  await roll(`film-${tag}`); await sleep(900);
  const place = async (n, kind, spot, word) => {
    const s = Date.now(), k0 = F.clicks ?? 0;
    if (word) { await tap(await middle('[data-build-search]')); await page.locator('[data-build-search]').pressSequentially(word, { delay: 90 }); await sleep(500); }
    const sel = kind ? `[data-build-pick^="${kind}@"]` : '[data-build-pick]:nth-of-type(3)', q = await middle(sel); if (!q) { F.finds.push({ n, lost: kind }); return; }
    const what = await page.locator(sel).first().getAttribute('data-build-pick'); await tap(q); await sleep(250); await tap(await onScreen(x + spot[0], null, z + spot[1]));
    const note = await page.waitForFunction(() => { const t = document.querySelector('[data-build-note]')?.textContent ?? ''; return /Placed|can.t|not/i.test(t) ? t : false; }, null, { timeout: 8000, polling: 30 }).then((h) => h.jsonValue(), () => null);
    F.finds.push({ n, kind: what?.split('@')[0], note, ms: Date.now() - s, clicks: F.clicks - k0 }); await sleep(1500); await shot(page, join(out, `${tag}-6-placed-${n}.png`));
    if (word) { await page.locator('[data-build-search]').fill(''); await sleep(400); }
  };
  await place(1, 'yard:red_mushroom_stool', [-1.2, 0.8]).catch((e) => F.finds.push(String(e).slice(0, 200))); await place(2, null, [1.4, -0.6]).catch((e) => F.finds.push(String(e).slice(0, 200))); await place(3, 'eden:guitar', [0.2, 1.2], 'guitar').catch((e) => F.finds.push(String(e).slice(0, 200)));
  await sleep(800); await cut(); F.spent = await spent(); say('finds', JSON.stringify(F.finds)); save();
  // opened again: what was placed last is first
  await page.locator('[data-build-close]').click(); await sleep(500); await build('place'); await sleep(2500); F.again = (await tiles()).all.slice(0, 6).map((k) => k.kind); await shot(page, join(out, `${tag}-7-opened-again.png`)); save();
}
