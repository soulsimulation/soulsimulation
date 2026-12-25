// The page maps.mjs opens: the page's own sun (daylight.ts) and night map (WorldNightLights.ts), built once with main's
// three files and once with this branch's. window.shadows(size, baked, lose) gives the picture's bytes; window.paint(first)
// times the frame that paints the first lamp, or a later one.
import * as THREE from 'three';
import { Daylight } from '../../../apps/web/src/daylight.ts';
import { installNightLighting, paintOnlySources, setNightLightStrength, worldNightBounds, type NightSource } from '../../../apps/web/src/WorldNightLights.ts';
installNightLighting();
const make = (w: number, h: number) => { const r = new THREE.WebGLRenderer({ antialias: false, preserveDrawingBuffer: true }); r.setPixelRatio(1); r.setSize(w, h); r.shadowMap.enabled = true; r.shadowMap.type = THREE.PCFShadowMap; document.body.replaceChildren(r.domElement); return r; };
const things = (scene: THREE.Scene) => {
  const m = (c: string) => new THREE.MeshStandardMaterial({ color: c }), add = (g: THREE.BufferGeometry, c: string, x: number, y: number, z: number, ry = 0) => { const o = new THREE.Mesh(g, m(c)); o.position.set(x, y, z); o.rotation.y = ry; o.castShadow = o.receiveShadow = true; scene.add(o); };
  add(new THREE.BoxGeometry(200, .1, 200), '#b9a78c', 0, -.05, 0);
  for (let i = 0; i < 60; i++) { const a = i * 2.399, r = 2 + i * .55; add(i % 3 ? new THREE.BoxGeometry(.3 + (i % 5) * .4, 1 + (i % 7) * .6, .3 + (i % 4) * .3) : new THREE.TorusKnotGeometry(.7, .12, 90, 10), i % 2 ? '#d8d2c4' : '#8a4b32', Math.cos(a) * r, 1 + (i % 3) * .4, Math.sin(a) * r, a); }
};
const bytes = (r: THREE.WebGLRenderer) => { const gl = r.getContext(), w = gl.drawingBufferWidth, h = gl.drawingBufferHeight, b = new Uint8Array(w * h * 4); gl.readPixels(0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, b); return b; };
const text = (b: Uint8Array) => { let s = ''; for (let i = 0; i < b.length; i += 32768) s += String.fromCharCode(...b.subarray(i, i + 32768)); return btoa(s); };
const tick = () => new Promise<number>((r) => requestAnimationFrame(r));
Object.assign(window, {
  async shadows(w: number, h: number, size: number, baked: boolean, lose: boolean) {
    const r = make(w, h), scene = new THREE.Scene(), cam = new THREE.PerspectiveCamera(45, w / h, .1, 400), light = new Daylight(scene, { bakedShadow: baked });
    if (size !== 2048) light.sun.shadow.mapSize.set(size, size); things(scene); light.fit([-20, -20, 20, 20]); light.update('2027-02-18T08:40:00');
    if (light.baked) { light.baked.shadow.mapSize.set(size + 256, size + 256); light.baked.position.copy(light.sun.position); light.baked.target.position.copy(light.sun.target.position); Object.assign(light.baked.shadow.camera, { left: -34, right: 34, top: 34, bottom: -34, near: 1, far: 300 }); light.baked.shadow.camera.updateProjectionMatrix(); }
    cam.position.set(9, 7, 13); cam.lookAt(0, .5, 0); const draw = () => r.render(scene, cam); draw(); await tick(); draw();
    const maps = [light.sun, light.baked].filter((l) => l).map((l) => { const m = l!.shadow.map!; return { size: [m.width, m.height], colour: (r.properties.get(m.texture) as { __webglTexture?: unknown }).__webglTexture ? m.texture.format === THREE.RedFormat ? 1 : 4 : 0 }; });
    if (lose) {
      const ext = r.getContext().getExtension('WEBGL_lose_context')!, on = (k: string) => new Promise((ok) => r.domElement.addEventListener(k, (e) => { e.preventDefault(); ok(0); }, { once: true }));
      let p = on('webglcontextlost'); ext.loseContext(); await p; await new Promise((ok) => setTimeout(ok, 50)); p = on('webglcontextrestored'); ext.restoreContext(); await p;
      if (light.baked) light.baked.shadow.needsUpdate = true; draw(); await tick(); draw();
    }
    const gl = r.getContext(), px = bytes(r), error = gl.getError(), ok = gl.checkFramebufferStatus(gl.FRAMEBUFFER) === gl.FRAMEBUFFER_COMPLETE; const png = r.domElement.toDataURL('image/png'); light.dispose(); r.dispose(); return { px: text(px), png, maps, error, ok };
  },
  /** Frames while a page is running: what the frame with the first lamp costs, and one with a further lamp. */
  async paint() {
    const r = make(1280, 720), scene = new THREE.Scene(), cam = new THREE.PerspectiveCamera(45, 16 / 9, .1, 400), light = new Daylight(scene, {}), gl = r.getContext(); things(scene); light.update('2027-02-18T18:10:00'); setNightLightStrength(0); cam.position.set(9, 7, 13); cam.lookAt(0, .5, 0);
    const bounds = worldNightBounds(300), one = new Uint8Array(4), lamp = (n: number): NightSource[] => Array.from({ length: n }, (_, i) => ({ x: i * 3, z: 2, radius: 3.4, intensity: 1.35, color: '#ffc27a', halo: 10 }));
    const frame = (lamps?: NightSource[]) => { const t0 = performance.now(); if (lamps) paintOnlySources(lamps, bounds); const t1 = performance.now(); r.render(scene, cam); const t2 = performance.now(); gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, one); return { paint: t1 - t0, draw: t2 - t1, card: performance.now() - t2 }; };
    paintOnlySources([], bounds); for (let i = 0; i < 30; i++) { frame(); await tick(); }
    const still = frame(); await tick(); const first = frame(lamp(1)); await tick(); for (let i = 0; i < 10; i++) { frame(); await tick(); } const later = frame(lamp(2)); r.dispose(); return { still, first, later };
  },
});
