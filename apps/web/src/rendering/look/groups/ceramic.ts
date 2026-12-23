// #9607: glazed ceramic that holds up at walking distance: a clear glaze with its own highlight over a matt body, made in
// the shader (../ceramic/glaze.ts) from two maps the page draws itself (../ceramic/maps.ts) and from how the shape bends
// (../ceramic/curvature.ts). Never on phones.
import * as THREE from 'three';
import { beside, type Points } from '../ceramic/beside.ts';
import { packed, sliced, squash } from '../ceramic/curvature.ts';
import { glintsDone, glintsOnGlaze, patchGlaze, patchTrim } from '../ceramic/glaze.ts';
import { drawCeramicMaps, type CeramicMaps } from '../ceramic/maps.ts';
import { patchSources } from '../ceramic/sources.ts';
import type { LookRecord } from '../record.ts';
import { registerLookFrame, registerLookPatch, type LookFrameContext } from '../registry.ts';
import type { LookTier } from '../tiered.ts';
import { insidePicture, mirrorPlace } from './reflections.ts';
import { lookMatches } from './subjects.ts';

export const ceramic = {
  /** What is glazed ceramic: patterns as in `subjects`. None: nothing is drawn, read or worked out. */
  of: [] as readonly string[],
  /** The clear glaze: how much of it (0 to 1), and how blurred its highlight is. */
  coat: 1,
  coatRough: 0.14,
  /** What the glaze mirrors of the sky, the ground and the inside, 1 as bright as the page draws them; 0: no more than the
   *  body's own light from the sky and the ground. By night it is 1 at most. Above 1 as for the round glass (#9596): the page
   *  draws what stands in the sun far less bright against the shade than it is. */
  mirror: 2,
  /** How much of it at the rim, where the surface is looked at along itself; 1 is physical. */
  mirrorRim: 1,
  /** Roughness of the clay body under it. */
  bodyRough: 0.55,
  /** Depth of the waves, pinholes and orange peel in the glaze; 0: flat. */
  relief: 1,
  /** Thick glaze: how strongly it colours, and what is left of white light after one thickness of it. */
  pool: 0.9,
  deep: '#86a88a',
  /** Where a shape stands out the glaze is thin and the clay under it rusts: how much, the clay's colour, and the stain it
   *  leaves in thin glaze and in the crackle. */
  edge: 1.2,
  clay: '#7a4226',
  stain: '#8a5a36',
  /** Hairlines in the glaze: a wide net where it is thin, a fine one where it is thick. */
  crackle: 0.6,
  /** Iron specks, and their colour. */
  speckle: 0.7,
  iron: '#3a2417',
  /** Pinholes. */
  pits: 1,
  /** Dust on what faces up, and its colour. */
  dust: 0.22,
  dustColour: '#b07a50',
  /** Rust on rims that water draws down from there: how much, and after how many metres a third of it is left. */
  threads: 0.8,
  drawn: 0.5,
  /** Casting joints across a limb: metres between them, about, and their width. Only where the asset says how far along a
   *  limb a vertex lies (a glTF `_SPAN`, metres, below 0 where limbs meet, and `_ALONG`, the direction and how sure). */
  joints: 7,
  jointWide: 0.008,
  /** At night: the brightest the moon's image in the glaze gets, and a lamp's (linear, before the exposure); and how much wider
   *  the moon's is than the sun's (added to its squared roughness squared). */
  moon: 0.1,
  lamp: 0.25,
  moonWide: 0.006,
  /** Metres from the eye where the colour begins to return to the asset's own, and where it is: from there on only its
   *  skin is this one's. */
  ownColour: [16, 40] as readonly [number, number],
  /** Metres one pixel covers at which the finest marks begin to go; cracks are gone at 1.5 times this (6 m away), specks and
   *  pinholes at 2.5 times. The broad waves fade by themselves. */
  fine: 0.003,
  /** Metres over which a shape's bend is averaged: for its rims, where glaze breaks, and for its hollows, where it pools. */
  rims: 0.25,
  hollows: 1.6,
  /** Metres from what holds the panes (`trim`) over which glaze was drawn to it: the nearer third is thick, the middle thin; 0: none was. */
  beside: 0.8,
  /** Side of the near map, in pixels: 2048 takes 22 MB on the card, 1024 a quarter. */
  px: 2048,
  /** What holds the panes in the ceramic (seals, bars, fixings): what it is made of. The first entry that fits counts. */
  trim: [] as readonly { of: string; colour: string; rough: number; metal: number }[],
  /** Dust on it, where it faces up. */
  trimDust: 0.12,
  /** For the workshop: paint every surface by where the detail you see comes from. Blue: measured (the asset's own map
   *  has it). Orange: invented detail lies on it (from afar only the glaze's shine is left, and that is not shown). Grey: nowhere, the map is stretched or there is none. Green is kept for detail
   *  rearranged from photographs of the artist's work; there is none yet. */
  sources: false,
};

