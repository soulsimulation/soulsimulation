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
  const slide = async (a, b) => { await down(a); for (let i = 1; i <= 20; i++) { await to([a[0] + (b[0] - a[0]) * i / 20, a[1] + (b[1] - a[1]) * i / 20]); await sleep(25); } await sleep(250); };
  await god('select', '--kind', 'eden:bench', '--area', [x - 7, z - 7, x + 7, z + 7].join(','), '--remove'); await c.fly(x, 1, z, 12); await sleep(3000);
  const eye = phone ? [x, 7, z + 9] : [x, 4.5, z + 8]; await view(eye, [x, 0, z + (phone ? 1.5 : 0)]); await sleep(2500);
  await build('place'); await pickKind('eden:bench'); await sleep(300);
  const P = (r, f) => onScreen(x + r, null, z + f), a = await P(phone ? -0.9 : -1.6, 0), b = await P(phone ? 0.9 : 1.6, -1.2), d = await P(0, phone ? 0.6 : 1);
  if (!phone) { await page.mouse.move(a[0] - 30, a[1]); await page.mouse.move(...a); await sleep(250); await still('1-before-the-click'); }
  await tap(a); await box(['asked', 'leaving']); await still('2-placed-at-once'); await sleep(2500); await still('3-stands');
  await tap(b); await sleep(2500); await still('4-a-second-one');
  await build('select'); const lift = phone ? 28 : 12, s = [a[0], a[1] - lift]; await tap(s); await sleep(700); await still('5-chosen');
  await slide(s, d); await still('6-dragged'); await up(); await box(['asked', 'leaving']); await still('7-let-go'); await sleep(1500); await still('8-stands-there');
  if (phone) for (let i = 0; i < 2; i++) { const q = await page.locator('[data-build-turn="right"]').boundingBox(); await tap([q.x + q.width / 2, q.y + q.height / 2]); await box(['asked', 'leaving']); if (!i) await still('9-turned-at-once'); await sleep(900); }
  else for (let i = 0; i < 2; i++) { await page.keyboard.press(']'); await box(['asked', 'leaving']); if (!i) await still('9-turned-at-once'); await sleep(900); }
  await still('10-turned');
  const e = [d[0], d[1] - lift]; await slide(e, b); await still('11-over-the-other'); await up(); await box(['refused']); await still('12-refused'); await sleep(2500); await still('13-after-the-refusal');
  await openGod(); await sleep(600); const n0 = (await see()).drawn; const u = page.locator('[data-undo]').first(); if (phone) await u.tap().catch(() => u.click()); else await u.click(); await sleep(400); await still('14-undo'); await sleep(2500); await still('15-undone'); say('drawn', n0, (await see()).drawn);
}
