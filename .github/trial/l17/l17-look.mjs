// TRIAL, never merged: Build's boxes on a creator's page as it comes, by mouse and by finger (#10991).
export async function show(c) {
  const { page, god, sleep, say, shot, out, join, build, pickKind, onScreen, openGod, A, facts, save, job } = c, [x, z] = A, steps = facts.show = [], phone = (job.size?.[0] ?? 1280) < 600, tag = phone ? 'phone' : 'computer';
  const view = (eye, at) => page.evaluate(([e, a]) => { const s = window.__soulsEntity; s.controls.target.set(...a); s.camera.position.set(...e); s.camera.lookAt(...a); s.controls.update?.(); }, [eye, at]);
  const see = () => page.evaluate(([ax, az]) => { const e = window.__soulsEntity, b = e.scene.getObjectByName('edit-preview'), n = document.querySelector('[data-build-note]'); return { box: b?.userData.state ?? null, shown: b?.children.filter((o) => o.visible).length ?? 0, note: n?.textContent ?? null, bad: n?.dataset.buildNote === 'refused', drawn: e.layer.drawn.size, benches: [...e.layer.model.entities.values()].filter((q) => /bench/.test(String(q.def)) && q.p && Math.hypot(q.p[0] - ax, q.p[2] - az) < 5).map((q) => { const o = e.layer.drawn.get(q.id)?.obj; return o ? [+o.position.x.toFixed(2), +o.position.z.toFixed(2), Math.round(2 * Math.atan2(o.quaternion.y, o.quaternion.w) * 57.3)] : null; }), chosen: document.querySelector('[data-build-selected]')?.dataset.buildSelected ?? null }; }, [x, z]);
  const still = async (n) => { const s = { n, ...await see() }; steps.push(s); save(); await shot(page, join(out, `${tag}-${n}.png`)); say(tag, JSON.stringify(s)); return s; };
  const box = (list) => page.evaluate((l) => new Promise((ok) => { const t = performance.now(), f = () => { const s = window.__soulsEntity.scene.getObjectByName('edit-preview')?.userData.state; if (l.includes(s) || performance.now() - t > 4000) ok(s ?? null); else requestAnimationFrame(f); }; f(); }), list);
  let cdp = null; if (phone) { cdp = await page.context().newCDPSession(page); await cdp.send('Emulation.setTouchEmulationEnabled', { enabled: true, maxTouchPoints: 5 }); }
  const touch = (type, p) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: p ? [{ x: p[0], y: p[1] }] : [] });
  const tap = async (p) => { if (!phone) { await page.mouse.move(p[0] - 20, p[1]); await page.mouse.move(...p); await sleep(150); await page.mouse.click(...p); return; } await touch('touchStart', p); await sleep(60); await touch('touchEnd'); };
  const down = (p) => (phone ? touch('touchStart', p) : page.mouse.move(...p).then(() => page.mouse.down())), to = (p) => (phone ? touch('touchMove', p) : page.mouse.move(...p)), up = () => (phone ? touch('touchEnd') : page.mouse.up());
  // a fingertip as wide as one is (48 px), where it touches
  const finger = (p) => phone && page.evaluate((q) => { let m = document.getElementById('l17-finger'); if (!m) { m = document.createElement('div'); m.id = 'l17-finger'; m.style.cssText = 'position:fixed;z-index:99999;pointer-events:none;width:48px;height:48px;margin:-24px 0 0 -24px;border-radius:50%;background:rgba(240,190,160,.8)'; document.body.append(m); } m.style.display = q ? '' : 'none'; if (q) { m.style.left = q[0] + 'px'; m.style.top = q[1] + 'px'; } }, p);
  const slide = async (a, b) => { await down(a); for (let i = 1; i <= 20; i++) { await to([a[0] + (b[0] - a[0]) * i / 20, a[1] + (b[1] - a[1]) * i / 20]); await sleep(25); } await sleep(250); await finger(b); };
  await god('select', '--kind', 'eden:bench', '--area', [x - 7, z - 7, x + 7, z + 7].join(','), '--remove'); await c.fly(x, 1, z, 12); await sleep(3000);
  const eye = phone ? [x, 7, z + 9] : [x, 4.5, z + 8]; await view(eye, [x, 0, z + (phone ? 1.5 : 0)]); await sleep(2500);
  await build('place'); await pickKind('eden:bench'); await sleep(300);
  const P = (r, f) => onScreen(x + r, null, z + f), a = await P(phone ? -0.9 : -1.6, 0), b = await P(phone ? 0.9 : 1.6, -1.2), d = await P(0, phone ? 0.6 : 1);
  if (!phone) { await page.mouse.move(a[0] - 30, a[1]); await page.mouse.move(...a); await sleep(250); await still('1-before-the-click'); }
  // the first box of this page: each picture of the page from the tap on, with what the box is then and how long that picture took
  await page.evaluate(() => { const r = window.__first = [], t0 = performance.now(); let last = t0; const f = () => { const t = performance.now(), b = window.__soulsEntity.scene.getObjectByName('edit-preview'); r.push([Math.round(t - t0), Math.round(t - last), b?.userData.state ?? null, window.__soulsEntity.renderer.info.render.frame]); last = t; if (t - t0 < 2500) requestAnimationFrame(f); }; requestAnimationFrame(f); });
  const early = []; const burst = (async () => { for (let i = 0; i < 8; i++) { const t = Date.now(); await shot(page, join(out, `${tag}-first-${i}.png`)); early.push([t, Date.now(), await page.evaluate(() => window.__soulsEntity.scene.getObjectByName('edit-preview')?.userData.state ?? null)]); } })();
  const t1 = Date.now(); await tap(a); await burst; facts.first = { tapped: t1, early, frames: await page.evaluate(() => window.__first) }; save(); await sleep(400); await still('2-placed-at-once'); await sleep(2500); await still('3-stands');
  await tap(b); await sleep(2500); await still('4-a-second-one');
  await build('select'); const lift = phone ? 28 : 12, s = [a[0], a[1] - lift]; await tap(s); await sleep(700); await still('5-chosen');
  await slide(s, d); await still('6-dragged'); await finger(null); await up(); await box(['asked', 'leaving']); await still('7-let-go'); await sleep(1500); await still('8-stands-there');
  if (phone) for (let i = 0; i < 2; i++) { const q = await page.locator('[data-build-turn="right"]').boundingBox(); await tap([q.x + q.width / 2, q.y + q.height / 2]); await box(['asked', 'leaving']); if (!i) await still('9-turned-at-once'); await sleep(900); }
  else for (let i = 0; i < 2; i++) { await page.keyboard.press(']'); await box(['asked', 'leaving']); if (!i) await still('9-turned-at-once'); await sleep(900); }
  await still('10-turned');
  const e = [d[0], d[1] - lift]; await slide(e, b); await still('11-over-the-other'); await up(); await box(['refused']); await still('12-refused'); await sleep(2500); await still('13-after-the-refusal');
  await openGod(); await sleep(600); const n0 = (await see()).drawn; const u = page.locator('[data-undo]').first(); if (phone) await u.tap().catch(() => u.click()); else await u.click(); await sleep(400); await still('14-undo'); await sleep(2500); await still('15-undone'); say('drawn', n0, (await see()).drawn);
}