const trimOf = (material: THREE.Material, object: THREE.Object3D | null, { ceramic: c }: LookRecord) => c.trim.find(({ of }) => lookMatches([of], material, object));
const wanted = ({ ceramic: c }: LookRecord, tier: LookTier) => tier === 'full' && c.of.length > 0;
const glazed = (material: THREE.Material, object: THREE.Object3D | null, record: LookRecord, tier: LookTier) =>
  wanted(record, tier) && (material as THREE.MeshStandardMaterial).isMeshStandardMaterial === true && lookMatches(record.ceramic.of, material, object);
const colour = () => ({ value: new THREE.Color() });
const uniforms = {
  uCeramicFine: { value: null as THREE.Texture | null }, uCeramicBroad: { value: null as THREE.Texture | null },
  uCeramicCoat: { value: new THREE.Vector4() }, uCeramicWear: { value: new THREE.Vector4() }, uCeramicMore: { value: new THREE.Vector4() }, uCeramicFar: { value: new THREE.Vector4() }, uCeramicNight: { value: new THREE.Vector4() },
  uCeramicMirror: { value: new THREE.Vector4(1, 1, 0, 0.5) }, uCeramicInside: { value: null as THREE.Texture | null }, ...mirrorPlace,
  uCeramicTrim: { value: 0 },
  uCeramicDeep: colour(), uCeramicClay: colour(), uCeramicStain: colour(), uCeramicIron: colour(), uCeramicDust: colour(),
};
registerLookPatch({ id: 'ceramic', order: 40, uniforms, applies: glazed, patch: (shader) => patchGlaze(shader, THREE.ShaderChunk.common) });
registerLookPatch({
  id: 'ceramic-trim', order: 40, uniforms: { uCeramicBroad: uniforms.uCeramicBroad, uCeramicDust: uniforms.uCeramicDust, uCeramicTrim: uniforms.uCeramicTrim },
  applies: (material, object, record, tier) => wanted(record, tier) && (material as THREE.MeshStandardMaterial).isMeshStandardMaterial === true && !!trimOf(material, object, record) && !glazed(material, object, record, tier),
  enter: (material, object, { record }) => {
    const m = material as THREE.MeshStandardMaterial, to = trimOf(m, object, record); if (!to) return;
    const was = m.color.clone(), { roughness, metalness } = m;
    m.color.set(to.colour); m.roughness = to.rough; m.metalness = to.metal;
    return () => { m.color.copy(was); m.roughness = roughness; m.metalness = metalness; };
  },
  patch: (shader) => patchTrim(shader, THREE.ShaderChunk.common),
});
// the lamps' glints (order 160) fall on the glaze
registerLookPatch({ id: 'ceramic-glints', order: 159, applies: glazed, patch: glintsOnGlaze });
registerLookPatch({ id: 'ceramic-glints-done', order: 161, applies: glazed, patch: glintsDone });
registerLookPatch({
  id: 'ceramic-sources', order: 900,
  applies: (material, _object, record, tier) => tier === 'full' && record.ceramic.sources && !(material as THREE.ShaderMaterial).isShaderMaterial,
  variant: (record) => String(record.ceramic.of.length > 0),
  patch: (shader) => patchSources(shader),
});

/** What the shader reads as `_curvature`, for rims and for hollows: 0 flat, above 0 standing out, 0.5 at HALF (curvature.ts); the third number is the rust water brought, the fourth how near the panes' seal is. An asset may bring its own (a glTF `_CURVATURE`,
 *  four numbers a vertex); one that has none reads 0 until it is worked out here. */
const NAME = '_curvature';
const FILL_MS = 2;
let maps: CeramicMaps | null = null, px = 0, filling: { step: ReturnType<typeof sliced<Int8Array>>; geometry: THREE.BufferGeometry } | null = null;
let done = new WeakSet<THREE.BufferGeometry>(); const ours = new Set<WeakRef<THREE.BufferGeometry>>();
const known = new WeakMap<THREE.Material, boolean>(), point = new THREE.Vector3();

/** What holds the panes, as it comes on the screen: a new piece has every shape read again, as glaze gathers beside it. */
const holds = new Map<THREE.BufferGeometry, THREE.Mesh>(), holding = new WeakMap<THREE.Material, boolean>();

