// The first look: stills and films of Build's boxes. Day and night, a bench and a windmill, on the grass and in a hall.
export async function look(c) {
  const { page, god, sleep, say, shot, out, join, build, pickKind, onScreen, glide, pointer, roll, cut, room, plain, A, HILL, facts, save } = c;
  const [x, z] = A, steps = facts.look = [];
  const view = (eye, at) => page.evaluate(([e, a]) => { const s = window.__soulsEntity; s.controls.target.set(...a); s.camera.position.set(...e); s.camera.lookAt(...a); s.controls.update?.(); }, [eye, at]);
  const note = () => page.locator('[data-build-note]').textContent({ timeout: 300 }).catch(() => null);
  const state = () => page.evaluate(() => window.__soulsEntity.scene.getObjectByName('edit-preview')?.userData.state ?? null);
  const still = async (n) => { await shot(page, join(out, `${n}.png`)); steps.push({ n, state: await state(), note: await note() }); save(); say('still', n, JSON.stringify(steps.at(-1))); };
  // each picture: what the box is and how much of its thing is drawn, so that a film can be read
  const log = () => page.evaluate(() => { window.__l17 = []; const f = () => { const e = window.__soulsEntity, b = e?.scene.getObjectByName('edit-preview'); window.__l17.push([Math.round(performance.timeOrigin + performance.now()), b?.userData.state ?? null, e?.layer?.drawn?.size ?? 0]); window.__l17raf = requestAnimationFrame(f); }; f(); });
  const logged = (n) => page.evaluate(() => { cancelAnimationFrame(window.__l17raf); const o = []; for (const r of window.__l17) if (!o.length || o.at(-1)[1] !== r[1] || o.at(-1)[2] !== r[2]) o.push(r); return { pictures: window.__l17.length, seconds: (window.__l17.at(-1)[0] - window.__l17[0][0]) / 1000, gaps: window.__l17.map((r, i, a) => i ? [r[0] - a[i - 1][0], r[1], r[0] - a[0][0]] : [0]).filter((g) => g[0] > 34), changes: o }; }).then((r) => { (facts.films ??= {})[n] = r; save(); say(n, 'pictures', r.pictures, 'in', r.seconds.toFixed(1), 's'); });
  const film = async (n, act) => { await pointer(); await roll(n); await log(); await sleep(500); try { await act(); } catch (e) { say(n, 'BROKE', String(e).slice(0, 300)); steps.push({ n, broke: String(e).slice(0, 300) }); } await sleep(900); await logged(n); await cut(); };
  const drag = async (from, to, ms) => { await glide(from, 500); await page.mouse.click(from[0], from[1]); await sleep(450); await page.mouse.down(); await glide(to, ms); await sleep(250); };
  const clear = async (kind, [cx, cz], r = 12) => { await god('select', '--kind', kind, '--area', [cx - r, cz - r, cx + r, cz + r].join(','), '--remove'); };
  // an eye round (tx, tz) with nothing tall near it or in between
  const clear_ = (tx, tz, far, up, prefer) => page.evaluate(([tx, tz, far, up, prefer]) => {
    const e = window.__soulsEntity, V = e.camera.position.constructor, rects = [];
    for (const d of e.layer.drawn.values()) { const lo = [1e9, 1e9, 1e9], hi = [-1e9, -1e9, -1e9]; d.obj.updateWorldMatrix(true, true); d.obj.traverse((o) => { const g = o.geometry; if (!g?.attributes?.position) return; if (!g.boundingBox) g.computeBoundingBox(); const b = g.boundingBox; for (const x of [b.min.x, b.max.x]) for (const y of [b.min.y, b.max.y]) for (const z of [b.min.z, b.max.z]) { const p = new V(x, y, z).applyMatrix4(o.matrixWorld).toArray(); p.forEach((v, i) => { lo[i] = Math.min(lo[i], v); hi[i] = Math.max(hi[i], v); }); } }); if (hi[0] - lo[0] < 60 && hi[1] - lo[1] > 1.5) rects.push([lo[0], lo[2], hi[0], hi[2]]); }
    let best = null; const y = e.layer.groundAt(tx, tz) ?? 0;
    for (let i = 0; i < 36; i++) { const a = i * Math.PI / 18, at = (k) => [tx + Math.sin(a) * far * k, tz + Math.cos(a) * far * k]; let s = 6; for (const k of [0.3, 0.5, 0.7, 0.85, 1, 1.1]) { const [px, pz] = at(k); for (const r of rects) s = Math.min(s, Math.hypot(Math.max(r[0] - px, 0, px - r[2]), Math.max(r[1] - pz, 0, pz - r[3]))); } s -= Math.abs(Math.atan2(Math.sin(a - prefer), Math.cos(a - prefer))) * 0.4; if (!best || s > best.s) best = { s, a, eye: [at(1)[0], y + up, at(1)[1]] }; }
    return best;
  }, [tx, tz, far, up, prefer]);
  const drawnAt = (origin) => page.evaluate((o) => window.__soulsEntity.layer.drawn.get(o)?.obj.position.toArray() ?? null, origin);
  const when = c.job.query.match(/hour=(\d+)/)?.[1] >= 20 ? 'night' : 'day';
  {
    // a bench on the grass: aimed, placed, dragged, turned, refused, removed
    await clear('eden:bench', A); await c.fly(x, 1, z, 14); await sleep(2500); const o = await clear_(x, z, 8.5, 3.6, 0.6), R = [Math.cos(o.a), -Math.sin(o.a)], F = [-Math.sin(o.a), -Math.cos(o.a)], P = (r, f) => [x + R[0] * r + F[0] * f, z + R[1] * r + F[1] * f]; say('eye', JSON.stringify(o)); await view(o.eye, [x, -0.5, z]); await sleep(1500);
    await build('place'); await pickKind('eden:bench');
    const p = await onScreen(P(-1.8, 0)[0], null, P(-1.8, 0)[1]), far = await onScreen(P(2.4, 0.8)[0], null, P(2.4, 0.8)[1]);
    await film(`${when}-bench`, async () => {
      await glide(far, 700); await glide(p, 1000); await sleep(300); await still(`${when}-bench-1-aim`);
      await page.mouse.click(p[0], p[1]); await sleep(1500); await still(`${when}-bench-2-stands`);
      await page.mouse.click(far[0], far[1]); await sleep(1300);
      await build('select');
      const s = await onScreen(P(-1.8, 0)[0], null, P(-1.8, 0)[1]), to = await onScreen(P(-0.4, 1.6)[0], null, P(-0.4, 1.6)[1]);
      await drag(s, to, 1100); await still(`${when}-bench-3-drag`); await page.mouse.up(); await sleep(1100);
      for (let i = 0; i < 4; i++) { await page.keyboard.press(']'); await sleep(420); } await sleep(500); await still(`${when}-bench-4-turned`);
      const s2 = to; await page.mouse.move(s2[0], s2[1]); await page.mouse.down(); await glide(far, 900); await sleep(300);
      await page.mouse.up(); await page.waitForFunction(() => window.__soulsEntity.scene.getObjectByName('edit-preview')?.userData.state === 'refused', null, { timeout: 4000, polling: 'raf' }).catch(() => say('no refusal seen')); await still(`${when}-bench-5-refused`); await sleep(1000);
      await page.keyboard.press('Delete'); await sleep(1200);
    });
    await clear('eden:bench', A);
    // a windmill: large
    const [hx, hz] = HILL; await clear('eden:windmill', HILL, 20); await c.fly(hx, 1, hz, 34); await sleep(2500); const v = await clear_(hx, hz, 36, 10, -0.6); await view(v.eye, [hx, 4.5, hz]); await sleep(2500);
    await build('place'); await pickKind('eden:windmill');
    const w = await onScreen(hx, null, hz), w0 = await onScreen(hx - 9, null, hz);
    await film(`${when}-windmill`, async () => { await glide(w0, 700); await glide(w, 1200); await sleep(300); await still(`${when}-windmill-1-aim`); await page.mouse.click(w[0], w[1]); await sleep(2200); await still(`${when}-windmill-2-stands`); });
    await clear('eden:windmill', HILL, 20);
    // in the hall: its own bench dragged and turned, then a lamp by hand
    if (room) {
      const h = room.house.at, T0 = room.things.find((t) => plain(t) === 'eden:bench'), D0 = await drawnAt(T0.origin); if (!D0) throw new Error('the hall bench is not drawn'); say('hall bench', JSON.stringify(D0), JSON.stringify(h));
      const cx = h[0], cz = h[2], away = (k) => [D0[0] + (cx - D0[0]) * k, D0[2] + (cz - D0[2]) * k]; await c.fly(cx, 1, cz, 12); await sleep(2500); const e0 = away(2.6); await view([e0[0], 2.5, e0[1]], [D0[0], 0.1, D0[2]]); await sleep(3000); await build('select');
      const s = await onScreen(D0[0], D0[1] + 0.42, D0[2]), q0 = away(0.55), q = await onScreen(q0[0], D0[1], q0[1]);
      await film(`${when}-hall`, async () => {
        await drag(s, q, 1100); await still(`${when}-hall-1-drag`); await page.mouse.up(); await sleep(1200);
        await page.keyboard.press('['); await sleep(450); await page.keyboard.press('['); await sleep(900); await still(`${when}-hall-2-stands`);
        await build('place'); await pickKind('eden:floor_lamp'); const l = await onScreen(D0[0], D0[1], D0[2]); await glide(l, 900); await sleep(300); await still(`${when}-hall-3-lamp-aim`); await page.mouse.click(l[0], l[1]); await sleep(1500); await still(`${when}-hall-4-lamp`);
      });
    }
  }
}

