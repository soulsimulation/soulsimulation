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
/** Every part that swings, slides, rolls or folds and is seen: where it should be (its pose) against where it is drawn (its matrix), in today's things and in the pictures of the past. */
const moving = (page) => page.evaluate(() => { const l = window.__soulsEntity.layer, r = [], seen = (o) => { for (let p = o; p; p = p.parent) if (!p.visible) return false; return true; };
  l.group.traverse((o) => { const role = o.userData.role; if (!['door', 'curtain-l', 'curtain-r', 'blind', 'flip', 'canopy'].includes(role) || !seen(o)) return;
    const m = o.matrix.clone().compose(o.position, o.quaternion, o.scale), off = Math.max(...m.elements.map((v, i) => Math.abs(v - o.matrix.elements[i]))), x = o.matrix.elements, p = o.getWorldPosition(o.position.clone());
    r.push({ role, off: +off.toFixed(3), turn: +Math.atan2(-x[2], x[0]).toFixed(2), scale: [Math.hypot(x[0], x[1], x[2]), Math.hypot(x[4], x[5], x[6])].map((v) => +v.toFixed(2)), at: [p.x, p.y, p.z].map((v) => +v.toFixed(1)) }); });
  return { parts: r, past: l.past.size, lastError: l.stats.lastError }; });