/** The next shape drawn as ceramic whose bend nobody has worked out. Merged batches keep 0: their shapes come and go. */
function next({ renderer, scene, record }: LookFrameContext): THREE.Mesh | null {
  const { opaque } = renderer.renderLists.get(scene, 0), { trim, beside: reach } = record.ceramic;
  if (reach > 0 && trim.length) for (const { object, material, geometry } of opaque) {
    let is = holding.get(material); if (is === undefined) holding.set(material, is = !!trimOf(material, object, record) && !lookMatches(record.ceramic.of, material, object));
    if (is && geometry && !holds.has(geometry as THREE.BufferGeometry) && (object as THREE.Mesh).isMesh && !(object as THREE.InstancedMesh).isInstancedMesh && !(object as THREE.BatchedMesh).isBatchedMesh) { forgetShapes(); holds.set(geometry as THREE.BufferGeometry, object as THREE.Mesh); }
  }
  for (const { object, material, geometry } of opaque) {
    if (!geometry || done.has(geometry as THREE.BufferGeometry)) continue;
    let is = known.get(material); if (is === undefined) known.set(material, is = lookMatches(record.ceramic.of, material, object));
    if (!is || !(object as THREE.Mesh).isMesh) continue;
    done.add(geometry as THREE.BufferGeometry);
    if ((object as THREE.BatchedMesh).isBatchedMesh || !(geometry as THREE.BufferGeometry).attributes?.position || (geometry as THREE.BufferGeometry).attributes[NAME]) continue;
    return object as THREE.Mesh;
  }
  return null;
}
function begin(mesh: THREE.Mesh, reaches: readonly [number, number], drawn: number, reach: number) {
  const { geometry } = mesh, { index, attributes: { position } } = geometry, at = mesh.matrixWorld.clone();
  if ((mesh as THREE.InstancedMesh).isInstancedMesh) { const one = new THREE.Matrix4(); (mesh as THREE.InstancedMesh).getMatrixAt(0, one); at.multiply(one); }
  const placed = (from: typeof position, by: THREE.Matrix4): Points => ({ count: from.count, at: (i, out) => { point.fromBufferAttribute(from, i).applyMatrix4(by); out[0] = point.x; out[1] = point.y; out[2] = point.z; } }), shape = placed(position, at);
  const step = sliced(packed({ vertices: position.count, triangles: Math.floor((index ?? position).count / 3), corner: (i) => index ? index.getX(i) : i, at: shape.at },
    reaches, { source: (bend) => Math.min(1, Math.max(0, squash(bend, 0) - 0.14) * 4), metres: drawn }, beside(shape, [...holds].map(([g, m]) => placed(g.attributes.position, m.matrixWorld.clone())), reach)));
  filling = { step, geometry };
}
function finish({ step, geometry }: NonNullable<typeof filling>) {
  geometry.setAttribute(NAME, new THREE.BufferAttribute(step.value!, 4, true)); ours.add(new WeakRef(geometry));
}
function forgetShapes() {
  for (const ref of ours) ref.deref()?.deleteAttribute(NAME);
  ours.clear(); done = new WeakSet(); filling = null;
}
let reach = '';
registerLookFrame({
  id: 'ceramic',
  start: () => () => { forgetShapes(); holds.clear(); maps?.dispose(); maps = null; uniforms.uCeramicFine.value = uniforms.uCeramicBroad.value = uniforms.uCeramicInside.value = null; },
  frame(ctx) {
    const { renderer, record, record: { ceramic: c }, tier, changed, shot, daylight } = ctx;
    if (!wanted(record, tier)) return;
    // by day (the sun 13 degrees up and more) the sun's highlight stays as it is; at sunset (0.3) the page's pale fill light, its moon, already outshines it here
    uniforms.uCeramicNight.value.set(1 - THREE.MathUtils.smoothstep(daylight ?? 1, 0.3, 1), c.moon, c.lamp, c.moonWide);
    // the body's light from the sky has a strength of its own, and more by night; the mirror image undoes the first, by day
    const { strength, bounce } = record.environment, day = daylight ?? 1, seen = c.mirror * day, sky = 1 + (1 / Math.max(0.1, strength) - 1) * seen;
    uniforms.uCeramicInside.value = insidePicture();
    uniforms.uCeramicMirror.value.set(sky, sky * (1 + (1 / Math.max(0.1, bounce) - 1) * seen), uniforms.uCeramicInside.value ? Math.min(c.mirror, 1 + (c.mirror - 1) * day) : 0, c.mirrorRim);
    if (changed) {
      if (!maps || px !== c.px) { maps?.dispose(); maps = drawCeramicMaps(renderer, px = c.px); uniforms.uCeramicFine.value = maps.fine; uniforms.uCeramicBroad.value = maps.broad; }
      const now = `${c.rims} ${c.hollows} ${c.drawn} ${c.beside}`; if (reach !== now) { reach = now; forgetShapes(); }
      uniforms.uCeramicCoat.value.set(c.coat, c.coatRough, c.relief, c.bodyRough);
      uniforms.uCeramicWear.value.set(c.pool, c.edge, c.crackle, c.speckle);
      uniforms.uCeramicMore.value.set(c.pits, c.dust, c.fine, c.threads); uniforms.uCeramicFar.value.set(...c.ownColour, c.joints, c.jointWide);
      uniforms.uCeramicTrim.value = c.trimDust;
      uniforms.uCeramicDeep.value.set(c.deep); uniforms.uCeramicClay.value.set(c.clay); uniforms.uCeramicStain.value.set(c.stain); uniforms.uCeramicIron.value.set(c.iron); uniforms.uCeramicDust.value.set(c.dustColour);
    }
    const until = performance.now() + (shot ? Infinity : FILL_MS);
    do {
      if (!filling) { const mesh = next(ctx); if (!mesh) return; begin(mesh, [c.rims, c.hollows], c.drawn, c.beside); }
      if (filling!.step(until - performance.now())) { finish(filling!); filling = null; }
    } while (performance.now() < until);
  },
});