// The reader's mends on the built page (#10992): the words, a finger, a thing on a desk in a room, a thing with a size of its own.
export async function mends(c) {
  const { page, god, sleep, say, shot, out, join, build, pickKind, onScreen, openGod, glide, room, ground, A, facts, save } = c, [x, z] = A, r = facts.mends = {};
  const view = (eye, at) => page.evaluate(([e, a]) => { const s = window.__soulsEntity; s.controls.target.set(...a); s.camera.position.set(...e); s.camera.lookAt(...a); s.controls.update?.(); }, [eye, at]);
  const line = () => page.evaluate(() => { const e = document.querySelector('[data-build-note]'); return e ? { text: e.textContent, name: e.dataset.refused ?? null } : null; });
  const state = () => page.evaluate(() => { const o = window.__soulsEntity.scene.getObjectByName('edit-preview'); return o?.userData.state ?? null; });
  const chosen = () => page.evaluate(() => document.querySelector('[data-build-selected]')?.textContent.slice(0, 40) ?? null);
  const drawn = () => page.evaluate(() => window.__soulsEntity.layer.drawn.size);
  const say_ = (k, v) => { r[k] = v; save(); say(k, JSON.stringify(v)); };
  const part = async (n, f) => { try { await f(); } catch (e) { say_(`${n} BROKE`, String(e).slice(0, 400)); await shot(page, join(out, `${n}-broke.png`)).catch(() => {}); } };
  await god('select', '--kind', 'eden:bench', '--area', [x - 10, z - 10, x + 10, z + 10].join(','), '--remove'); await c.fly(x, 1, z, 12); await sleep(3000); await view([x, 6, z + 8], [x, 0, z]); await sleep(1500);
  await part('words', async () => {
    await build('place'); await pickKind('eden:bench'); const p = await onScreen(x - 2, null, z), q = await onScreen(x + 2, null, z);
    await glide(p, 300); await page.mouse.click(...p); await sleep(1500); say_('after placing', await line());
    await glide(q, 300); await page.mouse.click(...q); await sleep(1500);
    await build('select'); say_('after another mode', await line());
    await page.mouse.click(...p); await sleep(400); await page.keyboard.press(']'); await sleep(900); say_('after turning', await line());
    await page.mouse.move(...p); await page.mouse.down(); await glide(q, 600); say_('while dragging', await line()); await page.mouse.up(); await sleep(1800); say_('refused', await line()); await shot(page, join(out, 'mends-1-refused.png'));
  });
  await part('undo', async () => {
    // the panel's own Undo and Redo, refused: nothing to redo, then undone until nothing is left
    const says = () => page.evaluate(() => [...document.querySelectorAll('[data-god-modal] [role="status"], [data-god-modal] .gm-note, [data-god-modal] .gm-error')].map((e) => e.textContent.trim()).filter(Boolean).slice(0, 6));
    await openGod(); await sleep(1500); await page.locator('[data-redo]').first().click(); await sleep(2500); say_('redo refused', await says()); await shot(page, join(out, 'mends-2-redo.png'));
    const seen = []; for (let i = 0; i < 12; i++) { const b = page.locator('[data-undo]').first(); if (!await b.isEnabled().catch(() => false)) break; await b.click(); await sleep(1500); seen.push((await says()).join(' | ').slice(0, 200)); if (/is left to undo|Refused|did not take/.test(seen.at(-1))) break; } say_('undo until refused', seen); await shot(page, join(out, 'mends-2-undo.png')); await page.keyboard.press('Escape'); await sleep(500);
  });
  await part('own size', async () => {
    await god('select', '--kind', 'eden:bench', '--area', [x - 10, z - 10, x + 10, z + 10].join(','), '--remove');
    const a = (await god('batch', JSON.stringify([{ op: 'place', name: 1, kind: 'eden:bench', in: ground, at: [x - 2, 0, z], on_ground: true, fields: { 1: { hex: Buffer.from('e_5a17b0c4').toString('hex') } } }, { op: 'set', node: 1, field: 23, value: 1500000 }]))).answer; say_('a bench half as large again', { ok: a?.ok, code: a?.code, detail: a?.detail?.slice?.(0, 200) }); await sleep(2500);
    await build('select'); const s = await onScreen(x - 2, 0.5, z), t = await onScreen(x + 1.5, null, z + 1); await page.mouse.click(...s); await sleep(400); say_('chosen, large bench', await chosen());
    await page.mouse.move(...s); await page.mouse.down(); await glide(t, 700); await sleep(200); say_('its box', await page.evaluate(() => { const o = window.__soulsEntity.scene.getObjectByName('edit-preview'), d = window.__soulsEntity.layer.drawn.get('e_5a17b0c4')?.obj; let m = null; o?.traverse((c) => { if (c.isMesh && c.visible && (!m || c.scale.length() > m.scale.length())) m = c; }); return { state: o?.userData.state, thing: d?.scale.x, box: m?.scale.toArray().map((v) => +v.toFixed(3)) }; })); await shot(page, join(out, 'mends-3-own-size.png')); await page.mouse.up(); await sleep(1500); await shot(page, join(out, 'mends-4-own-size-stands.png'));
  });
  await part('on a desk', async () => {
    const plain = (t) => t.kind.split('@')[0], d = room.things.find((t) => plain(t) === 'eden:desk'); let a;
    for (const k of ['eden:vase', 'eden:mug', 'eden:book']) { a = (await god('place', k, '--on', d.id)).answer; if (a?.ok) { r.small = k; break; } } say_('a small thing on the desk', { kind: r.small, ok: a?.ok, code: a?.code, detail: a?.detail?.slice?.(0, 200) }); if (!a?.ok) return; await sleep(2500);
    const at = await page.evaluate(([o]) => window.__soulsEntity.layer.drawn.get(o)?.obj.position.toArray(), [d.origin]);
    const top = await page.evaluate(([[dx, dy, dz], k]) => { const m = window.__soulsEntity.layer.model; let best = null; for (const e of m.entities.values()) if (e.p && String(e.def).includes(k.split(':')[1])) { const w = Math.hypot(e.p[0] - dx, e.p[2] - dz); if (!best || w < best.w) best = { w, p: [...e.p], def: e.def }; } return best; }, [at, r.small]); say_('where it is', { desk: at, small: top });
    const h = room.house.at, cx = h[0], cz = h[2], e0 = [at[0] + (cx - at[0]) * 1.6, at[2] + (cz - at[2]) * 1.6]; await c.fly(cx, 1, cz, 12); await sleep(2500); await view([e0[0], 2.4, e0[1]], [at[0], 0.8, at[2]]); await sleep(2500); await build('select');
    const v = await onScreen(top.p[0], top.p[1] + 0.08, top.p[2]); await glide(v, 300); await page.mouse.click(...v); await sleep(700); say_('a click on it chooses', await chosen()); await shot(page, join(out, 'mends-5-on-the-desk.png'));
    const w = await onScreen(at[0], 0.4, at[2]); await page.mouse.click(...w); await sleep(700); say_('a click on the desk chooses', await chosen());
  });
  await part('finger', async () => {
    await c.fly(x, 1, z, 12); await sleep(2000); await page.setViewportSize({ width: 412, height: 860 }); const cdp = await page.context().newCDPSession(page); await cdp.send('Emulation.setTouchEmulationEnabled', { enabled: true, maxTouchPoints: 5 }); await sleep(1500); await view([x, 9, z + 12], [x, 0, z]); await sleep(1000);
    await build('place'); await pickKind('eden:bench'); await page.evaluate(() => { window.__kinds = []; addEventListener('pointerdown', (e) => window.__kinds.push(e.pointerType), true); addEventListener('pointercancel', () => window.__kinds.push('cancel'), true); });
    const touch = (type, p) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: p ? [{ x: p[0], y: p[1] }] : [] }), P = [120, 330], eye = () => page.evaluate(() => { const k = window.__soulsEntity.camera; return [...k.position.toArray(), ...k.quaternion.toArray()].map((v) => Math.round(v * 1000) / 1000); });
    const e1 = await eye(), n1 = await drawn(); await touch('touchStart', P); for (let i = 1; i <= 12; i++) { await touch('touchMove', [P[0] + i * 9, P[1] + i * 3]); await sleep(30); } const during = await state(); await touch('touchEnd'); await sleep(500);
    say_('a finger turned the camera', { pointer: await page.evaluate(() => window.__kinds), moved: [e1, await eye()], during, after: await state(), placed: (await drawn()) - n1 }); await shot(page, join(out, 'mends-6-finger-lifted.png'));
    const n2 = await drawn(); await view([x, 9, z + 12], [x, 0, z]); await sleep(800); const t = await onScreen(x, null, z + 2); await touch('touchStart', t); await sleep(60); await touch('touchEnd'); await sleep(2200); say_('a tap placed', { more: (await drawn()) - n2, note: await line(), box: await state() }); await shot(page, join(out, 'mends-7-tapped.png'));
  });
}
