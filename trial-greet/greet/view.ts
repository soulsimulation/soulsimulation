import * as THREE from 'three'; import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { HumanoidKit } from '../../apps/web/src/humanoid/compose.ts'; import { appearanceFromSeed } from '../../apps/web/src/humanoid/look-seeded.ts'; import { seededLooksReady } from '../../apps/web/src/v2-engine/take-bodies.ts';
import { CHARACTER_WIRE } from '../../mars/viewer/app/engine-view/character-wire.ts'; import { setHumanGround } from '../../mars/viewer/app/engine-view/humans.ts'; import { templateFromGltf } from '../../mars/viewer/app/engine-view/people.ts'; import { TakePeople } from '../../mars/viewer/app/engine-view/take-replay.ts';
import { SCENES, takesOf, wear, AT, type Scene } from './scenes.ts';
export const scenes = SCENES; let templates: any[] = []; const looks = new Map<string, any>();
export async function load() { await seededLooksReady(); setHumanGround(() => 0); const loader = new GLTFLoader();
  templates = await Promise.all(Object.keys(CHARACTER_WIRE).slice(0, 1).map(async (name) => { const w = (CHARACTER_WIRE as any)[name], m: any = await loader.loadAsync('/rig/' + w.mesh); m.animations = (await loader.loadAsync('/rig/' + w.clips)).animations; return templateFromGltf(name, m); }));
  const kit = new HumanoidKit(loader, '/humanoid/'); for (const i of new Set(Object.values(SCENES).flatMap((s) => s.bodies.map((b) => b.look!)))) looks.set('look' + i, await kit.template(appearanceFromSeed(i * 7919 + 3) as never)); return looks.size; }
export function stage(s: Scene, w: number, h: number) {
  const takes = takesOf(s), people = new TakePeople(takes[0].take, {} as never); people.setTemplates(templates); people.setBodyTemplates(looks);
  const humans = (people as any).humans, setFrame = humans.setFrame.bind(humans); humans.setFrame = (all: any[], ...more: any[]) => setFrame(all.map((p) => wear(p, 'look' + s.bodies[Number(/b[._](\d+)$/.exec(p.id)![1]) - 7].look)), ...more);
  const scene = new THREE.Scene(); scene.background = new THREE.Color('#b9d2e6'); scene.fog = new THREE.Fog('#b9d2e6', 30, 90);
  const ground = new THREE.Mesh(new THREE.PlaneGeometry(200, 200).rotateX(-Math.PI / 2), new THREE.MeshStandardMaterial({ color: '#cfae7c' })); ground.receiveShadow = true; scene.add(ground, new THREE.HemisphereLight('#dfeaf5', '#a88a60', 1.9), people.group);
  const sun = new THREE.DirectionalLight('#fff3dd', 2.2); sun.position.set(6, 8, 3); sun.castShadow = true; sun.shadow.mapSize.set(2048, 2048); Object.assign(sun.shadow.camera, { left: -4, right: 4, top: 4, bottom: -4, far: 40 }); scene.add(sun);
  for (const x of s.bodies) if (x.seated) { const box = new THREE.Mesh(new THREE.BoxGeometry(.42, .46, .42), new THREE.MeshStandardMaterial({ color: '#7d5b3c' })); box.position.set(x.x, .23, x.z); box.castShadow = box.receiveShadow = true; scene.add(box); }
  const cams = s.camera.map(([cx, cy, cz, tx, ty, tz, fov]) => { const c = new THREE.PerspectiveCamera(fov, w / h, .05, 200); c.position.set(cx, cy, cz); c.lookAt(tx, ty, tz); return c; });
  return { draw(rs: THREE.WebGLRenderer[], sec: number) { const t = AT + sec * 1e6, tick = t / 50_000, { take, walked } = takes.find((x: any) => x.take.startTick <= tick && tick < x.take.startTick + x.take.ticks)!;
    people.setTake(take, walked); people.setWaterHistory(takes.map((x: any) => x.take).filter((x: any) => x.startTick <= take.startTick + take.ticks && x.startTick + x.ticks >= tick - 80));
    people.show((tick - take.startTick) * .05, t / 1e6 + 5); people.heldAgain(); people.group.traverse((o: any) => { if (o.isMesh) { o.castShadow = true; o.frustumCulled = false; } }); rs.forEach((r, i) => r.render(scene, cams[i])); }, dispose() { people.dispose(); } }; }
export function renderer(canvas: HTMLCanvasElement, w: number, h: number) { const r = new THREE.WebGLRenderer({ canvas, antialias: true, preserveDrawingBuffer: true }); r.setSize(w, h, false); r.shadowMap.enabled = true; r.toneMapping = THREE.ACESFilmicToneMapping; r.toneMappingExposure = .95; return r; }
