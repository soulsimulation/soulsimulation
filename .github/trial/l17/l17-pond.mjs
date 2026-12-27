// Build used on a pond: a boat is placed, dragged to land and back, moved with the arrow keys; a stool goes to the bed (#11249, lane L17).
export async function pond(c) {
  const { page, god, sleep, say, shot, out, join, facts, save, build, pickKind, onScreen, glide, pointer, roll, cut, ground } = c; facts.steps = [];
  const ON = [-17, 44], LAND = [-17.5, 29.6], TWO = [-13, 41], STOOL = [-20.5, 41];
  const aim = async (e, t) => { for (let k = 0; k < 2; k++) { await page.evaluate(([e, t]) => { const s = window.__soulsEntity; window.dispatchEvent(new CustomEvent('sim:fly-to', { detail: { x: t[0], y: t[1], z: t[2], distance: Math.hypot(e[0] - t[0], e[1] - t[1], e[2] - t[2]) } })); s.controls.target.set(...t); s.camera.position.set(...e); s.camera.lookAt(...t); s.controls.update?.(); }, [e, t]); await sleep(k ? 300 : 2200); await page.evaluate(([e, t]) => { const s = window.__soulsEntity; s.controls.target.set(...t); s.camera.position.set(...e); s.camera.lookAt(...t); s.controls.update?.(); }, [e, t]); await sleep(400); } };
  const water = ([x, z]) => page.evaluate(([x, z]) => { const L = window.__soulsEntity.layer, g = L.model.ground(); const inside = (a) => { let c = false; for (let i = 0, j = a.length - 1; i < a.length; j = i++) if ((a[i][1] > z) !== (a[j][1] > z) && x < ((a[j][0] - a[i][0]) * (z - a[i][1])) / (a[j][1] - a[i][1]) + a[i][0]) c = !c; return c; };
    let level = null; for (const w of g.waters ?? []) if (w.area && inside(w.area)) level = w.level; const at = L.model.terrain.sample(x, z); return { level, ground: typeof at === 'number' ? at : at?.y ?? at?.h ?? at }; }, [x, z]);
  const known = new Set((await god('describe')).answer.nodes.map((n) => n.id));
  const things = async () => (await god('describe')).answer.nodes.filter((n) => !known.has(n.id) && /:(rowing_boat|canoe|stool)/.test(n.kind)).map((n) => ({ id: n.id, kind: n.kind, at: n.at }));
  // the world's own word on where it stands, beside the water and the ground there
  const told = async (step, id) => { await sleep(1800); const all = await things(), t = id ? all.find((n) => n.id === id) : all.at(-1), w = t && await water([t.at[0], t.at[2]]), note = await page.locator('[data-build-note]').textContent().catch(() => null);
    const row = { step, ...t, water: w?.level, ground: w?.ground, over: t && w ? { water: w.level === null ? null : +(t.at[1] - w.level).toFixed(3), ground: +(t.at[1] - w.ground).toFixed(3) } : null, note }; facts.steps.push(row); save(); say(step, JSON.stringify(row)); return t; };
  const drag = async (from, to, ms = 2600) => { await glide(from, 500); await page.mouse.click(from[0], from[1]); await sleep(500); await page.mouse.down(); await glide(to, ms); await sleep(350); await page.mouse.up(); };
  const top = async (t) => onScreen(t.at[0], t.at[1] + .25, t.at[2]);
  say('water', JSON.stringify([await water(ON), await water(LAND), await water(TWO), await water(STOOL)]));
  await aim([1, 10.5, 21], [-16.5, -.6, 37]); await pointer(); await sleep(4000); await shot(page, join(out, '0-pond.png'));
  await build('place'); await pickKind('eden:rowing_boat'); await roll('film-pond');
  const p = await onScreen(ON[0], null, ON[1]); await glide([p[0] - 220, p[1] + 90], 600); await glide(p, 1600); await sleep(500); await shot(page, join(out, '1-over-the-water.png'));
  await page.mouse.click(p[0], p[1]); const boat = await told('placed on the pond'); await shot(page, join(out, '2-placed.png')); if (!boat) { await cut(); return; }
  await build('select'); await drag(await top(boat), await onScreen(LAND[0], null, LAND[1])); let now = await told('dragged to land', boat.id); await shot(page, join(out, '3-on-land.png'));
  await drag(await top(now), await onScreen(ON[0] + 2, null, ON[1] - 2)); now = await told('dragged back to the pond', boat.id); await shot(page, join(out, '4-back.png')); await sleep(800); await cut();
  for (let k = 0; k < 3; k++) { await page.keyboard.press('ArrowLeft'); await sleep(700); } now = await told('three steps with the arrow key', boat.id);
  await page.keyboard.press('Escape').catch(() => {}); await sleep(400);
  // as it was before: a program gives the ground's height; Build brings that boat up when it is moved
  const low = await god('place', 'eden:rowing_boat', '--in', ground, '--at', TWO.join(',')), sunk = low.answer?.names?.['1'] ?? low.answer?.ids?.[0]; say('by a program', JSON.stringify(low.answer ?? low.out).slice(0, 300)); const was = await told('placed by a program', sunk);
  await sleep(1500); await shot(page, join(out, '5-on-the-bed.png'));
  if (was) { await build('select'); await drag(await onScreen(was.at[0], was.at[1] + .3, was.at[2]), await onScreen(TWO[0] - 1.5, null, TWO[1] + 3), 1500); await told('that one moved with Build', sunk); await shot(page, join(out, '6-brought-up.png')); }
  await build('place'); await pickKind('eden:stool'); const s = await onScreen(STOOL[0], null, STOOL[1]); await glide(s, 700); await page.mouse.click(s[0], s[1]); await sleep(1800); await told('a stool in the pond', (await things()).find((n) => /stool/.test(n.kind))?.id);
  await page.keyboard.press('Escape').catch(() => {}); await sleep(500);
  if (now) { const [x, y, z] = now.at; await aim([x + 4.6, y + 1.5, z - 3.6], [x, y + .1, z]); await sleep(5000); await shot(page, join(out, '7-near.png')); await aim([x + 5.2, y + .45, z + 2.2], [x, y + .1, z]); await sleep(4000); await shot(page, join(out, '8-at-the-water.png')); }
}
