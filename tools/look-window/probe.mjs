// node probe.mjs   the gallery's bulbs at night: which body draws them, and what they say to the glow
import { LAUNCH, prepare } from './window.mjs'; import { WORLDS } from './worlds.mjs';
const out = process.env.LOOKS_OUT, p = WORLDS.mars.places[1], w = await prepare(WORLDS.mars, { say() {}, launch: { ...LAUNCH, headless: true }, viewport: { width: 1920, height: 1080 }, start: { mode: 'after', bloom: false, minute: 1350, view: { eye: p.eye, at: p.at } } });
try {
  const page = await w.context.newPage(); await page.goto(w.first(), { waitUntil: 'commit' }); await page.waitForFunction(() => window.__lookWindow?.open, null, { timeout: 110_000 });
  await page.evaluate(async ([v]) => { await window.__soulsLookNext.values({ bloom: v }); }, [{ strength: 8, from: 0.05, lamps: 3, panes: 3, knee: 1.2, kneeNight: 0.3, close: 0.4, wide: 0.1 }]); await page.waitForTimeout(4000);
  const shot = (n) => page.screenshot({ path: `${out}/probe-${n}.png`, clip: { x: 460, y: 0, width: 1000, height: 500 } });
  await shot('1-as-is');
  const facts = () => page.evaluate(() => { const s = window.__soulsEntity, r = window.__soulsAdaptive.renderer, gl = r.getContext(); let scene = s.layer?.group ?? s.scene; while (scene?.parent) scene = scene.parent; const all = []; scene.traverse((o) => { for (const m of [o.material].flat()) if (m?.emissive && Math.abs(m.emissive.r - 0.4) < 0.01) all.push([o, m]); }); window.__bulbs = all;
    return JSON.stringify(all.map(([o, m]) => { const g = r.properties.get(m).currentProgram.program, u = (n) => { const l = gl.getUniformLocation(g, n); const v = l && gl.getUniform(g, l); return v?.length ? [...v].map((x) => +x.toFixed(3)) : v; }; const chain = []; for (let q = o; q; q = q.parent) chain.push(`${q.name || q.type}${q.visible ? '' : ' HIDDEN'}`); const src = gl.getShaderSource(r.properties.get(m).currentProgram.fragmentShader); return { chain, emissive: u('emissive'), says: u('uBloomSays'), exposure: u('toneMappingExposure'), tone: /#define TONE_MAPPING/.test(src), blending: m.blending, transparent: m.transparent, order: o.renderOrder, drawn: !!o.onBeforeRender, verts: o.geometry.attributes.position.count, at: src.slice(src.indexOf('vec3 given') - 60, src.indexOf('vec3 given') + 520), end: src.slice(-900) }; })); });
  console.log(await facts());
  await page.evaluate(() => { for (const [, m] of window.__bulbs) m.emissiveIntensity = 10; }); await page.waitForTimeout(1500); await shot('2-ten-times'); console.log((await facts()).slice(0, 400));
  await page.evaluate(() => { for (const [o, m] of window.__bulbs) { m.emissiveIntensity = 1; o.visible = false; } }); await page.waitForTimeout(1500); await shot('3-hidden');
} finally { await w.close().catch(() => {}); } process.exit(0);
