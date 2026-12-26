// A creator's own kinds, each once at its own size and once with a size of its own (an origin), beside a library bench and a sized one.
import { writeFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { pathToFileURL } from 'node:url';
export async function own(c) {
  const { page, god, sleep, say, shot, out, join, ground, A, facts, save } = c;
  const kit = async (name, shapes) => { const f = join(out, `${name}.json`); writeFileSync(f, JSON.stringify({ name, shapes })); const a = (await god('define-kit', f, '--ns', 'mine')).answer; say('define', name, JSON.stringify(a).slice(0, 260)); return a; };
  facts.defined = [
    await kit('birdbath', [{ kind: 'cyl', at: [0, 0.4, 0], r: 0.18, h: 0.8, color: '#c0392b' }, { kind: 'cyl', at: [0, 0.9, 0], r: 0.5, h: 0.2, color: '#c0392b' }]),
    await kit('stool', [{ kind: 'box', at: [0, 0.45, 0], size: [0.5, 0.1, 0.5], color: '#27ae60' }, { kind: 'cyl', at: [0, 0.2, 0], r: 0.1, h: 0.4, color: '#27ae60' }])];
  const [x, z] = A, ops = [], sets = [], mine = {};
  const put = (kind, dx, dz, size) => { const n = ops.length + 1, fields = {}; if (size) { const o = 'e_' + createHash('sha256').update(`l17 ${n}`).digest('hex').slice(0, 8); fields[1] = { hex: Buffer.from(o).toString('hex') }; mine[o] = kind; sets.push({ op: 'set', node: n, field: 23, value: Math.round(size * 1e6) }); } ops.push({ op: 'place', name: n, kind, in: ground, at: [x + dx, 0, z + dz], on_ground: true, fields }); };
  { const { boxesGlb } = await import(pathToFileURL(join(process.env.SOUL_CLIENT_SRC, '../test/boxes-glb.mjs')).href), f = join(out, 'lantern.glb');
    writeFileSync(f, boxesGlb([[-0.3, 0, -0.3, 0.3, 0.15, 0.3], [-0.06, 0.15, -0.06, 0.06, 1.1, 0.06], [-0.2, 1.1, -0.2, 0.2, 1.5, 0.2]]));
    const a = (await god('adopt', f, '--name', 'mine:lantern')).answer; say('adopt', JSON.stringify(a).slice(0, 400)); facts.adopted = a; }
  put('mine:birdbath', -4, 0, 1.5); put('mine:birdbath', -4, 3); put('mine:lantern', -1.3, 0, 1.5); put('mine:lantern', -1.3, 3); put('mine:stool', 1.2, 0, 2); put('mine:stool', 1.2, 3); put('eden:bench', 4, 0, 1.5); put('eden:bench', 4, 3);
  const seen = (how) => page.evaluate((mine) => { const l = window.__soulsEntity.layer, m = l.model, r = []; for (const e of m.entities.values()) if (mine[e.id] || /^e_v/.test(e.id)) { const d = m.resolvedDef(e.def), o = l.drawn.get(e.id)?.obj; r.push({ id: e.id, kind: mine[e.id] ?? null, def: e.def, s: e.s ?? null, drawn: !!o, scale: o?.scale.x ?? null, state: JSON.stringify(e.state ?? null), shapes: JSON.stringify(d?.make?.args?.shapes ?? d?.make?.asset ?? d?.make?.gen ?? null).slice(0, 160) }); } return r; }, mine).then((r) => { (facts.own ??= {})[how] = r; save(); for (const q of r) say(how, JSON.stringify(q)); });
  const view = () => page.evaluate(([e, a]) => { const s = window.__soulsEntity; s.controls.target.set(...a); s.camera.position.set(...e); s.camera.lookAt(...a); s.controls.update?.(); }, [[x + 1, 4.6, z + 9.5], [x, 0, z + 1]]);
  await page.keyboard.press('Escape'); await sleep(400);
  await c.fly(x, 1, z, 12); await sleep(2500); await view(); await sleep(1000);
  const a = (await god('batch', JSON.stringify([...ops, ...sets]))).answer; say('batch', JSON.stringify(a).slice(0, 700)); facts.batch = a; if (!a?.ok) throw new Error('the batch was refused');
  const red = a.names?.['1']; if (red) { const q = (await god('recolor', red, '#8e44ad')).answer; say('recolour', JSON.stringify(q).slice(0, 300)); facts.recoloured = q; }
  await sleep(4000); await seen('while open'); await view(); await sleep(500); await shot(page, join(out, '1-while-open.png'));
  await page.reload(); await c.waitLive(page, 120); await page.waitForFunction(() => window.__soulsEntity?.camera && window.__soulsEntity.layer?.model?.entities?.size, null, { timeout: 90_000 }); await sleep(7000);
  await c.fly(x, 1, z, 12); await sleep(2500); await view(); await sleep(1500);
  await seen('opened afterwards'); await shot(page, join(out, '2-opened-afterwards.png'));
}
// Every thing the page's layer has, as it has it, and a picture: an imported world before and after.
export async function all(c) {
  const { page, say, shot, out, join, facts, save, sleep } = c; await sleep(15_000);
  facts.all = await page.evaluate(() => { const l = window.__soulsEntity.layer, m = l.model, r = {}; for (const e of m.entities.values()) { const d = m.resolvedDef(e.def); r[e.id] = JSON.stringify([e.def, d?.hash ?? null, e.s ?? null, (e.p ?? []).map((v) => Math.round(v * 1000)), e.r ?? null, e.shape ?? null, e.params ?? null, e.state ?? null, !!l.drawn.get(e.id)]); } return r; });
  facts.scene = await page.evaluate(() => window.__soulsStreamScene); save(); say('things', Object.keys(facts.all).length, JSON.stringify(facts.scene).slice(0, 300));
  const closed = async () => { for (let i = 0; i < 3 && await page.locator('[data-god-modal]').first().isVisible().catch(() => false); i++) { await page.keyboard.press('Escape'); await sleep(500); } }; await closed();
  const near = c.facts.spots.near; for (const [n, d, at] of [['near', 25, near], ['wide', 90, near], ['town', 45, [-1845, 900]], ['town-wide', 140, [-1845, 900]]]) { await c.fly(at[0], 1, at[1], d); await sleep(5000); await shot(page, join(out, `imported-${n}.png`)); }
}
