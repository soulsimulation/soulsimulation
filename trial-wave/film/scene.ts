import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { HumanoidKit } from '../../apps/web/src/humanoid/compose.ts';
import { appearanceFromSeed } from '../../apps/web/src/humanoid/look-seeded.ts';
import { V2Bridge } from '../../apps/web/src/v2-engine/bridge.ts';
import { seededLooksReady } from '../../apps/web/src/v2-engine/take-bodies.ts';
import { CHARACTER_WIRE } from '../../mars/viewer/app/engine-view/character-wire.ts';
import { setHumanGround } from '../../mars/viewer/app/engine-view/humans.ts';
import { templateFromGltf } from '../../mars/viewer/app/engine-view/people.ts';
import { RecordedGaitContinuity } from '../../mars/viewer/app/engine-view/recorded-gait-continuity.ts';
import { TakePeople } from '../../mars/viewer/app/engine-view/take-replay.ts';
const Q = 2 ** 30, T0 = 1_000_000_000_000, PART = 600_000, AT = T0 + 2_900_000, L = 1_200_000;
const SEAT = 'fixture:seat@1', CUP = 'fixture:cup@1', BODY = 'souls:humanoid@1', enc = (v: unknown) => new TextEncoder().encode(JSON.stringify(v));
const family = { kind: BODY, resources: [{ name: 'souls:hand-left', class: 2, slot: 1 }, { name: 'souls:hand-right', class: 2, slot: 2 }] };
const facing = (deg: number) => { const a = deg * Math.PI / 180; return [Math.round(Math.cos(a / 2) * Q), 0, Math.round(-Math.sin(a / 2) * Q), 0]; };
type B = { x: number; z: number; to: number; size?: string; look?: number; seated?: boolean; holds?: 1 | 2; moves?: [string, number, number, (1 | 2)?, number?][]; walk?: [number, number, number] };
export type Scene = { bodies: B[]; camera: [number, number, number, number, number, number, number]; from: number; until: number };
let templates: any[] = []; const looks = new Map<string, any>();
export function use(t: any[], l: Map<string, any>) { templates = t; for (const [k, v] of l) looks.set(k, v); }
export async function load() {
  await seededLooksReady(); setHumanGround(() => 0); const loader = new GLTFLoader();
  templates = await Promise.all(Object.keys(CHARACTER_WIRE).map(async (name) => { const w = (CHARACTER_WIRE as any)[name], m: any = await loader.loadAsync('/rig/' + w.mesh); m.animations = (await loader.loadAsync('/rig/' + w.clips)).animations; return templateFromGltf(name, m); }));
  const kit = new HumanoidKit(loader, '/humanoid/'); for (let i = 0; i < 10; i++) looks.set('look' + i, await kit.template(appearanceFromSeed(i * 7919 + 3) as never));
}
export function stage(renderer: THREE.WebGLRenderer, s: Scene, w: number, h: number) {
  const b = new V2Bridge({ rulesVersion: 'film/1' }), node = (id: string, parent: string | null, kind: string, pos: number[], extra = {}) => ({ id, parent, kind, pos, slot: null, rot: [Q, 0, 0, 0], at: null, ...extra });
  const ids = s.bodies.map((_, i) => `b.${i + 7}`), hash = (i: number) => ((i + 1).toString(16).padStart(2, '0')).repeat(32), limb = (n?: number) => n ? { limbs: [n === 1 ? 'souls:hand-left' : 'souls:hand-right'] } : {};
  b.looks(s.bodies.map((x, i) => ({ hash: hash(i), size: x.size ?? 'standard', legacy: [{ family: 'humanoid' }], resources: [['souls:hand-left', 2, 1], ['souls:hand-right', 2, 2]] })) as never);
  const mm = (n: number) => Math.round(n * 1e6);
  b.receive({ t: 'snapshot', s: { removed: [], nodes: [node('w.0', null, 'souls:place@1', [0, 0, 0], { family }), node('k.1', null, 'souls:kind@1', [0, 0, 0], { defines: CUP, entry: enc({ owner: 'thing', points: { grip: { role: 'grip', at_mm: [0, 40, 0] } } }) }),
    node('k.2', null, 'souls:kind@1', [0, 0, 0], { defines: SEAT, entry: enc({ owner: 'thing', slots: { seat: { admits: 'body', posture: 'sit', at_mm: [0, 460, 0], yaw_mdeg: 0 } } }) }),
    ...s.bodies.flatMap((x, i) => [...(x.seated ? [node(`t.${i + 1}`, 'w.0', SEAT, [mm(x.x), 0, mm(x.z)], { rot: facing(x.to) })] : []),
      node(ids[i], x.seated ? `t.${i + 1}` : 'w.0', BODY, x.seated ? [0, 0, 0] : [mm(x.walk ? x.x : x.x), 0, mm(x.z)], { body: hash(i), soul: `film-${i}`, ...(x.seated ? { slot: 1, at: T0 } : { rot: facing(x.to) }) }), ...(x.holds ? [node(`c.${i + 1}`, ids[i], CUP, [0, 0, 0], { slot: x.holds })] : [])])] } } as never);
  const moves = s.bodies.flatMap((x, i) => (x.moves ?? []).map(([name, at, lasts, hand, target], k) => ({ body: ids[i], name: `souls:${name}`, start: AT + at * 1e6, ends: [AT + at * 1e6 + lasts * 4e5, AT + (at + lasts) * 1e6], target: target === undefined ? null : ids[target], run: `m${i}-${k}`, ...limb(hand) })));
  for (let n = 0; n < 24; n++) { const from = T0 + n * PART, samples: unknown[] = [];
    s.bodies.forEach((x, i) => { if (!x.walk) return; const [vx, vz, at] = x.walk; for (let t = from; t < from + PART; t += 50_000) if (t >= AT + at * 1e6) { const d = (t - AT) / 1e6 - at; samples.push([ids[i], 'w.0', null, t, mm(x.x + vx * d), 0, mm(x.z + vz * d)]); } });
    samples.sort((p: any, q: any) => p[3] - q[3]);
    b.receive({ t: 'part', p: { number: n, from, to: from + PART, removed: [], samples, moves: moves.filter((m) => m.start >= from && m.start < from + PART), runEnds: [], nodes: [], carryChanges: [] } } as never); }
  const chunks = (b as any).view.takes.chunks.slice().sort((x: any, y: any) => x.take.startTick - y.take.startTick), gait = new RecordedGaitContinuity(), takes = chunks.map((c: any) => ({ take: c.take, walked: gait.offsets(chunks as never, c as never) }));
  const picture = () => { const object = new THREE.Mesh(new THREE.CylinderGeometry(.035, .03, .09, 16), new THREE.MeshStandardMaterial({ color: '#b8452e' })); object.geometry.translate(0, .045, 0); return { object, grip: [0, .04, 0], bounds: { min: [-.04, 0, -.04], max: [.04, .09, .04] }, dispose() {} }; };
  const people = new TakePeople(takes[0].take, { heldPicture: picture as never }); people.setTemplates(templates); people.setBodyTemplates(looks);
  const humans = (people as any).humans, setFrame = humans.setFrame.bind(humans); const wear = (p: any, look: string): any => { const o = { ...p, bodyModel: look }; // the look in the poses it comes from too: a pose of another look is none to come from
    for (const k of ['seatOrigin', 'clipOrigin', 'heldArmOrigin']) if (o[k]) o[k] = { ...o[k], ...(o[k].sample ? { sample: wear(o[k].sample, look) } : {}), ...(o[k].history ? { history: o[k].history.map((h: any) => ({ ...h, sample: wear(h.sample, look) })) } : {}) };
    if (o.seatGlide?.startSample) o.seatGlide = { ...o.seatGlide, startSample: wear(o.seatGlide.startSample, look) }; return o; };
  humans.setFrame = (all: any[], ...more: any[]) => setFrame(all.map((p) => { const look = s.bodies[Number(/b[._](\d+)$/.exec(p.id)![1]) - 7].look; return look === undefined ? p : wear(p, 'look' + look); }), ...more);
  const scene = new THREE.Scene(); scene.background = new THREE.Color('#b9d2e6'); scene.fog = new THREE.Fog('#b9d2e6', 30, 90);
  const ground = new THREE.Mesh(new THREE.PlaneGeometry(200, 200).rotateX(-Math.PI / 2), new THREE.MeshStandardMaterial({ color: '#cfae7c' })); ground.receiveShadow = true; scene.add(ground, new THREE.HemisphereLight('#dfeaf5', '#a88a60', 1.6), people.group);
  const sun = new THREE.DirectionalLight('#fff3dd', 2.4); sun.position.set(6, 9, 5); sun.castShadow = true; sun.shadow.mapSize.set(2048, 2048); Object.assign(sun.shadow.camera, { left: -8, right: 8, top: 8, bottom: -8, far: 40 }); scene.add(sun);
  for (const x of s.bodies) if (x.seated) { const box = new THREE.Mesh(new THREE.BoxGeometry(.42, .46, .42), new THREE.MeshStandardMaterial({ color: '#7d5b3c' })); box.position.set(x.x, .23, x.z); box.rotation.y = -x.to * Math.PI / 180; box.castShadow = box.receiveShadow = true; scene.add(box); }
  const [cx, cy, cz, tx, ty, tz, fov] = s.camera, camera = new THREE.PerspectiveCamera(fov, w / h, .1, 200); camera.position.set(cx, cy, cz); camera.lookAt(tx, ty, tz);
  return { draw(sec: number) {
    const t = AT + sec * 1e6, tick = t / 50_000, { take, walked } = takes.find((x: any) => x.take.startTick <= tick && tick < x.take.startTick + x.take.ticks)!;
    people.setTake(take, walked); people.setWaterHistory(takes.map((x: any) => x.take).filter((x: any) => x.startTick <= take.startTick + take.ticks && x.startTick + x.ticks >= tick - 80));
    people.show((tick - take.startTick) * .05, t / 1e6 + 5); people.heldAgain(); people.group.traverse((o: any) => { if (o.isMesh) { o.castShadow = true; o.frustumCulled = false; } });
    renderer.render(scene, camera);
  }, people, dispose() { people.dispose(); } };
}
export function renderer(canvas: HTMLCanvasElement, w: number, h: number) { const r = new THREE.WebGLRenderer({ canvas, antialias: true, preserveDrawingBuffer: true }); r.setSize(w, h, false); r.shadowMap.enabled = true; r.toneMapping = THREE.ACESFilmicToneMapping; r.toneMappingExposure = .9; return r; }
