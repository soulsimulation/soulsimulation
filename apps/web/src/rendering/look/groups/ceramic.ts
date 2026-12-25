// #9607: glazed ceramic that holds up at walking distance: a clear glaze with its own highlight over a matt body, made in
// the shader (../ceramic/glaze.ts) from two maps the page draws itself (../ceramic/maps.ts) and from how the shape bends
// (../ceramic/curvature.ts). Never on phones.
import * as THREE from 'three';
import { glintsDone, glintsOnGlaze, patchCoat, patchGlaze, patchTrim } from '../ceramic/glaze.ts';
import { drawCeramicMaps, type CeramicMaps } from '../ceramic/maps.ts';
import { CeramicShapes, type Drawn } from '../ceramic/shapes.ts';
import { patchSources } from '../ceramic/sources.ts';
import type { LookRecord } from '../record.ts';
import { registerLookFrame, registerLookPatch, lookProbe } from '../registry.ts';
import type { LookTier } from '../tiered.ts';
import { insidePicture, mirrorPlace } from './reflections.ts';
import { lookMatches } from './subjects.ts';
import { namesBody } from './surface.ts';
import { behindCard, frameShare, shotPage } from '../behind-card.ts';
import { placedVersion } from '../../../gen-mesh/placed-models.ts';
import { drawnList } from '../drawn-list.ts';

export const ceramic = {
  /** What is glazed ceramic: patterns as in `subjects`. None: nothing is drawn, read or worked out. */
  of: [] as readonly string[],
  /** The clear glaze: how much of it (0 to 1), and how blurred its highlight is. Smoother and stronger than this, a body in the shade
   *  shows what it mirrors instead of its paint, and the weakest light draws a hard line on every edge: polished metal, not fired clay. */
  coat: 0.6,
  coatRough: 0.3,
  /** What the glaze mirrors of the sky, the ground and the inside, 1 as bright as the page draws them; 0: no more than the
   *  body's own light from the sky and the ground. By night it is 1 at most. Above 1 as for the round glass (#9596): the page
   *  draws what stands in the sun far less bright against the shade than it is. */
  mirror: 1,
  /** How much of it at the rim, where the surface is looked at along itself; 1 is physical. */
  mirrorRim: 0.5,
  /** The least blur of what it mirrors (a roughness): unevenness too fine or too slow to be seen as such. */
  mirrorBlur: 0.55,
  /** Strength of the slow waves alone, times `relief`. */
  waves: 0.6,
  /** How much of the large tones, green in hollows and rust on rims, a shape gets that brings vertex colours: they are in those. The fine marks,
   *  the threads of rust and the line beside the panes do not depend on it. */
  tones: 0,
  /** Scanned sculptures that are glazed: a clear coat over the scan, whose colour, normals and roughness stay the artist's. `of`: floating bodies,
   *  one by one ('body:kalama'); `share`: how much of the coat (0: none of this); `rough`: how blurred its highlight is; `matt`: the scan's
   *  roughness from which on the coat thins, and where it is gone. No pattern of ours: that lies in the world and would swim over what moves. */
  scans: { of: [] as readonly string[], share: 0, rough: 0.28, matt: [0.65, 0.9] as readonly [number, number] },
  /** Roughness of the clay body under it. */
  bodyRough: 0.55,
  /** Depth of the waves, pinholes and orange peel in the glaze; 0: flat. */
  relief: 1,
  /** Thick glaze: how strongly it colours, and what is left of white light after one thickness of it. */
  pool: 0.9,
  deep: '#86a88a',
  /** How unevenly it lies over 20 to 40 cm: darker and deeper in colour where it is thick, paler where it is thin and on edges; 0: even. */
  uneven: 0,
  /** Where a shape stands out the glaze is thin and the clay under it rusts: how much, the clay's colour, and the stain it
   *  leaves in thin glaze. */
  edge: 1.2,
  clay: '#7a4226',
  stain: '#8a5a36',
  /** Iron specks, and their colour. */
  speckle: 0.7,
  iron: '#3a2417',
  /** Pinholes. */
  pits: 1,
  /** Dust on what faces up, and its colour. */
  dust: 0.22,
  dustColour: '#b07a50',
  /** Rust on rims that water draws down from there: how much, and after how many metres a third of it is left. */
  threads: 0.96,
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
  /** How far, in metres, a vertex looks for what holds the panes (`trim`): as far as from one vertex to the next, at least; 0: nothing gathers. */
  beside: 1.2,
  /** Against it glaze was drawn into a corner: metres of thicker glaze, and how much thicker (1: as thick as it gets). A thin line, a little deeper in colour. */
  corner: 0.016,
  gather: 0.25,
  /** Side of the near map, in pixels: 2048 takes 22 MB on the card, 1024 a quarter. */
  px: 2048,
  /** What holds the panes in the ceramic (seals, bars, fixings): what it is made of. The first entry that fits counts. */
  trim: [] as readonly { of: string; colour: string; rough: number; metal: number }[],
  /** Dust on it, where it faces up. */
  trimDust: 0.12,
  /** Where one is only a pixel or two wide: how much lighter its colour is, and how much of the light of the clay beside it it takes (0 to 1). */
  trimFar: [0.5, 1] as readonly [number, number],
  /** For the workshop: paint every surface by where the detail you see comes from. Blue: measured (the asset's own map
   *  has it). Orange: invented detail lies on it (from afar only the glaze's shine is left, and that is not shown). Grey: nowhere, the map is stretched or there is none. Green is kept for detail
   *  rearranged from photographs of the artist's work; there is none yet. */
  sources: false,
};

