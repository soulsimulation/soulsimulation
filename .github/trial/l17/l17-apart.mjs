// Build's boxes as a part of their own (#10992): fetched only with the switch on, the first box in time, late, and never.
export async function apart(c) {
  const { page, god, fly, sleep, say, shot, out, join, build, pickKind, onScreen, glide, waitLive, A, facts, save } = c, [x, z] = A, r = facts.apart = {}, asked = [];
  const note = (k, v) => { r[k] = v; save(); say(k, JSON.stringify(v)); };
  page.on('request', (q) => { if (/edit-preview/.test(q.url())) asked.push(q.url().split('/').pop()); });
  const on = /boxes=1/.test(await page.evaluate(() => location.search)); note('boxes are on', on);
  const clear = () => god('select', '--kind', 'eden:bench', '--area', [x - 10, z - 10, x + 10, z + 10].join(','), '--remove');
  const view = () => page.evaluate(([e, a]) => { const s = window.__soulsEntity; s.controls.target.set(...a); s.camera.position.set(...e); s.camera.lookAt(...a); s.controls.update?.(); }, [[x, 6, z + 8], [x, 0, z]]);
  const ready = async () => { await fly(x, 1, z, 12); await sleep(3000); await view(); await sleep(1200); };
  const watch = () => page.evaluate(() => { const w = window.__apart = { from: null, box: null, press: null }; addEventListener('pointermove', (e) => { if (e.target.tagName === 'CANVAS') w.from ??= performance.now(); }, true);
    const f = () => { const o = window.__soulsEntity.scene.getObjectByName('edit-preview'); if (w.box === null && o?.userData.state === 'aim') w.box = performance.now(); requestAnimationFrame(f); }; f(); });
  const seen = () => page.evaluate(() => { const w = window.__apart, l = performance.getEntriesByType('resource').filter((e) => /edit-preview/.test(e.name)).at(-1); return { moved: w.from && Math.round(w.from), box: w.box && Math.round(w.box), after: w.from && w.box ? Math.round(w.box - w.from) : null, asked: l ? Math.round(l.startTime) : null, here: l ? Math.round(l.responseEnd) : null, bytes: l?.encodedBodySize ?? null, state: window.__soulsEntity.scene.getObjectByName('edit-preview')?.userData.state ?? null, same: window.__same ?? null }; });
  const line = () => page.locator('[data-build-note]').textContent({ timeout: 300 }).catch(() => null), drawn = () => page.evaluate(() => window.__soulsEntity.layer.drawn.size);
  const again = async () => { await page.reload(); await waitLive(page, 120); await page.waitForFunction(() => window.__soulsEntity?.camera && window.__soulsEntity.layer?.model?.entities?.size, null, { timeout: 90_000 }); await page.waitForSelector('[data-god-open], [aria-label^="God mode"]', { timeout: 30_000 }); await sleep(5000); await page.evaluate(() => { window.__same = 1; }); };
  const works = async (tag) => { // placed, chosen, dragged, turned, refused, removed, by hand
    const p = await onScreen(x - 2, null, z), q = await onScreen(x + 1, null, z + 1), n0 = await drawn(), w = {};
    await glide(p, 300); await page.mouse.click(...p); await sleep(2000); w.placed = [(await drawn()) - n0, await line()];
    await build('select'); await glide(q, 200); const s = await onScreen(x - 2, 0.42, z); await page.mouse.click(...s); await sleep(500);
    await page.mouse.move(...s); await page.mouse.down(); await glide(q, 500); await page.mouse.up(); await sleep(2000); w.moved = await line();
    await page.keyboard.press(']'); await sleep(1500); w.turned = await line(); await page.keyboard.press('Delete'); await sleep(2000); w.removed = [(await drawn()) - n0, await line()]; note(tag, w); };
  await clear(); await ready(); await page.evaluate(() => { window.__same = 1; }); await watch();
  note('asked for before Build is open', [...asked]);
  const o = Date.now(); await build('place'); await pickKind('eden:bench'); note('Build open and a kind chosen, ms', Date.now() - o); await glide(await onScreen(x + 2, null, z), 400); await sleep(1500);
  note('the first box', await seen()); note('asked for', [...asked]); await shot(page, join(out, 'apart-1-first.png')); await works('works');
  if (!on) return;
  const chunk = /edit-preview[^/]*\.js/;
  let free; const held = new Promise((f) => { free = f; }); await page.route(chunk, async (q) => { await held; await q.continue(); });
  await clear(); await again(); await ready(); await watch(); await build('place'); await pickKind('eden:bench'); await works('works while the part is on its way');
  await build('place'); await pickKind('eden:bench'); await glide(await onScreen(x + 2, null, z), 300); await sleep(500); note('before it comes', await seen()); const f0 = await page.evaluate(() => performance.now()); free(); await sleep(1500); const e = await seen(); note('it comes, the pointer at rest', { ...e, boxAfterRelease: e.box && Math.round(e.box - f0) });
  await page.unroute(chunk); let gone = 0; await page.route(chunk, (q) => { gone++; return q.abort(); });
  await clear(); await again(); await ready(); await watch(); await build('place'); await pickKind('eden:bench'); await works('works when it never comes'); note('it never came', { gone, ...(await seen()) }); await shot(page, join(out, 'apart-2-never.png'));
  await page.unroute(chunk); await clear(); await again();
}
