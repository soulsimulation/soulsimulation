// A page with nothing but Souls: the characters and one uploaded body, loaded and drawn by the page's own classes (#10667).
//   ?arm=today   three's own loader, characters shrunk by the page, as LiveWorld had it
//   ?arm=new     LiveWorld's loader now
//   ?arm=large   as today, but direction, roughness and shading at 1024: what a character loses at 512
import * as THREE from 'three';
import { GLTFLoader, type GLTF } from 'three/addons/loaders/GLTFLoader.js'; import { DRACOLoader } from 'three/addons/loaders/DRACOLoader.js'; import { RoomEnvironment } from 'three/addons/environments/RoomEnvironment.js';
import { FloaterView } from '../../../mars/viewer/app/engine-view/floaters.ts';
import { WorldBodyModels } from '../../../apps/web/src/WorldBodyModels.ts';
import { pictureLoader } from '../../../apps/web/src/gen-mesh/gltf-assets.ts';
import { pictureStats } from '../../../apps/web/src/gen-mesh/model-pictures.ts';
import { fitTextures, texturesOf } from '../../../apps/web/src/gen-mesh/texture-budget.ts';

const arm = new URLSearchParams(location.search).get('arm') ?? 'new', WHO = ['green-patterns-blue', 'shuijing', 'verdelis', 'mycos', 'kalama', 'kweku'];
const renderer = new THREE.WebGLRenderer({ antialias: true }); renderer.setSize(innerWidth, innerHeight); renderer.toneMapping = THREE.ACESFilmicToneMapping; document.body.append(renderer.domElement);
const scene = new THREE.Scene(), camera = new THREE.PerspectiveCamera(40, innerWidth / innerHeight, 0.05, 100), sun = new THREE.DirectionalLight(0xfff2e0, 3); scene.background = new THREE.Color(0x9fb4c0); sun.position.set(6, 5, 4); scene.add(sun);
const light = () => { const p = new THREE.PMREMGenerator(renderer); scene.environment = p.fromScene(new RoomEnvironment(), 0.04).texture; scene.environmentIntensity = 0.5; p.dispose(); }; light();
const plain = new GLTFLoader().setDRACOLoader(new DRACOLoader().setDecoderPath('/draco/')), loader = arm === 'new' ? pictureLoader(plain) : plain;
async function large(g: GLTF) { for (const t of texturesOf(g)) { const im = t.image as ImageBitmap, k = 1024 / Math.max(im.width, im.height); if (k < 1) { t.image = await createImageBitmap(im, { resizeWidth: im.width * k, resizeHeight: im.height * k, resizeQuality: 'high', premultiplyAlpha: 'none' }); t.needsUpdate = true; } } }
const prepareModel = arm === 'new' ? undefined : arm === 'large' ? large : fitTextures;
const entities = Object.fromEntries(WHO.map((w, i) => [w, { p: [0, 1.5, i * 3], yaw: 0, pitch: 0, roll: 0, speed: 0, state: {} }])) as never;
let view: FloaterView; const heads = async () => { view = new FloaterView(scene, { baseUrl: '/characters/', loader, prepareModel }); for (const w of WHO) view.add(w, { family: 'floater', type: 'ceramic', model: w, radius: 0.35 } as never); await Promise.race([view.ready(), new Promise((r) => setTimeout(r, 60_000, 0))]); for (const w of WHO) if (view.object(w)?.userData.bodyModel !== w) console.error('no', w, view.object(w)?.userData.bodyModel); view.update(entities, 0, 0.05); };
/** The rig wears one plain colour a part: here the picture lies flat on it, one metre wide, so that 1024 is about a dot a dot at 1.5 m. */
const pattern = (o: THREE.Object3D) => { o.updateWorldMatrix(true, true); const v = new THREE.Vector3(); o.traverse((x) => { const m = x as THREE.Mesh; if (!m.isMesh) return; const n = m.geometry.attributes.position!.count, uv = new Float32Array(n * 2); for (let i = 0; i < n; i++) { m.getVertexPosition(i, v).applyMatrix4(m.matrixWorld); uv[i * 2] = -v.z - 2.5; uv[i * 2 + 1] = 2.1 - v.y; } m.geometry.setAttribute('uv', new THREE.BufferAttribute(uv, 2)); }); };
const bodies = new WorldBodyModels(loader, (m) => console.error(m)), url = `/v1/edge/body/assets/body_${'a'.repeat(64)}.glb`;
const ready = Promise.all([heads(), (async () => { bodies.sync({ one: { kind: 'human', body: { family: 'humanoid', type: 'humanoid', modelUrl: url } } }, { one: { p: [0, 0, -3], state: {} } } as never); for (const from = performance.now(); !bodies.templates.size;) { if (performance.now() - from > 40_000) { console.error('no uploaded body', await plain.loadAsync(url).then(() => 'though its file loads', String)); return; } await new Promise((r) => setTimeout(r, 50)); } const o = [...bodies.templates.values()][0].gltf.scene; o.position.set(0, 0, -3); o.rotation.y = Math.PI / 2; scene.add(o); pattern(o); })()]);
const draw = () => renderer.render(scene, camera); renderer.setAnimationLoop(draw);
renderer.domElement.addEventListener('webglcontextrestored', light);
const pictures = () => { const all = new Map<unknown, THREE.Texture>(); scene.traverse((o) => { const m = (o as THREE.Mesh).material as unknown as Record<string, THREE.Texture> | undefined; if (m) for (const v of Object.values(m)) if (v?.isTexture) all.set(v.source, v); }); return [...all.values()]; };
Object.assign(window, { __bodies: {
  ready, who: [...WHO, 'uploaded'],
  /** The picture from `far` metres before the face of number `i`, drawn now. */
  shot(i: number, far: number) { const face = i < WHO.length ? new THREE.Vector3(0.3, view.object(WHO[i])!.position.y, i * 3) : new THREE.Vector3(0.1, 1.6, -3); camera.position.copy(face).add(new THREE.Vector3(far, 0, 0)); camera.lookAt(face); draw(); return renderer.domElement.toDataURL('image/png'); },
  weights() { let page = 0, card = 0; const sizes: string[] = []; for (const t of pictures()) { const im = t.image as ImageBitmap; card += im.width * im.height * 4 * 4 / 3; if (im instanceof ImageBitmap) page += im.width * im.height * 4; sizes.push(`${im.width}`); } return { page: +(page / 1e6).toFixed(1), card: +(card / 1e6).toFixed(1), sizes: sizes.join(' '), ...pictureStats }; },
  /** How long until what the camera sees now stays the same: ms and frames. */
  async until() { const from = performance.now(); let was = '', at = 0, frames = 0, changed = 0; while (performance.now() - from < 1200) { await new Promise(requestAnimationFrame); draw(); const now = renderer.domElement.toDataURL('image/webp', 0.5); frames++; if (now !== was) { was = now; at = performance.now() - from; changed = frames; } } return { ms: Math.round(at), frames: changed }; },
  async lose() { const e = renderer.getContext().getExtension('WEBGL_lose_context')!; e.loseContext(); await new Promise((r) => setTimeout(r, 500)); e.restoreContext(); },
  /** The view goes and comes again, as after a new welcome; the picture of the very first frame. */
  async remount(i: number, far: number) { view.dispose(); draw(); await heads(); return (window as unknown as { __bodies: { shot(i: number, far: number): string } }).__bodies.shot(i, far); },
} });
