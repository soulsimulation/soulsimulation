// node facts.mjs <world>   which strings of lamps the glow reaches, and where a warning about a program that is gone comes from
import { LAUNCH, prepare } from './window.mjs'; import { WORLDS } from './worlds.mjs';
const world = WORLDS[process.argv[2]], lines = [], t0 = Date.now(), at = () => ((Date.now() - t0) / 1000).toFixed(1);
for (const mode of ['before', 'after']) {
  const w = await prepare(world, { say() {}, launch: { ...LAUNCH, headless: true }, viewport: { width: 1920, height: 1080 }, start: { mode, bloom: false, minute: 1350 } });
  try {
    const page = await w.context.newPage(); let step = 'opening'; const count = {}; page.on('console', (m) => { if (/glGetProgramiv|INVALID/.test(m.text())) { (count[step] ??= []).push(`${at()} ${m.text().slice(0, 110)}`); } });
    await page.addInitScript(() => { const P = WebGL2RenderingContext.prototype, gone = new WeakSet(), del = P.deleteProgram, get = P.getProgramParameter; window.__gone = []; P.deleteProgram = function (p) { if (p) gone.add(p); return del.call(this, p); }; for (const name of ['getProgramParameter', 'getProgramInfoLog', 'useProgram', 'getUniformLocation', 'getActiveUniform', 'getActiveAttrib']) { const was = P[name]; P[name] = function (p, ...a) { if (p === null && name !== 'useProgram' || (p && gone.has(p))) window.__gone.push(`${name} ${a[0]} ${String(Error().stack).split('\n').slice(2, 7).map((l) => l.trim().replace(/https:\/\/[^/]+\/assets\//, '')).join(' < ')}`); return was.call(this, p, ...a); }; } });
    await page.goto(w.first(), { waitUntil: 'commit' }); await page.waitForFunction(() => window.__lookWindow?.open, null, { timeout: 110_000 }); await page.waitForTimeout(6000);
    if (mode === 'after') {
      for (const s of ['glow on', 'glow off', 'glow on again']) { step = s; await page.keyboard.press('KeyB'); await page.waitForTimeout(6000); }
      console.log('bulbs', await page.evaluate(() => { const s = window.__soulsEntity, r = window.__soulsAdaptive.renderer, gl = r.getContext(); let scene = s.layer?.group ?? s.scene; while (scene?.parent) scene = scene.parent; const out = [];
        scene.traverse((o) => { for (const m of [o.material].flat()) if (m?.emissive && Math.max(m.emissive.r, m.emissive.g, m.emissive.b) * m.emissiveIntensity > 0.02) { let up = o, seen = true; while (up) { seen &&= up.visible; up = up.parent; } const p = r.properties.get(m), prog = p.currentProgram, src = prog ? gl.getShaderSource(prog.fragmentShader) ?? '' : ''; if (!o.geometry.boundingSphere) o.geometry.computeBoundingSphere(); const c = o.geometry.boundingSphere.center.clone().applyMatrix4(o.matrixWorld);
          out.push({ name: o.name, m: m.name, e: m.emissive.toArray().map((v) => +v.toFixed(2)), k: m.emissiveIntensity, seen, layers: o.layers.mask, at: c.toArray().map((v) => +v.toFixed(1)), r: +o.geometry.boundingSphere.radius.toFixed(1), prog: !!prog, bloom: /bloomLight/.test(src), says: /gl_FragColor\.a \+= bloomLight/.test(src), lines: src.split('\n').filter((l) => /totalEmissiveRadiance|uBloomSays|gl_FragColor\.a/.test(l)).map((l) => l.trim().slice(0, 150)) }); } }); return JSON.stringify(out, null, 0).slice(0, 7000); }));
      console.log('values', await page.evaluate(() => { const p = window.__soulsLookNext; return JSON.stringify([Object.keys(p), p.record?.bloom ?? null, window.__soulsAdaptive.renderer.toneMappingExposure]); }));
    }
    console.log(mode, 'warnings', JSON.stringify(count)); console.log(mode, 'asked of programs that are gone', JSON.stringify([...new Set(await page.evaluate(() => window.__gone))].slice(0, 8)));
  } finally { await w.close().catch(() => {}); }
}
process.exit(0);