const trimOf = (material: THREE.Material, object: THREE.Object3D | null, { ceramic: c }: LookRecord) => c.trim.find(({ of }) => lookMatches([of], material, object));
const wanted = ({ ceramic: c }: LookRecord, tier: LookTier) => tier === 'full' && c.of.length > 0;
const coats = ({ ceramic: { scans } }: LookRecord, tier: LookTier) => tier === 'full' && scans.share > 0 && scans.of.length > 0;
const glazed = (material: THREE.Material, object: THREE.Object3D | null, record: LookRecord, tier: LookTier) =>
  wanted(record, tier) && (material as THREE.MeshStandardMaterial).isMeshStandardMaterial === true && lookMatches(record.ceramic.of, material, object);
const colour = () => ({ value: new THREE.Color() });
const uniforms = {
  uCeramicFine: { value: null as THREE.Texture | null }, uCeramicBroad: { value: null as THREE.Texture | null },
  uCeramicCoat: { value: new THREE.Vector4() }, uCeramicWear: { value: new THREE.Vector4() }, uCeramicMore: { value: new THREE.Vector4() }, uCeramicFar: { value: new THREE.Vector4() }, uCeramicNight: { value: new THREE.Vector4() },
  uCeramicMirror: { value: new THREE.Vector4(1, 1, 0, 0.5) }, uCeramicInside: { value: null as THREE.Texture | null }, ...mirrorPlace,
  uCeramicScan: { value: new THREE.Vector4() }, uCeramicOwn: { value: new THREE.Vector4() }, uCeramicReach: { value: new THREE.Vector4() }, uCeramicTrim: { value: 0 }, uCeramicTrimFar: { value: new THREE.Vector2() },
  uCeramicDeep: colour(), uCeramicClay: colour(), uCeramicStain: colour(), uCeramicIron: colour(), uCeramicDust: colour(),
};
registerLookPatch({ id: 'ceramic', order: 40, named: true, uniforms, applies: glazed, patch: (shader) => patchGlaze(shader, THREE.ShaderChunk.common) });
registerLookPatch({
  id: 'ceramic-trim', order: 40, named: true, uniforms: { uCeramicBroad: uniforms.uCeramicBroad, uCeramicDust: uniforms.uCeramicDust, uCeramicTrim: uniforms.uCeramicTrim, uCeramicTrimFar: uniforms.uCeramicTrimFar },
  applies: (material, object, record, tier) => wanted(record, tier) && (material as THREE.MeshStandardMaterial).isMeshStandardMaterial === true && !!trimOf(material, object, record) && !glazed(material, object, record, tier),
  enter: (material, object, { record }) => {
    const m = material as THREE.MeshStandardMaterial, to = trimOf(m, object, record); if (!to) return;
    const was = m.color.clone(), { roughness, metalness } = m;
    m.color.set(to.colour); m.roughness = to.rough; m.metalness = to.metal;
    return () => { m.color.copy(was); m.roughness = roughness; m.metalness = metalness; };
  },
  patch: (shader) => patchTrim(shader, THREE.ShaderChunk.common),
});
registerLookPatch({
  id: 'ceramic-scans', order: 40, named: true, uniforms: { uCeramicScan: uniforms.uCeramicScan, uCeramicOwn: uniforms.uCeramicOwn, uCeramicMirror: uniforms.uCeramicMirror, uCeramicNight: uniforms.uCeramicNight, uCeramicInside: uniforms.uCeramicInside, ...mirrorPlace },
  applies: (material, object, record, tier) => coats(record, tier) && (material as THREE.MeshStandardMaterial).isMeshStandardMaterial === true && namesBody(record.ceramic.scans.of, object),
  patch: (shader) => patchCoat(shader, THREE.ShaderChunk.common),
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

/** How long a usual frame may read shapes, in ms. */
const FILL_MS = 2;
let maps: CeramicMaps | null = null, px = 0, shapes: CeramicShapes | null = null, readFor = '', behind: (() => void) | null = null; const eye = new THREE.Vector3();
/** Who reads the shapes; another one when what they are read for changed. */
function reader(record: LookRecord): CeramicShapes {
  const { ceramic: c } = record, now = JSON.stringify([c.of, c.trim.map((t) => t.of), c.rims, c.hollows, c.drawn, c.beside]);
  if (!shapes || readFor !== now) { readFor = now; shapes?.forget(); shapes = new CeramicShapes((m, o) => lookMatches(c.of, m, o), (m, o) => !!trimOf(m, o, record) && !lookMatches(c.of, m, o)); }
  return shapes;
}
/** What would be drawn if a frame were drawn now, wherever one looks. */
function standing(scene: THREE.Scene): Drawn[] {
  const all: Drawn[] = []; scene.updateMatrixWorld();
  scene.traverseVisible((o) => { const { isMesh, material, geometry } = o as THREE.Mesh; if (isMesh) for (const m of Array.isArray(material) ? material : [material]) all.push({ object: o, material: m, geometry }); }); return all;
}
registerLookFrame({
  id: 'ceramic',
  /** Behind the arrival card, once the world stands: the glaze would gather in its corners in front of whoever arrives (#10597). */
  beforeLink({ scene, record, tier }) {
    if (behind || !wanted(record, tier) || shotPage()) return;
    let placed = -1, all: Drawn[] = [];
    behind = behindCard('built', (until) => { if (placed !== placedVersion()) { placed = placedVersion(); all = standing(scene); } reader(record).read(scene, all, record.ceramic, until - performance.now()); });
    return () => { behind?.(); behind = null; shapes?.forget(); shapes = null; readFor = ''; };
  },
  start: () => { const unask = lookProbe('__ceramicShapes', () => shapes && { held: shapes.held, busy: shapes.busy, longest: shapes.longest }); return () => { unask(); shapes?.forget(); shapes = null; readFor = ''; maps?.dispose(); maps = null; uniforms.uCeramicFine.value = uniforms.uCeramicBroad.value = uniforms.uCeramicInside.value = null; }; },
  frame(ctx) {
    const { renderer, scene, record, record: { ceramic: c }, tier, changed, shot, daylight, camera } = ctx;
    const own = wanted(record, tier); if (!own && !coats(record, tier)) return;
    // by day (the sun 13 degrees up and more) the sun's highlight stays as it is; at sunset (0.3) the page's pale fill light, its moon, already outshines it here
    uniforms.uCeramicNight.value.set(1 - THREE.MathUtils.smoothstep(daylight ?? 1, 0.3, 1), c.moon, c.lamp, c.moonWide);
    // the body's light from the sky has a strength of its own, and more by night; the mirror image undoes the first, by day
    const { strength, bounce } = record.environment, day = daylight ?? 1, seen = c.mirror * day, sky = 1 + (1 / Math.max(0.1, strength) - 1) * seen;
    uniforms.uCeramicInside.value = insidePicture();
    uniforms.uCeramicMirror.value.set(sky, sky * (1 + (1 / Math.max(0.1, bounce) - 1) * seen), uniforms.uCeramicInside.value ? Math.min(c.mirror, 1 + (c.mirror - 1) * day) : 0, c.mirrorRim);
    if (changed) { uniforms.uCeramicScan.value.set(c.scans.share, c.scans.rough, ...c.scans.matt); uniforms.uCeramicOwn.value.set(c.tones, c.waves, c.mirrorBlur, 0); }
    if (!own) return;
    if (changed) {
      if (!maps || px !== c.px) { maps?.dispose(); maps = drawCeramicMaps(renderer, px = c.px); uniforms.uCeramicFine.value = maps.fine; uniforms.uCeramicBroad.value = maps.broad; }
      reader(record);
      uniforms.uCeramicCoat.value.set(c.coat, c.coatRough, c.relief, c.bodyRough);
      uniforms.uCeramicWear.value.set(c.pool, c.edge, 0, c.speckle);
      uniforms.uCeramicMore.value.set(c.pits, c.dust, c.fine, c.threads); uniforms.uCeramicFar.value.set(...c.ownColour, c.joints, c.jointWide);
      uniforms.uCeramicTrim.value = c.trimDust; uniforms.uCeramicTrimFar.value.set(...c.trimFar); uniforms.uCeramicReach.value.set(c.beside, c.corner, c.uneven, c.gather);
      uniforms.uCeramicDeep.value.set(c.deep); uniforms.uCeramicClay.value.set(c.clay); uniforms.uCeramicStain.value.set(c.stain); uniforms.uCeramicIron.value.set(c.iron); uniforms.uCeramicDust.value.set(c.dustColour);
    }
    shapes!.read(scene, drawnList(renderer, scene).opaque as Drawn[], c, shot ? Infinity : frameShare(FILL_MS, ctx.dt, tier), eye.setFromMatrixPosition(camera.matrixWorld));
  },
});
