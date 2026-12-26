// Build, two things 2.4 m apart (#10992): the chosen one clicked again, the other one clicked, and a drag of the chosen one begun over the other.
export async function near(c) {
  const { page, god, fly, sleep, say, shot, out, join, build, onScreen, glide, ground, A, facts, save } = c, [x, z] = A, r = facts.near = {};
  const note = (k, v) => { r[k] = v; save(); say(k, JSON.stringify(v)); };
  note('boxes shown by', await page.evaluate(() => location.search));
  const area = [x - 10, z - 10, x + 10, z + 10].join(',');
  await god('select', '--kind', 'eden:bench', '--area', area, '--remove');
  const a = (await god('batch', JSON.stringify([{ op: 'place', name: 1, kind: 'eden:bench', in: ground, at: [x - 1.2, 0, z], on_ground: true }, { op: 'place', name: 2, kind: 'eden:chair', in: ground, at: [x + 1.2, 0, z], on_ground: true }]))).answer;
  note('placed', { ok: a?.ok, code: a?.code, detail: a?.detail?.slice?.(0, 200) }); if (!a?.ok) throw new Error('not placed'); const [bench, chair] = [a.names['1'], a.names['2']];
  await sleep(2500); await fly(x, 1, z, 12); await sleep(3000); await build('select');
  await page.evaluate(([e, t]) => { const s = window.__soulsEntity; s.controls.target.set(...t); s.camera.position.set(...e); s.camera.lookAt(...t); s.controls.update?.(); }, [[x, 6, z + 8], [x, 0, z + 0.8]]); await sleep(1500);
  const state = async () => { const n = (await god('describe')).answer.nodes, at = (id) => n.find((m) => m.id === id)?.at?.map((v) => +v.toFixed(2)) ?? null;
    return { bench: at(bench), chair: at(chair), ...(await page.evaluate(() => { const s = window.__soulsEntity, q = document.querySelector('[data-build-selected]'), o = s.scene.getObjectByName('edit-preview'); return { chosen: q?.textContent.slice(0, 40) ?? null, note: document.querySelector('[data-build-note]')?.textContent ?? null, camera: s.camera.position.toArray().map((v) => +v.toFixed(2)), box: o && o.visible ? o.userData.state ?? 'shown' : null }; })) }; };
  const free = (p) => page.evaluate(([u, v]) => document.elementFromPoint(u, v)?.tagName, p);
  const onBench = await onScreen(x - 1.2, 0.42, z), onChair = await onScreen(x + 1.2, 0.42, z), to = await onScreen(x - 0.6, null, z - 3);
  note('points are on the picture', await Promise.all([onBench, onChair, to].map(free)));
  const click = async (name, p) => { await glide(p, 300); await page.mouse.click(...p); await sleep(900); note(name, await state()); };
  note('at first', await state());
  await click('a click on the bench, nothing chosen', onBench);
  await click('2. a click on the chosen bench itself', onBench); await shot(page, join(out, 'near-2-itself.png'));
  await click('3. a click on the chair, 2.4 m from the chosen bench', onChair); await shot(page, join(out, 'near-3-other.png'));
  await click('back: a click on the bench', onBench);
  if (!/bench/.test((await state()).chosen ?? '')) { await page.keyboard.press('Escape'); await sleep(500); await build('select'); await click('chosen anew: the bench', onBench); }
  await glide(onChair, 300); await page.mouse.down(); await glide(to, 700); await sleep(200); note('1. while the chosen bench is dragged from over the chair', await state()); await shot(page, join(out, 'near-1-drag.png'));
  await page.mouse.up(); await sleep(2500); note('1. after that drag', { ...(await state()), asked: [+(x - 0.6).toFixed(2), +(z - 3).toFixed(2)] }); await shot(page, join(out, 'near-1-after.png'));
}
