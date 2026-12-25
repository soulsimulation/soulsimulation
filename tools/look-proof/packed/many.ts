// A page with nothing but public model files, loaded, drawn and packed by the page's own code (#10595): for frames.mjs --models, where
// a world has too few pictures to say what packing many of them does to the frames. `?tex=packed` packs, as in the page.
import * as THREE from 'three';
import { instantiate, loadAsset, setAssetSource } from '../../../apps/web/src/gen-mesh/gltf-assets.ts';
import { setTextureRenderer } from '../../../apps/web/src/gen-mesh/texture-budget.ts';

const files: string[] = await (await fetch('/models.json')).json(), side = Math.ceil(Math.sqrt(files.length)), STEP = 5;
const renderer = new THREE.WebGLRenderer({ antialias: true, powerPreference: 'high-performance' }); renderer.setSize(innerWidth, innerHeight); renderer.shadowMap.enabled = true; document.body.append(renderer.domElement);
const scene = new THREE.Scene(), camera = new THREE.PerspectiveCamera(45, innerWidth / innerHeight, 0.1, 500), sun = new THREE.DirectionalLight(0xffffff, 3); scene.background = new THREE.Color(0x9fb4c0);
sun.position.set(40, 60, 20); sun.castShadow = true; sun.shadow.mapSize.set(2048, 2048); Object.assign(sun.shadow.camera, { left: -45, right: 45, top: 45, bottom: -45, far: 200 }); scene.add(sun, new THREE.HemisphereLight(0xffffff, 0x887766, 1.2));
setTextureRenderer(renderer, scene, camera);
const seen = { files: files.length, stands: 0, failed: 0 }; Object.assign(window, { __many: seen });
const next = files.map((name, i) => ({ name, i })), load = async () => { for (let f = next.shift(); f; f = next.shift()) try {
  setAssetSource(f.name, `/models/${f.name}`); const m = instantiate(await loadAsset(f.name), { box: [4, 4, 4] }); m.object.position.set((f.i % side - side / 2) * STEP, 0, (Math.floor(f.i / side) - side / 2) * STEP); scene.add(m.object); seen.stands++;
} catch (e) { seen.failed++; console.warn(f.name, e); } };
for (let i = 0; i < 4; i++) void load();
let first = true;
const draw = (t: number) => { const a = t / 20_000, r = side * STEP * 0.55; camera.position.set(Math.cos(a) * r, 9, Math.sin(a) * r); camera.lookAt(0, 1, 0); renderer.render(scene, camera); if (first && seen.stands >= 5) { first = false; performance.mark('sim:card-done'); } requestAnimationFrame(draw); };
requestAnimationFrame(draw);