// The boxes on pale ground: sand as it is, snow, and a white floor; aimed at, just asked for, refused.
export async function light(c) {
  const { page, god, sleep, say, shot, out, join, build, pickKind, onScreen, ground, A, facts, save } = c, [x, z] = A, steps = facts.light = [];
  const view = (eye, at) => page.evaluate(([e, a]) => { const s = window.__soulsEntity; s.controls.target.set(...a); s.camera.position.set(...e); s.camera.lookAt(...a); s.controls.update?.(); }, [eye, at]);
  const box = (list) => page.evaluate((l) => new Promise((ok) => { const t = performance.now(), f = () => { const s = window.__soulsEntity.scene.getObjectByName('edit-preview')?.userData.state; if (l.includes(s) || performance.now() - t > 4000) ok(s ?? null); else requestAnimationFrame(f); }; f(); }), list);
  for (const [n, kind, at] of [['sand', null, [x, z]], ['snow', 'eden:snow_patch', [x + 26, z]], ['terrace', 'eden:terrace', [x - 26, z]]]) try {
    if (kind) { const a = (await god('place', kind, '--in', ground, '--at', at.join(','))).answer; steps.push({ n, placed: a?.ok ?? null, code: a?.code, detail: String(a?.detail ?? '').slice(0, 200) }); save(); await sleep(3000); }
    const y = await page.evaluate(([a, b]) => window.__soulsEntity.layer.groundAt(a, b) ?? 0, at);
    await c.fly(at[0], y + 1, at[1], 12); await sleep(3500); await view([at[0], y + 4.5, at[1] + 8], [at[0], y, at[1]]); await sleep(2500);
    await build('place'); await pickKind('eden:bench'); await sleep(300);
    const p = await onScreen(at[0] - 1, null, at[1]); await page.mouse.move(p[0] - 30, p[1]); await page.mouse.move(...p); await sleep(400); const s1 = await box(['aim']); await shot(page, join(out, `light-${n}-1-aim.png`));
    await page.mouse.click(...p); const s2 = await box(['asked', 'leaving']); await shot(page, join(out, `light-${n}-2-asked.png`)); await sleep(2500);
    await page.mouse.move(p[0] + 60, p[1] + 14); await sleep(200); await page.mouse.click(p[0] + 60, p[1] + 14); const s3 = await box(['refused']); await shot(page, join(out, `light-${n}-3-refused.png`)); await sleep(1500);
    steps.push({ n, s1, s2, s3 }); save(); say('light', JSON.stringify(steps.at(-1)));
  } catch (e) { steps.push({ n, broke: String(e).slice(0, 300) }); save(); say('light', n, String(e).slice(0, 300)); await shot(page, join(out, `light-${n}-broke.png`)).catch(() => {}); }
}