/** A door shut and opened again within one swing, a jump into the recording on both sides of a change, and a window's curtains or blind. */
export async function doors2(c) {
  const { page, god, sleep, say, shot, out, join, facts, save, ground, A } = c; facts.steps = [];
  const step = async (name) => { const r = await moving(page); facts.steps.push({ name, ...r }); save(); say(name.padEnd(34), `parts ${r.parts.length}, drawn away from their pose ${r.parts.filter((p) => p.off > 0.02).length}, pictures of the past ${r.past}:`, r.parts.map((p) => `${p.role} ${p.role === 'door' || p.role === 'flip' ? p.turn : p.scale.join('x')}`).join(', '), r.lastError ?? ''); return r; };
  const now = () => page.evaluate(() => window.__soulsV2?.newestTo ?? null), look = (at, k = 1) => page.evaluate(([a, k]) => { const e = window.__soulsEntity; e.controls.target.set(a[0], a[1], a[2]); e.camera.position.set(a[0] + 2 * k, a[1] + 1, a[2] + 5 * k); e.camera.lookAt(...a); e.controls.update?.(); }, [at, k]);
  const door = (await god('describe')).answer.nodes.find((n) => /:door$/.test(n.kind.split('@')[0])).id;
  await page.reload(); await ready(c, page); await step('page opened, doors open');
  const start = await now(); await sleep(6000);
  say('shut', String((await god('set', door, 'open', '0')).out).slice(0, 160)); await sleep(4000); await step('one shut'); await sleep(4000); const shut = await now(); await sleep(6000);
  say('open', String((await god('set', door, 'open', '1')).out).slice(0, 160)); await sleep(4000); await step('and opened again');
  // within one swing: both commands on their way at once, the leaf read at every picture
  await page.evaluate(() => { const l = window.__soulsEntity.layer, w = window.__swing = []; const f = () => { let n = ''; l.group.traverse((o) => { if (o.userData.role === 'door') n += Math.round(Math.atan2(-o.matrix.elements[2], o.matrix.elements[0]) * 100) + ' '; }); if (w.at(-1)?.[1] !== n) w.push([Math.round(performance.now()), n]); if (w.length < 400) requestAnimationFrame(f); }; f(); });
  for (const gap of [250, 120, 400]) { const a = god('set', door, 'open', '0'); await sleep(gap); const b = god('set', door, 'open', '1'); say('quick, gap', gap, (await a).answer?.ok, (await b).answer?.ok); await sleep(4000); await step(`shut and opened, ${gap} ms apart`); }
  facts.swing = await page.evaluate(() => window.__swing); save();
  // curtains, a blind, a sign, a parasol: what the world's catalogue has
  const cat = String((await god('search', 'curtain blind parasol gate', '--kinds')).out); facts.catalogue = cat.slice(0, 3000); const all = (await god('catalog', '--has', 'state:open')).answer; facts.openable = JSON.stringify(all).slice(0, 6000); save();
  const kinds = [...new Set(facts.openable.match(/[a-z]+:[a-z_]*(?:curtain|blind|parasol|umbrella|sign|gate)[a-z_]*/g) ?? [])].slice(0, 5); say('kinds that open', kinds.join(' '));
  const put = []; for (const [i, k] of kinds.entries()) { const r = (await god('place', k, '--in', ground, '--at', `${A[0] - 4 + i * 2.5},${A[1]}`)).answer; say('place', k, JSON.stringify(r).slice(0, 200)); const id = r?.names?.['1'] ?? r?.id; if (id) put.push([k, id]); }
  await look([A[0], 1, A[1]]); await sleep(4000); await step('placed'); await shot(page, join(out, 'openings-0.png'));
  for (const v of ['1', '0', '1']) { for (const [, id] of put) await god('set', id, 'open', v); await sleep(4000); await step(`the placed ones, open ${v}`); await shot(page, join(out, `openings-${v}.png`)); }
  // the recording: before the door was shut, while it was shut, and now
  for (const [name, t] of [['jump to: open', start], ['jump to: shut', shut]]) { if (!t) continue; const u = new URL(page.url()); u.hash = `t=${Math.round(t)}`; await page.goto('about:blank'); await page.goto(u.href); await ready(c, page); await sleep(4000); await step(name); say('  the page shows', await page.evaluate(() => (document.querySelector('[data-time-panel], .time-panel')?.textContent ?? document.body.innerText).slice(0, 120).replace(/\s+/g, ' '))); await shot(page, join(out, `${name.replace(/\W+/g, '-')}.png`)); }
}
/** A door in the recording after a jump, where today has it the other way: the moments are a minute old, so that the recording holds them. */
export async function doors3(c) {
  const { page, god, sleep, say, shot, out, join, facts, save } = c; facts.steps = [];
  const now = () => page.evaluate(() => window.__soulsV2?.newestTo ?? null), door = (await god('describe')).answer.nodes.find((n) => /:door$/.test(n.kind.split('@')[0])).id;
  const step = async (name) => { const r = await moving(page); facts.steps.push({ name, ...r }); save(); say(name.padEnd(34), `drawn away from their pose ${r.parts.filter((p) => p.off > 0.02).length}, pictures of the past ${r.past}:`, r.parts.map((p) => `${p.role} ${p.turn} at ${p.at.join(',')}`).join(' | '), r.lastError ?? ''); };
  const set = async (v) => say('set open', v, String((await god('set', door, 'open', v)).out).slice(0, 120));
  const base = page.url().replace(/#.*/, ''), jump = async (name, t) => { await page.goto('about:blank'); await page.goto(`${base}#t=${Math.round(t)}`); await ready(c, page); for (let k = 0; k < 40 && !(await page.evaluate(() => window.__soulsEntity.layer.past.size)); k++) await sleep(1000); await sleep(1500); await step(name); await shot(page, join(out, `${name.replace(/\W+/g, '-')}.png`)); };
  await page.reload(); await ready(c, page); await sleep(20_000); await step('today, open'); const open = await now(); await sleep(8000);
  await set('0'); await sleep(8000); await step('today, shut'); await sleep(20_000); const shut = await now(); await sleep(80_000);
  await jump('then open, today shut', open);
  await page.goto('about:blank'); await page.goto(base); await ready(c, page); await set('1'); await sleep(80_000);
  await jump('then shut, today open', shut);
}
/** #11064: fresh openings of one moment of the recording: four when a door stood open that is shut today, four when it was shut and is open today. */
export async function doors4(c) {
  const { page, god, sleep, say, shot, out, join, facts, save } = c; facts.openings = [];
  const now = () => page.evaluate(() => window.__soulsV2?.newestTo ?? null), door = (await god('describe')).answer.nodes.find((n) => /:door$/.test(n.kind.split('@')[0])).id, base = page.url().replace(/#.*/, '');
  const set = async (v) => say('set open', v, String((await god('set', door, 'open', v)).out).slice(0, 120));
  // the door told apart from the others by its turn: `mine` where it stands
  let mine = null; const read = async () => (await moving(page)).parts.filter((p) => p.role === 'door').map((p) => ({ at: p.at.join(), turn: p.turn }));
  await page.reload(); await ready(c, page); const all = await read(); const open = await now(); await sleep(150_000);
  await set('0'); await sleep(6000); mine = (await read()).find((p) => Math.abs(p.turn) < 0.1 && Math.abs(all.find((q) => q.at === p.at)?.turn ?? 0) > 1)?.at; const shut = await now(); say('the door at', mine, 'of', all.length, 'open', open, 'shut', shut); await sleep(150_000);
  const opening = async (name, t, wanted, k) => { await page.goto('about:blank'); await page.goto(`${base}#t=${Math.round(t)}`); await page.waitForFunction(() => /^Earlier/.test(document.querySelector('[data-viewer-status]')?.textContent?.trim() ?? '') && window.__soulsEntity?.layer?.model?.entities?.size && !window.__soulsEntity.layer.building, null, { timeout: 90_000 }); await sleep(9000);
    const r = await read(), wrong = r.filter((p) => (Math.abs(p.turn) > 1) !== (p.at === mine ? wanted : true)).map((p) => p.at === mine ? 'the one' : 'another'); facts.openings.push({ name, k, doors: r.length, wrong, clock: await page.evaluate(() => document.body.innerText.match(/Earlier[^\n]*/)?.[0] ?? null), turns: r.map((p) => p.turn), lastError: await page.evaluate(() => window.__soulsEntity.layer.stats.lastError) }); save(); say(name, k, `doors ${r.length}, wrong ${wrong.length}`, wrong.join(), JSON.stringify(facts.openings.at(-1).turns), facts.openings.at(-1).clock); if (k === 1 || wrong.length) await shot(page, join(out, `${name.replace(/\W+/g, '-')}-${k}.png`)); };
  for (let k = 1; k <= 4; k++) await opening('then open, today shut', open + 20e6, true, k);
  await page.goto('about:blank'); await page.goto(base); await ready(c, page); await set('1'); await sleep(80_000);
  for (let k = 1; k <= 4; k++) await opening('then shut, today open', shut + 20e6, false, k);
  say('openings with a wrong door', facts.openings.filter((o) => o.wrong.length).length, 'of', facts.openings.length);
}
