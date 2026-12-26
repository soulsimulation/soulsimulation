// #11023: twenty fresh pages of a world whose doors stand open: the world's word, the page's record of it, and the leaf as it is drawn (its matrix).
const read = (page) => page.evaluate(() => { const l = window.__soulsEntity.layer, m = l.model, r = [];
  for (const e of m.entities.values()) { const d = l.drawn.get(e.id); if (!d) continue; d.obj.traverse((o) => { if (o.userData.role !== 'door') return; const x = o.matrix.elements, p = o.getWorldPosition(o.position.clone());
    r.push({ id: e.id, def: e.def, open: e.state?.open === true || e.state?.open === 1, asked: +o.rotation.y.toFixed(3), drawn: +Math.atan2(-x[2], x[0]).toFixed(3), frozen: !!d.frozen, at: [p.x, p.y, p.z].map((v) => +v.toFixed(2)) }); }); }
  return { doors: r, lastError: l.stats.lastError, freeze: l.freezeSettled }; });
const ready = async (c, page) => { await c.waitLive(page, 120); await page.waitForFunction(() => { const l = window.__soulsEntity?.layer; return l?.model?.entities?.size && !l.building; }, null, { timeout: 90_000 }); await c.sleep(4500); };
const right = (d) => (Math.abs(d.drawn) > 1) === d.open;
export async function doors(c) {
  const { page, god, sleep, say, shot, out, join, facts, save } = c; facts.pages = [];
  const D = (await god('describe')).answer.nodes.filter((n) => /:door$/.test(n.kind.split('@')[0])); facts.world = D; say('doors in the world', JSON.stringify(D).slice(0, 700));
  for (let i = 1; i <= 20; i++) {
    await page.reload(); await ready(c, page); const r = await read(page); facts.pages.push(r); save();
    say('page', i, `doors ${r.doors.length}, open in the page's record ${r.doors.filter((d) => d.open).length}, drawn open ${r.doors.filter((d) => Math.abs(d.drawn) > 1).length}, wrong ${r.doors.filter((d) => !right(d)).length}, frozen ${r.doors.filter((d) => d.frozen).length}, angles ${r.doors.map((d) => d.drawn).join(' ')}, last error ${r.lastError}`);
    if (i === 1) { const d = r.doors.find((q) => q.open) ?? r.doors[0]; for (const [k, s] of [[1, 1], [2, -1]]) { await page.evaluate(([a, s]) => { const e = window.__soulsEntity; e.controls.target.set(a[0], 1.1, a[2]); e.camera.position.set(a[0] + 2 * s, 2, a[2] + 5 * s); e.camera.lookAt(a[0], 1.1, a[2]); e.controls.update?.(); }, [d.at, s]); await sleep(2500); await shot(page, join(out, `door-${k}.png`)); } }
  }
  // two pages open: one door shut and opened again by the creator
  const two = await page.context().newPage(); await two.goto(page.url()); await ready(c, two); facts.later = [];
  const id = D[0].id; for (const v of ['0', '1']) { const a = await god('set', id, 'open', v); say('set open', v, String(a.out).trim().slice(0, 250)); await two.bringToFront(); await sleep(3500); const b = await read(two); await page.bringToFront(); await sleep(3500); const p = await read(page);
    facts.later.push({ v, answer: a.answer, pages: [p, b] }); save(); for (const r of [p, b]) say('  a page:', `open ${r.doors.filter((d) => d.open).length}, drawn open ${r.doors.filter((d) => Math.abs(d.drawn) > 1).length}, wrong ${r.doors.filter((d) => !right(d)).length}`); }
}
