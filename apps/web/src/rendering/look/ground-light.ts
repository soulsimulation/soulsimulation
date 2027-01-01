// Light the ground sends back up (#9945): what lies on the ground around the viewer, seen from straight above, is lit by
// the page's own sun, sky and lamps, and gathered into a low 3D grid of the light a downward-facing surface gets there.
//
//   seen   colour and height of the ground from above, and the lowest roof over it: the scene drawn with its own programs
//          under one even white light, a quarter a frame, when the viewer has moved on or something large came or went
//   lit    the light that ground sends back, in the open and under roofs apart: sun times both shadow maps, sky where nothing covers it, lamps
//   light  the grid: 16 rays down from each cell, wide ones from a blurred level of `lit`; two layers a frame, eased in
//
// While neither the light nor what it falls on changes, all this rests but for one small part in eight frames.
//
// "Ground" is what stands less than `cut` metres over the lowest surface around the viewer. Ribs, canopies and roofs are
// higher and never count. Under a roof (wide and closed, and smooth or level) a cell sees only ground under a roof, and above it none:
// a lawn does not light the room behind the wall. Where the grid knows nothing it changes nothing.
//
// Nothing of this is read back while the page runs: a read, however small, holds the page until the card has done all it was
// given (#9945). The hall's one light is worked out on the card, and the two colours a material needs besides the grid lie in
// one more layer of it.
//
// In a closed hall (hall-light.ts) a ray that would leave through the wall brings the walls' own light, and what looks up gets
// that light in place of the open sky's.
import * as THREE from 'three';
import { GRADE_A } from '../../atmosphere/grade.ts';
import type { Daylight } from '../../light/daylight.ts';
import { stillMap } from '../SunShadowCache.ts';
import { floorSeen, HALL_DEEP, HALL_GLSL, planHall, LOOKS, outline, outlineGlsl, SEEN, onDome, onWalls, SUM_SHELL_GLSL, thickPanes, upFor, WALL_GLSL, WAYS, type HallPlan } from './hall-light.ts';
import { groundUniforms } from './ground/surface.ts';
import { plainly, programsThere, type Whole } from './first-picture.ts';
import { lookWarn } from './material-hooks.ts';
import { UNDO_TONE } from './inside-mirror.ts';
import { arrivalMark } from '../../start/arrival-marks.ts';
import { AsPage } from './as-page.ts';
import { placedFiles } from './placed-files.ts';
import type { ShellMask } from './shell-mask.ts';

export type GroundLightTuning = { strength: number; lamps: number; lampsFar?: number; lampsHigh?: number; lampsTint?: string; walls: number; wallsTint?: number; wallsTone?: string; wallsToned?: number; wallsDay?: number; floor?: number; floorDay?: number; floorColour?: number; across: number; cut: number; roof: number; roofs: number; high: number };
/** Pixels along a side: drawn from above; lit; cells of the grid, and its layers. */
const DRAWN = 512, LIT = 256, CELLS = 96;
export const LAYERS = 12;
/** Metres: the layers stand this close together at the ground, and wider apart further up. */
const NEAR = 1.5;
/** The grid starts this far under the level found, for ground that falls away. */
const UNDER = 0.5;
/** Metres over the ground at which a thing no longer has the floor's own measure of a hall's light (`floorDay`). */
const LOW = 1.2;
/** Exposure while drawing: white stays under where any of the page's tone curves bends. */
const DIMMED = 0.7;
const DEEP = 30, NO_HOOK = () => {}, PLAIN = THREE.Object3D.prototype.onBeforeRender;

/** Height of a layer over the grid's foot, metres. */
export const layerHeight = (i: number, high: number) => NEAR * ((1 + high / NEAR) ** (i / (LAYERS - 1)) - 1);
type Spot = { x: number; z: number };
/** What the light is worked out around for a viewer here: some way on in the direction it looks. */
export function groundAhead(eye: Spot, target: Spot, across: number): Spot {
  const dx = target.x - eye.x, dz = target.z - eye.z, far = Math.hypot(dx, dz) || 1, on = Math.min(1, across / 5 / far);
  return { x: eye.x + dx * on, z: eye.z + dz * on };
}
/** The map's own middle: on whole steps, and kept until the viewer is well away from it. */
export function groundMiddle(eye: Spot, target: Spot, across: number, was: Spot | null): Spot {
  const { x, z } = groundAhead(eye, target, across), step = across / 16;
  if (was && Math.max(Math.abs(x - was.x), Math.abs(z - was.z)) < across / 9) return was;
  return { x: Math.round(x / step) * step, z: Math.round(z / step) * step };
}
/** The level most of these heights are at; NaN where nothing was hit. */
export function commonLevel(heights: ArrayLike<number>): number | null {
  const all = Array.from(heights).filter((h) => Number.isFinite(h)).sort((a, b) => a - b);
  return all.length ? all[all.length >> 1] : null;
}

type Drawn = THREE.Mesh & { isPoints?: boolean; isLine?: boolean; isSprite?: boolean; isSkinnedMesh?: boolean };
/** What is not ground: the sky, bodies, glow, what another drawing stands in for, the ground's own small stones (they come
 *  and go with the viewer), and for `roofs` whatever light comes through. `key` changes when a thing comes or goes, not
 *  when another level of detail of it is drawn (`levelCopies`: copies of what another mesh holds). */
export function sortScene(scene: THREE.Object3D): { left: THREE.Object3D[]; clear: THREE.Object3D[]; hooked: THREE.Object3D[]; lights: THREE.Light[]; key: number } {
  const out = { left: [] as THREE.Object3D[], clear: [] as THREE.Object3D[], hooked: [] as THREE.Object3D[], lights: [] as THREE.Light[], key: 0 };
  const files = placedFiles(), named = new Set<THREE.Object3D>(), add = (n: number) => { out.key = (Math.imul(out.key, 31) + n) | 0; };
  const visit = (o: THREE.Object3D, sky: boolean, file: THREE.Object3D | null) => {
    if (!o.visible) return;
    sky ||= o.name.startsWith('atmosphere'); file ??= files.get(o) ?? null;
    if ((o as THREE.Light).isLight) out.lights.push(o as THREE.Light);
    const d = o as Drawn;
    if (d.isMesh || d.isPoints || d.isLine || d.isSprite) {
      const m = Array.isArray(d.material) ? d.material[0] : d.material;
      if (sky || !d.isMesh || d.isSkinnedMesh || !m || o.userData.shadowProxy || o.userData.undrawn || o.userData.lookGround || m.blending !== THREE.NormalBlending || !m.colorWrite) out.left.push(o);
      else {
        if (m.transparent || (m as THREE.MeshPhysicalMaterial).transmission > 0) out.clear.push(o);
        if (o.onBeforeRender !== PLAIN && !(d as unknown as THREE.BatchedMesh).isBatchedMesh) out.hooked.push(o);   // a batch chooses there what this camera sees
        if (!file) add(o.id * 7 + d.geometry.id + (o.userData.levelCopies ? 0 : (d as unknown as THREE.InstancedMesh).count ?? (d as unknown as THREE.BatchedMesh).instanceCount ?? 0)); else if (!named.has(file)) { named.add(file); add(file.id * 7); }
      }
    }
    for (const c of o.children) visit(c, sky, file);
  };
  visit(scene, false, null);
  return out;
}

const QUAD = 'varying vec2 vAt;\nvoid main() { vAt = position.xy * 0.5 + 0.5; gl_Position = vec4( position.xy, 0.0, 1.0 ); }';
const screen = (uniforms: Record<string, THREE.IUniform>, fragmentShader: string) => new THREE.ShaderMaterial({ uniforms, vertexShader: QUAD, fragmentShader: `varying vec2 vAt;\n${fragmentShader}`, blending: THREE.NoBlending, depthTest: false, depthWrite: false, toneMapped: false });
/** Laid over what is there, `blendAlpha` of it. */
const eased = (m: THREE.ShaderMaterial) => Object.assign(m, { blending: THREE.CustomBlending, blendSrc: THREE.ConstantAlphaFactor, blendDst: THREE.OneMinusConstantAlphaFactor, blendAlpha: 1 });
/** The page's picture of a surface in one even white light, back to that surface's own colour. */
const OWN = /* glsl */`uniform float uVeil, uNeutral;
    ${UNDO_TONE}
    vec3 ownColour( vec4 c ) {
      vec3 s = clamp( c.rgb / max( c.a, 1e-3 ), 0.0, 1.0 ), own = mix( s / 12.92, pow( ( s + 0.055 ) / 1.055, vec3( 2.4 ) ), step( 0.04045, s ) );
      if ( uNeutral > 0.5 ) own = undoToe( undoNeutral( own ), 0.04 );
      if ( uVeil > 0.0 ) own = undoToe( own, uVeil );
      return clamp( own / ${DIMMED.toFixed(2)}, 0.0, 0.95 );
    }`;
/** Whether a place is in the hall, and how high that is over its foot. */
const IN_HALL = 'uniform sampler2D uHall; uniform vec2 uHallMin, uHallSize; uniform float uHallFoot; uniform sampler2D uHallSent;\nvec3 hallLight() { return texelFetch( uHallSent, ivec2( 0 ), 0 ).rgb; }\nvec2 hallAt( vec2 xz ) { return uHallSize.x > 0.0 ? textureLod( uHall, ( xz - uHallMin ) / uHallSize, 0.0 ).rg : vec2( 0.0 ); }';
const inHall = () => ({ uHall: { value: null }, uHallMin: { value: new THREE.Vector2() }, uHallSize: { value: new THREE.Vector2() }, uHallFoot: { value: 0 }, uHallSent: { value: null } });
const map = (size: number, mipmaps: boolean, type: THREE.TextureDataType = THREE.HalfFloatType, count = 1, format: THREE.PixelFormat = THREE.RGBAFormat) => {
  const t = new THREE.WebGLRenderTarget(size, size, { type, count, format, depthBuffer: false, generateMipmaps: mipmaps, minFilter: mipmaps ? THREE.LinearMipmapLinearFilter : THREE.LinearFilter, magFilter: THREE.LinearFilter, colorSpace: THREE.NoColorSpace });
  return t;
};
/** Metres over `cut` up to which the drawing of roofs sees: a house of five storeys. What is lowest counts only as far as `roof`. */
export const TALL = 20;
/** What a surface at `vHigh` leaves in that drawing, where the largest of each number stays (none: 0): how far the lowest one under
 *  `roof` is below that, 1 where there is one, and how high the highest of all is over `cut`. */
export const HEIGHTS_GLSL = ['vHigh < uRoof ? uRoof - vHigh : 0.0', 'vHigh < uRoof ? 1.0 : 0.0', 'max( 0.0, vHigh - uCut )'] as const;
/** The lowest and the highest of whatever is drawn, in one go: nothing hides anything, and the card keeps the largest. */
export const heights = () => new THREE.ShaderMaterial({ side: THREE.DoubleSide, depthTest: false, depthWrite: false, toneMapped: false, uniforms: { uRoof: { value: 0 }, uCut: { value: 0 } },
  blending: THREE.CustomBlending, blendEquation: THREE.MaxEquation, blendSrc: THREE.OneFactor, blendDst: THREE.OneFactor,
  vertexShader: /* glsl */`
    #include <common>
    #include <batching_pars_vertex>
    varying float vHigh;
    void main() {
      #include <batching_vertex>
      #include <begin_vertex>
      #include <project_vertex>
      vec4 highAt = vec4( transformed, 1.0 );
      #ifdef USE_BATCHING
      highAt = batchingMatrix * highAt;
      #endif
      #ifdef USE_INSTANCING
      highAt = instanceMatrix * highAt;
      #endif
      vHigh = ( modelMatrix * highAt ).y;
    }`,
  fragmentShader: `varying float vHigh;\nuniform float uRoof, uCut;\nvoid main() { gl_FragColor = vec4( ${HEIGHTS_GLSL.join(', ')}, 1.0 ); }` });

type Place = { x: number; z: number; level: number };
type Seen = { place: Place; colour: THREE.WebGLRenderTarget; ground: THREE.WebGLRenderTarget; tops: THREE.WebGLRenderTarget };
type Grid = { target: THREE.WebGL3DRenderTarget; min: THREE.Vector3; size: THREE.Vector3 };

/** What the materials read. `uGroundLight` rgb is what the grid adds to the light from below (less than 0 where the ground
 *  sends back less than the page takes for granted); a: how deep in a hall it is there (HallPlan.deep), over 0; under another
 *  roof, where somebody asks (`roofs`), that roof's height over the grid's foot, less than 0; else 0. Its
 *  last layer is no place: its first pixel is what the sky's map alone takes for granted from below, for materials without
 *  that map; its second, in a hall, what the walls send down less what the open sky does; its third the same for an upright side of
 *  those walls (`SHELL_READ`); over the second and the third stand the same two as they are down at the floor, which may have less or more of it. */
export const groundLight = {
  uGroundLight: { value: null as THREE.Data3DTexture | null },
  uGroundLightMin: { value: new THREE.Vector3() }, uGroundLightSize: { value: new THREE.Vector3(1, 1, 1) },
  /** x and z: what the light is worked out around; w: metres from there to where it has faded out. */
  uGroundLightAround: { value: new THREE.Vector4() },
  /** 0: nothing is looked up; it comes up to 1 once the ground is known. */
  uGroundLightOn: { value: 0 },
};
/** The grid's fourth number, out of how deep in a hall the place is, and a roof's height, metres over the grid's foot. A
 *  roof counts where it really covers, not in the strip along the outside of the walls; its height and not a share of it,
 *  for the layers are wide apart up there. */
export const HIGH_GLSL = 'deep > 0.0 ? deep : walled > 0.0 ? 0.0 : - uRoofs * covered * max( 0.0, roofHigh )';
/** That roof's height: rooms are found by the lowest ceiling, but a house is one up to its top, or all its upper floors stand in
 *  the open, on a roof (#10238). */
export const ROOF_HIGH_GLSL = 'max( lowest, highest ) - uMin.y';
/** How far a layer of the grid is in a house: over a tree, a lamp post or an awning beside one (`open`, `tops`) it is as far out as
 *  the lawn is, and has the light that comes from the lawn; else the house's walls, which look there for theirs, have dark patches. */
export const INDOORS_GLSL = 'inside * ( 1.0 - above * open )';
/** Cells of the grid in front of an upright side at which it asks for a roof. Heights fade out over a cell past the edge, along
 *  a slant over more: asked nearer, a wall's outer foot is dark in arcs, one for every cell. */
export const ASKED = 1.5;
/** Whether a point `high` metres over the grid's foot has the roof over it that the grid's number names, 0 to 1. */
export const UNDER_GLSL = 'smoothstep( 0.1, 0.9, - number - high )';
/** The height a side asks for, out of its own (`up`, metres over the grid's foot) and how far it faces up: one that looks down
 *  asks for the room under it, or a ceiling, which is the lowest roof there is, would stand in the open. */
export const ASKS_GLSL = 'max( 0.0, up + 1.2 * min( 0.0, facing ) )';
/** The hall's light for the ground, whose shader has no texture left for the grid: it lies in the corner texel of a picture the
 *  ground reads anyway and never up to its rim (`uGroundBend`, ground/surface.ts), with the hall's outline from above
 *  (hall-light.ts). It never leaves the card: reading 16 bytes back held the page for 100 ms, also when it was not waited for. */
export const floorLight = {
  uGroundBend: groundUniforms.uGroundBend, /** how much of the floor's light is the hall's, 0 until it is known */ uFloorPart: { value: 0 }, /** how much of its colour */ uFloorHue: { value: 1 },
  /** Metres out of the hall's middle to its side, and how soft that is, all the way round. */
  uFloorMiddle: { value: new THREE.Vector2() }, uFloorSides: { value: Array.from({ length: WAYS }, () => new THREE.Vector2(0, 1)) },
  uGroundLightAround: groundLight.uGroundLightAround, uGroundLightOn: groundLight.uGroundLightOn,
};
/** The third of the lights a hall sends, for its floor (`GroundLight.sent`). */
const FOR_FLOOR = new THREE.Box2(new THREE.Vector2(2, 0), new THREE.Vector2(3, 1));
/** For the ground's vertex shader. All its corners say the same, so it needs no `flat`: a browser on a Mac writes the corners of every draw anew for one. */
export const FLOOR_VERTEX_GLSL = 'uniform sampler2D uGroundBend; varying vec3 vFloorLight;', FLOOR_VERTEX_MAIN = 'vFloorLight = texelFetch( uGroundBend, ivec2( 0 ), 0 ).rgb;';
/** For its fragment shader: how much of its light from around it a place has from the hall, and that light: `hue`
 *  of its colour, for the rest the sky's, as bright on a ground that `sees` so much of each. */
export const FLOOR_LIGHT_GLSL = /* glsl */`
varying vec3 vFloorLight; uniform float uFloorPart, uFloorHue; uniform vec2 uFloorMiddle, uFloorSides[ ${WAYS} ]; uniform vec4 uGroundLightAround; uniform float uGroundLightOn;
${outlineGlsl('uFloorSides')}
vec3 floorFrom( vec3 sky, vec3 hall, vec3 sees, float hue ) { return mix( sky * dot( hall, sees ) / max( dot( sky, sees ), 1e-6 ), hall, hue ); }
float floorInHall( vec3 world ) {
  float near = 1.0 - smoothstep( 0.7, 1.0, distance( world.xz, uGroundLightAround.xz ) / uGroundLightAround.w );
  return inOutline( world.xz - uFloorMiddle ) * near * uFloorPart * uGroundLightOn;
}`;
/** Where a point stands in the grid. */
const IN_GRID = /* glsl */`
vec3 inGroundLight( vec3 world, vec3 least, vec3 size ) {
  float up = log2( 1.0 + max( world.y - least.y, 0.0 ) / ${NEAR.toFixed(2)} ) / log2( 1.0 + size.y / ${NEAR.toFixed(2)} );
  return vec3( ( world.xz - least.xz ) / size.xz, ( min( up, 1.0 ) * ${(LAYERS - 1).toFixed(1)} + 0.5 ) / ${(LAYERS + 1).toFixed(1)} );
}`;
/** Metres in front of a side where it is asked whether it stands in the hall: clear of its own wall, which the grid is too coarse for. */
export const AHEAD = 3.5;
/** How much a side is in a hall, where the grid's a in front of it is `deep`: a wall's outer side is not, at whatever height and
 *  under whatever hangs over it, and at a window's edge or a door it goes over in some metres, never in a line. */
export const IN_THE_HALL = /* glsl */`
float inTheHall( float deep ) { return smoothstep( ${(HALL_DEEP - 2).toFixed(1)}, ${(HALL_DEEP + 2).toFixed(1)}, deep ); }`;
/** For a material's fragment shader, beside `GROUND_LIGHT_GLSL`: how far a side facing `n` at `world` is in a room, under a
 *  roof; an upright side asks a little way in front of it, so the outside of a wall is outside. */
export const ROOFS_GLSL = /* glsl */`
#define LOOK_ROOMS
uniform float uGroundLightRoofs; uniform vec3 uRoomLight;
const vec3 LOOK_LUMA = vec3( 0.2126, 0.7152, 0.0722 );
float lookRoom = 0.0; // how far this side stands in the light of a room (groups/bounce.ts)
float roofOver( vec3 world, vec3 n ) {
  float near = 1.0 - smoothstep( 0.7, 1.0, distance( world.xz, uGroundLightAround.xz ) / uGroundLightAround.w );
  if ( near <= 0.0 ) return 0.0;
  float number = textureLod( uGroundLight, inGroundLight( world + vec3( n.x, 0.0, n.z ) * max( 1.5, uGroundLightSize.x * ${(ASKED / CELLS).toFixed(6)} ), uGroundLightMin, uGroundLightSize ), 0.0 ).a, up = world.y - uGroundLightMin.y, facing = n.y, high = ${ASKS_GLSL};
  return ${UNDER_GLSL} * near * uGroundLightOn * uGroundLightRoofs;
}`;
/** What a side in a hall gets from its walls; and what a side of those walls gets, in the same one read: facing up as all others, upright the
 *  light of a wall (`WALL_GLSL`), between them some of both. `foot` of either as it is down at a floor that has its own measure of that
 *  light: or a stone shines on the sand it lies in. */
const wallsRead = (x: string) => `textureLod( uGroundLight, vec3( ${x} / ${CELLS.toFixed(1)}, ( 0.5 + foot ) / ${CELLS.toFixed(1)}, ${((LAYERS + 0.5) / (LAYERS + 1)).toFixed(8)} ), 0.0 )`;
export const WALLS_READ = wallsRead('1.5');
export const SHELL_READ = wallsRead('( 2.5 - max( n.y, 0.0 ) )');
/** For a material's fragment shader: the light from below at `world` for a side facing `n`, to add to `irradiance`. */
export const GROUND_LIGHT_GLSL = /* glsl */`
uniform highp sampler3D uGroundLight; uniform vec3 uGroundLightMin, uGroundLightSize; uniform vec4 uGroundLightAround; uniform float uGroundLightOn;
${IN_GRID}${IN_THE_HALL}
vec3 groundLightFor( vec3 world, vec3 n, bool hasSkyMap ) {
  float high = max( world.y - uGroundLightMin.y - ${UNDER.toFixed(1)}, 0.0 );
  // an upright side looks at the ground in front of it; a wall, past the strip that counts as under its roof
  float front = min( 1.5 + 0.5 * high, 12.0 ); vec3 at = inGroundLight( world + vec3( n.x, 0.0, n.z ) * front, uGroundLightMin, uGroundLightSize );
  float near = 1.0 - smoothstep( 0.7, 1.0, distance( world.xz, uGroundLightAround.xz ) / uGroundLightAround.w );
  if ( near <= 0.0 ) return vec3( 0.0 );
  vec4 c = textureLod( uGroundLight, at, 0.0 );
  // far out in the open or deep in the hall that one lookup says it all: the other place is less than ${(2 * HALL_DEEP).toFixed(0)} m from it
  float hall = inTheHall( c.a > 0.0 && c.a < ${(2 * HALL_DEEP - 0.01).toFixed(2)} ? textureLod( uGroundLight, inGroundLight( world + n * ${AHEAD.toFixed(1)}, uGroundLightMin, uGroundLightSize ), 0.0 ).a : c.a );
  float foot = 1.0 - smoothstep( 0.0, ${LOW.toFixed(1)}, high );
  vec3 granted = hasSkyMap ? vec3( 0.0 ) : texelFetch( uGroundLight, ivec3( 0, 0, ${LAYERS} ), 0 ).rgb, walls = hall > 0.0 ? ${WALLS_READ}.rgb : vec3( 0.0 );
  return ( ( c.rgb + granted ) * ( 0.5 - 0.5 * n.y ) + walls * hall * ( 0.5 + 0.5 * n.y ) ) * near * uGroundLightOn;
}`;

const farLight = new THREE.Color(), farTint = new THREE.Color();
/** Lamps all over the floor of a hall, seen from `up` metres over them: how much of all that is below that floor fills. */
export const wideAt = ({ floor }: Pick<HallPlan, 'floor'>, up: number) => 1 - up / Math.sqrt(floor / Math.PI + up * up);
/** And how much of what they throw at a side that faces them is missing there in the lamps' grid, which leaves each one out
 *  beyond its reach (light-volume.ts: its fall-off, summed up over an endless floor of lamps). */
export const lostAt = (up: number, reach: number) => { const t = Math.min(1, Math.max(up, 0) / reach); return t * (8 / 3 - 2 * t + t ** 3 / 3); };
/** What crowns and things on the way leave of it: half of it at `half` metres up, a third at twice that. */
export const leftAt = (up: number, half: number) => 1 / (1 + Math.max(up, 0) / half);
export type GroundLightNow = { renderer: THREE.WebGLRenderer; scene: THREE.Scene; eye: THREE.Vector3; target: THREE.Vector3; light: Daylight; dt: number; seconds: number; shot: boolean; tuning: GroundLightTuning; /** Numbers of thick panes, where the record has them. */ glass?: { thickness?: number; body?: number };
  /** The lamps' grid (groups/volume.ts), or null. */
  lamps: { uVolume: { value: THREE.Data3DTexture | null }; uVolumeMin: { value: THREE.Vector3 }; uVolumeSize: { value: THREE.Vector3 }; uVolumeLight: { value: THREE.Color } } | null;
  /** All the lamps of that grid together, by weight, and the metres beyond which it leaves one out. */
  far?: { weight: number; reach: number };
  /** The walls of a closed hall as far as they are worked out (groups/volume.ts), and which meshes they are. */
  shell: { mask: ShellMask; is: (mesh: THREE.Mesh) => boolean } | null;
  /** How the scene is drawn: what was left out for want of a program is drawn again in the next frame. */
  whole?: Whole;
  /** The first map from above, while the rest of the programs is still being linked: without what has none. `renew` once they are there. */
  roughly?: Whole | null;
  /** No closed hall is to come here: the record names none, or it was looked for and is not there. */
  noHall: boolean;
  /** The height of the ground, null where there is none. */
  groundHeight: (x: number, z: number) => number | null;
};
/** The share of the map's side at which the light has faded out around `groundAhead`: the map, wherever its own middle
 *  is just then, reaches further, so nothing shows when it moves on. */
export const FADED = 0.35;
/** Seconds between two looks for things that came or went, and between two drawings because of one. */
const LOOK_AGAIN = 3, DRAW_AGAIN = 10;
/** Milliseconds a frame for the plan of a hall that has come: some thirty frames, once. */
const PLAN_MS = 1.5;
/** Frames in which a `?shot` page settles. */
const SETTLE = 30;
/** How far a layer goes towards its new value each time it is worked out. */
const EASE = 0.3;
/** So many seconds the first map waits for the programs of its roofs; then it is made without those that are missing, and the light comes. */
const ROOFS_AT_MOST = 10;
/** Seconds in which the light comes up after a page has opened. */
const COMES_UP = 1.5;
/** Frames between two times the hall's light is worked out, and how far it goes towards the new value each time. */
const FOLLOW_AGAIN = 6, FOLLOWS = 0.25;
/** Seconds in which a hall's light comes, goes, or goes over into another hall's: then it follows every frame, a little at a time. */
const GOES_OVER = 1;
/** Seconds the walls' light takes to come up: it is ready some time after the page opens, and must not be seen to begin. */
export const WALLS_UP = 6;
/** Nothing has changed: one part of the work in this many frames, so that what creeps (the sun, a shadow) is still followed. */
const RESTS = 8;
/** Frames of full work after a change, by which all layers are near their new value; and what counts as one. */
const AWAKE = 80, CHANGED = 0.03;
/** A closed hall the light is worked out for; `seen`: looked at all round, and summed up in `shell`. */
type Hall = { mask: ShellMask; plan: HallPlan; map: THREE.DataTexture; deep: THREE.Data3DTexture; views: THREE.WebGLRenderTarget; next: number; seen: boolean; thick: ReturnType<typeof thickPanes>; lit: boolean };
/** How much of the hall's light its floor takes in place of the open sky's: all of it down to a sun of some 12 degrees, and less
 *  with a lower one, to nothing as it sets. At dusk and at night what is worked out for a hall is darker than that sky, and the
 *  floor would go black between the lamps. A stand-in, by eye. */
export const byDay = (sun: THREE.DirectionalLight) => sun.intensity > 0 ? THREE.MathUtils.smoothstep(toSun.copy(sun.position).sub(sun.target.position).normalize().y, 0, 0.2) : 0;
/** `wallsTone` as the sums take it: the colour at a brightness of 1, and how much of the light is to have it, none at night. */
export const toneOf = ({ wallsTone = '#ffffff', wallsToned = 0 }: Pick<GroundLightTuning, 'wallsTone' | 'wallsToned'>, sun: THREE.DirectionalLight, out: THREE.Vector4) => {
  const { r, g, b } = farTint.set(wallsTone), bright = Math.max(1e-5, 0.2126 * r + 0.7152 * g + 0.0722 * b); return out.set(r / bright, g / bright, b / bright, wallsToned * byDay(sun));
};
/** Does this light differ from that by more than `CHANGED`, measured against the brighter of the two in each group of three? */
export function lightChanged(was: ArrayLike<number>, now: ArrayLike<number>): boolean {
  if (was.length !== now.length) return true;
  for (let i = 0; i < now.length; i += 3) {
    let most = 1e-3; for (let k = i; k < i + 3; k++) most = Math.max(most, Math.abs(was[k]), Math.abs(now[k]));
    for (let k = i; k < i + 3; k++) if (Math.abs(was[k] - now[k]) > CHANGED * most) return true;
  }
  return false;
}

export class GroundLight {
  /** Drawings from above so far, for tests and the curious. */
  drawings = 0;
  private readonly lit = map(LIT, true, THREE.HalfFloatType, 2);
  private readonly roof = map(LIT, false);
  private readonly asPage = new AsPage(DRAWN / 2);
  private readonly flat = map(LIT / 2, false);
  private readonly wide = map(LIT / 2, false);
  private readonly house = map(LIT, false);
  private seen: Seen; private next: Seen;
  private grid: Grid; private other: Grid;
  private readonly down = new THREE.OrthographicCamera();
  private readonly quad = new THREE.Mesh(new THREE.BufferGeometry().setAttribute('position', new THREE.Float32BufferAttribute([-1, -1, 0, 3, -1, 0, -1, 3, 0], 3)));
  private readonly flatScene = new THREE.Scene();
  private readonly flatCamera = new THREE.Camera();
  private readonly fromUnder = heights();
  private work: { part: number; middle: Spot; level: number; sorted: ReturnType<typeof sortScene> } | null = null;
  private ready = false;
  private layer = 0;
  private filled = false;
  private key = 0;
  private lookedAt = -Infinity;
  private drawnAt = -Infinity;
  private over = false;
  private frames = 0;
  private here = 0;
  private hall: Hall | null = null;
  /** The hall that takes its place as soon as it has been looked at all round; until then the old one's light stays. */
  private coming: Hall | null = null;
  /** The shell has gone, and its light goes too; and the seconds left in which a new hall's light goes over into the last one's. */
  private going = false; private changing = 0;
  /** The plan of a hall, while it is worked out. */
  private planning: { mask: ShellMask; work: ReturnType<typeof planHall> } | null = null;
  /** The shell that held no hall: not looked at again. */
  private noHall: ShellMask | null = null;
  private readonly facts = new THREE.WebGLRenderTarget(4, 1, { type: THREE.FloatType, depthBuffer: false, minFilter: THREE.NearestFilter, magFilter: THREE.NearestFilter });
  private readonly shell = new THREE.WebGLRenderTarget(2, 1, { type: THREE.FloatType, depthBuffer: false, minFilter: THREE.NearestFilter, magFilter: THREE.NearestFilter });
  /** For what stands in the hall, for an upright side of its walls, and for its floor. */
  private readonly sent = new THREE.WebGLRenderTarget(3, 1, { type: THREE.HalfFloatType, depthBuffer: false, minFilter: THREE.NearestFilter, magFilter: THREE.NearestFilter });
  private follows = 0;
  /** The light and the things all this was last worked out for in full; the frames of full work left; and the turns taken since. */
  private readonly lightThen = new Float32Array(18); private readonly lightNow = new Float32Array(18);
  private readonly thingsThen: unknown[] = []; private readonly thingsNow: unknown[] = [];
  private awakeFor = 0; private rested = 0; private turn = 0;
  /** How far a hall just found has taken over, 0 to 1. */
  private walled = 0;
  /** The grid that has the present hall's two colours; null: none has. */
  private noted: Grid | null = null;
  private readonly eye = new THREE.PerspectiveCamera(90, 1, 0.3, 600);

  constructor() {
    const seen = (): Seen => ({ place: { x: 0, z: 0, level: 0 }, colour: this.colourTarget(), ground: map(LIT, true), tops: map(LIT / 2, false, THREE.HalfFloatType, 1, THREE.RGFormat) });
    const grid = (): Grid => {
      const target = new THREE.WebGL3DRenderTarget(CELLS, CELLS, LAYERS + 1, { type: THREE.HalfFloatType, depthBuffer: false, generateMipmaps: false, minFilter: THREE.LinearFilter, magFilter: THREE.LinearFilter });
      return { target, min: new THREE.Vector3(), size: new THREE.Vector3(1, 1, 1) };
    };
    this.seen = seen(); this.next = seen(); this.grid = grid(); this.other = grid();
    this.roof.depthBuffer = true;
    this.quad.frustumCulled = false; this.flatScene.add(this.quad);
    this.down.up.set(0, 0, -1); this.down.matrixAutoUpdate = true;
  }
  private colourTarget(width = DRAWN, height = DRAWN) {
    const depthTexture = new THREE.DepthTexture(width, height, THREE.FloatType);
    const t = new THREE.WebGLRenderTarget(width, height, { type: THREE.UnsignedByteType, colorSpace: THREE.SRGBColorSpace, generateMipmaps: true, minFilter: THREE.LinearMipmapLinearFilter, magFilter: THREE.LinearFilter, depthTexture });
    // as the canvas and WorldPost's target: three draws with the programs it has, tone-mapped and encoded, in plain bytes
    t.texture.internalFormat = 'RGBA8'; (t as unknown as { isXRRenderTarget: boolean }).isXRRenderTarget = true;
    return t;
  }

  /** Are the programs of its own passes there? Asks for all of them the first time. */
  there(renderer: THREE.WebGLRenderer): boolean {
    return this.made ||= programsThere(renderer, this.passes());
  }
  /** Draws each of them once, a few in a frame, before there is anything to see: in the first frame with the light the driver would finish all of
   *  them in one go. True once that is done, and what they left in the targets that are only ever blended into is gone. Nothing of it is seen, so an
   *  error in one costs nothing: it is said, and the next follows. */
  tried(renderer: THREE.WebGLRenderer, whole: Whole): boolean {
    if (this.clean) return true;
    const all = this.passes(), was = renderer.getRenderTarget(), face = renderer.getActiveCubeFace(), level = renderer.getActiveMipmapLevel();
    try { while (this.tries < all.length) { const [using, to] = all[this.tries]; try { if (!whole(() => this.fill(renderer, using, to as THREE.WebGLRenderTarget))) return false; } catch (e) { lookWarn("a draw of the ground's light beforehand", e); } this.tries++; } this.wipe(renderer); return this.clean = true; } finally { renderer.setRenderTarget(was, face, level); }
  }
  private tries = 0; private clean = false;
  private wipe(renderer: THREE.WebGLRenderer) {
    const colour = renderer.getClearColor(new THREE.Color()), alpha = renderer.getClearAlpha(); renderer.setClearColor(0, 0);
    try { for (const t of [this.sent, this.grid.target, this.other.target]) { renderer.setRenderTarget(t as THREE.WebGLRenderTarget, 0); renderer.clear(true, false, false); } } finally { renderer.setClearColor(colour, alpha); }
  }
  private passes(): (readonly [THREE.ShaderMaterial, THREE.RenderTarget])[] {
    return [[this.smooth, this.flat], [this.closed, this.wide], [this.together, this.house], [this.strip, this.next.ground], [this.tops, this.next.tops], [this.carry, this.other.target],
      [this.shine, this.lit], [this.rays, this.grid.target], [this.asks, this.facts], [this.notes, this.grid.target], [this.sums, this.shell], [this.sends, this.sent], [this.asPage.copying, this.next.colour]];
  }
  private made = false;
  /** Once a frame, before the page draws. */
  frame(now: GroundLightNow) {
    const { renderer, seconds, shot, tuning } = now, was = renderer.getRenderTarget(), face = renderer.getActiveCubeFace(), level = renderer.getActiveMipmapLevel();
    try {
      // a still picture holds the clock: there frames count, and all is worked out at once until the page has settled, and again
      // when its light or a thing has changed: the hour can be set while it is open
      const changed = shot && this.awake(now), settling = shot && (this.frames++ < SETTLE || changed);
      if (!this.work && (shot ? settling || this.frames % SETTLE === 0 || this.movedOn(now) : seconds - this.lookedAt >= LOOK_AGAIN || this.movedOn(now))) this.plan(now);
      if (this.work) do this.step(now); while (shot && this.work);
      if (!this.ready) return;
      if (now.shell?.mask !== (this.coming ?? this.hall)?.mask) this.enter(now); else this.going = false;
      const looking = this.coming ?? this.hall;
      if (looking && looking.next < 12 && !this.work) do this.lookRound(now, looking); while (shot && looking.next < 12);
      const all = settling || !this.filled;
      if (all || shot || this.awake(now)) {
        this.relight(now);
        this.follow(now, settling);
        for (let i = 0; i < (all ? LAYERS : 2); i++) this.nextLayer(now, all || shot ? 1 : EASE);
      } else if (this.rested++ % RESTS === 0) { // one of the parts in turn
        const part = this.turn = (this.turn + 1) % (LAYERS + 2);
        if (part === 0) this.relight(now); else if (part === 1) this.follow(now, false, true); else this.nextLayer(now, EASE);
      }
      this.filled = true; this.changing = Math.max(0, this.changing - now.dt);
      if (this.going && this.walled <= 0) this.leave();
      const u = groundLight; u.uGroundLight.value = this.grid.target.texture as THREE.Data3DTexture; u.uGroundLightMin.value.copy(this.grid.min); u.uGroundLightSize.value.copy(this.grid.size);
      const around = groundAhead(now.eye, now.target, tuning.across); u.uGroundLightAround.value.set(around.x, 0, around.z, FADED * tuning.across);
      this.here = shot ? 1 : Math.min(1, this.here + now.dt / COMES_UP); u.uGroundLightOn.value = this.here; arrivalMark('ground-light');
    } finally { renderer.setRenderTarget(was, face, level); }
  }
  /** Once a frame, after the ground has its pictures: it has two sets that take turns, and each is painted anew in its turn. */
  lightFloor({ renderer, light: { sun }, tuning }: Pick<GroundLightNow, 'renderer' | 'light' | 'tuning'>) {
    const into = floorLight.uGroundBend.value, h = this.hall, lit = !!into && this.ready && !!h?.lit;
    if (lit && (into !== this.floorIn || this.sentNew)) {
      const was = renderer.getRenderTarget(), face = renderer.getActiveCubeFace(), level = renderer.getActiveMipmapLevel();
      renderer.copyTextureToTexture(this.sent.texture, into, FOR_FLOOR); renderer.setRenderTarget(was, face, level); this.floorIn = into; this.sentNew = false;
    }
    if (lit && this.outlined !== h!.mask) { this.outlined = h!.mask; const { middle } = h!.plan, sides = outline(h!.plan, h!.mask); floorLight.uFloorMiddle.value.set(middle.x, middle.z); floorLight.uFloorSides.value.forEach((v, i) => v.fromArray(sides, i * 2)); }
    // comes and goes with the walls' light; and out of a hall what is in the picture is its own again and not looked at
    floorLight.uFloorPart.value = lit ? (tuning.floor ?? 1) * byDay(sun) * this.walled : 0;
    floorLight.uFloorHue.value = tuning.floorColour ?? 1;
  }
  private floorIn: THREE.Texture | null = null; private sentNew = false; private outlined: ShellMask | null = null;
  private nextLayer(now: GroundLightNow, ease: number) { this.gather(now, this.layer, ease); this.layer = (this.layer + 1) % LAYERS; }
  /** Has the light, or what it falls on, changed in the last `AWAKE` frames? */
  private awake(now: GroundLightNow): boolean {
    const { scene, light: { sun, hemi }, lamps, far } = now;
    const n = this.lightNow, w = this.thingsNow;
    toSun.copy(sun.position).sub(sun.target.position).normalize().toArray(n, 0); some.copy(sun.color).multiplyScalar(sun.intensity).toArray(n, 3);
    some.copy(hemi.color).multiplyScalar(hemi.intensity).toArray(n, 6); some.copy(hemi.groundColor).multiplyScalar(hemi.intensity).toArray(n, 9);
    n.fill(scene.environmentIntensity, 12, 15); some.copy(lamps?.uVolumeLight.value ?? NONE).toArray(n, 15);
    w[0] = this.grid; w[1] = this.drawings; w[2] = this.hall?.mask; w[3] = this.hall?.seen; w[4] = scene.environment; w[5] = lamps?.uVolume.value; w[6] = this.rooms(now); w[7] = far?.weight;
    if (lightChanged(this.lightThen, n) || w.some((o, i) => o !== this.thingsThen[i])) { this.lightThen.set(n); w.forEach((o, i) => { this.thingsThen[i] = o; }); this.awakeFor = AWAKE; }
    if (this.awakeFor > 0) { this.awakeFor--; return true; }
    return this.goesOver;
  }
  /** Whether roofs count: somebody asks, and a closed hall, which is no room, has been worked out or will not come. */
  private rooms({ tuning, shell, noHall }: GroundLightNow): boolean { return tuning.roofs > 0 && (noHall || !!this.hall?.seen || (!!shell && shell.mask === this.noHall)); }
  /** What the lamps of a hall give a side that looks down on all of them, were their floor endless. */
  private fromLamps({ lamps, far, tuning }: GroundLightNow): THREE.Color {
    const c = farLight.setRGB(0, 0, 0), h = this.hall; if (!lamps || !far || !h || !((tuning.lampsFar ?? 0) > 0)) return c;
    return c.copy(lamps.uVolumeLight.value).multiply(farTint.set(tuning.lampsTint ?? '#ffffff')).multiplyScalar(tuning.lampsFar! * 0.75 * 2 * Math.PI * far.weight / h.plan.floor);
  }
  private get goesOver() { return this.going || this.changing > 0 || (!!this.hall?.seen && this.walled < 1); }
  /** Draw it all anew: the values changed. */
  forget() { this.leave(); this.planning = null; this.noHall = null; this.ready = this.filled = false; this.work = null; this.frames = this.here = 0; this.lookedAt = this.drawnAt = -Infinity; groundLight.uGroundLightOn.value = floorLight.uFloorPart.value = 0; }

  /** Draw the map from above anew when it is next looked at: the light goes over to it as it does when things change. */
  renew() { this.key = NaN; this.work = null; this.lookedAt = this.drawnAt = -Infinity; }
  private movedOn({ eye, target, tuning }: GroundLightNow) { const at = this.seen.place; return this.ready && groundMiddle(eye, target, tuning.across, at) !== at; }
  private plan(now: GroundLightNow) {
    const { scene, eye, target, seconds, tuning, shot } = now, was = this.ready ? this.seen.place : null, middle = groundMiddle(eye, target, tuning.across, was);
    this.lookedAt = seconds;
    const sorted = sortScene(scene), changed = sorted.key !== this.key;
    if (middle === was && !(changed && (shot || seconds - this.drawnAt >= DRAW_AGAIN))) return;
    this.key = sorted.key; this.drawnAt = seconds;
    // the ground itself near the middle, under whatever stands on it
    const heights: number[] = []; for (let i = 0; i < 64; i++) heights.push(now.groundHeight(middle.x + (i % 8 - 3.5) * 6, middle.z + ((i >> 3) - 3.5) * 6) ?? NaN);
    this.work = { part: 0, middle: { x: middle.x, z: middle.z }, level: commonLevel(heights) ?? 0, sorted };
    this.next.place = { ...this.work.middle, level: this.work.level };
  }

  private step(now: GroundLightNow) {
    const w = this.work!, { renderer, tuning, seconds } = now, whole = now.whole ?? plainly, half = tuning.across / 2;
    // a quarter at a time: first what lies on the ground, then the roofs over it. Only the first may be rough: no one but this map asks for the roofs' programs, and without them every room is open ground
    const quarter = w.part % 4, px = (w.part < 4 ? DRAWN : LIT) / 2, i = quarter % 2, j = quarter >> 1, top = w.level + tuning.cut;
    const left = -half + i * half, bottom = -half + j * half, part = [i * px, j * px, px, px] as const;
    if (w.part < 4) { this.aim(w.middle.x, w.middle.z, top, tuning.cut + DEEP, left, left + half, bottom, bottom + half); if (!(now.roughly ?? whole)(() => this.draw(now, this.next.colour, w.sorted.left, null, part, w.sorted.lights, w.sorted.hooked))) return; }
    else { this.fromUnder.uniforms.uRoof.value = top + tuning.roof; this.fromUnder.uniforms.uCut.value = top; const tall = Math.max(tuning.roof, TALL); this.aim(w.middle.x, w.middle.z, top + tall, tall, left, left + half, bottom, bottom + half); const up = seconds - this.drawnAt > ROOFS_AT_MOST; if (!whole(() => this.draw(now, this.roof, [...w.sorted.left, ...w.sorted.clear], this.fromUnder, part, [], w.sorted.hooked), false, up) && !up) return; }
    if (++w.part < 8) return;
    this.understand(renderer, tuning);
    this.work = null; this.drawings++; this.ready = true; if (!now.roughly) arrivalMark('ground-light-whole');
    [this.seen, this.next] = [this.next, this.seen];
    this.move(renderer, tuning);
  }
  /** A camera `y` metres up looks straight down; right is +x, up in the picture is -z. */
  private aim(x: number, z: number, y: number, far: number, left: number, right: number, bottom: number, top: number) {
    const c = this.down; c.position.set(x, y, z); c.lookAt(x, y - 1, z);
    c.left = left; c.right = right; c.bottom = bottom; c.top = top; c.near = 0; c.far = far;
    c.updateProjectionMatrix(); c.updateMatrixWorld(true);
  }

  /** The page's scene from above, with its own programs under one even white light, or with `over` for its heights. As
   *  InsideMirror does it: no hook of the page runs, its shadow maps stay, and everything set here is put back. */
  private draw({ renderer, scene, lamps }: GroundLightNow, to: THREE.WebGLRenderTarget, left: readonly THREE.Object3D[], over: THREE.Material | null, part: readonly [number, number, number, number] | null, lights: readonly THREE.Light[], hooked: readonly THREE.Object3D[], by: THREE.Camera = this.down) {
    const { shadowMap } = renderer, { autoUpdate, needsUpdate } = shadowMap, { background, matrixWorldAutoUpdate, onBeforeRender, onAfterRender, overrideMaterial, environmentIntensity } = scene, exposure = renderer.toneMappingExposure, { autoClear } = renderer;
    const fog = scene.fog as THREE.FogExp2 & THREE.Fog | null, density = fog?.density, far = fog?.far, grade = GRADE_A.x, clear = renderer.getClearColor(new THREE.Color()), alpha = renderer.getClearAlpha();
    const masks = left.map((o) => o.layers.mask), hooks = hooked.map((o) => Object.getOwnPropertyDescriptor(o, 'onBeforeRender'));
    const powers = lights.map((l) => l.intensity), sky = lights.find((l) => (l as THREE.HemisphereLight).isHemisphereLight) as THREE.HemisphereLight | undefined, colours = sky && [sky.color.clone(), sky.groundColor.clone()];
    const pools = (THREE.ShaderLib.standard.uniforms as Record<string, THREE.IUniform>).uEdenNight?.value as { x: number } | undefined, pool = pools?.x ?? 0, lamp = lamps?.uVolumeLight.value.clone(), on = groundLight.uGroundLightOn.value;
    const depth = renderer.state.buffers.depth;
    try {
      for (const o of left) o.layers.mask = 0;
      for (const o of hooked) o.onBeforeRender = NO_HOOK;
      scene.onBeforeRender = scene.onAfterRender = NO_HOOK; scene.matrixWorldAutoUpdate = false; scene.background = null; scene.overrideMaterial = over;
      GRADE_A.x = 0; if (fog) { if (density !== undefined) fog.density = 0; if (far !== undefined) fog.far = 1e9; }
      // an even white light of pi all round shows every surface in its own colour
      for (const l of lights) l.intensity = 0;
      if (sky) { sky.color.setRGB(1, 1, 1); sky.groundColor.setRGB(1, 1, 1); sky.intensity = Math.PI; }
      scene.environmentIntensity = 0; if (pools) pools.x = 0; lamps?.uVolumeLight.value.setRGB(0, 0, 0); groundLight.uGroundLightOn.value = 0;
      shadowMap.autoUpdate = shadowMap.needsUpdate = false;
      renderer.toneMappingExposure = DIMMED; renderer.autoClear = true; renderer.setClearColor(0, 0); if (over) depth.setClear(0);
      to.viewport.set(...(part ?? [0, 0, to.width, to.height])); to.scissor.copy(to.viewport); to.scissorTest = part !== null;
      if (over) { renderer.setRenderTarget(to); renderer.render(scene, by); }
      else { renderer.setRenderTarget(this.asPage.target(renderer, scene, to.viewport.z, to.viewport.w)); renderer.render(scene, by); this.asPage.copy(renderer, to); }
    } finally {
      left.forEach((o, i) => { o.layers.mask = masks[i]; });
      hooked.forEach((o, i) => { const had = hooks[i]; if (had) Object.defineProperty(o, 'onBeforeRender', had); else delete (o as Partial<THREE.Object3D>).onBeforeRender; });
      Object.assign(scene, { onBeforeRender, onAfterRender, matrixWorldAutoUpdate, background, overrideMaterial, environmentIntensity });
      GRADE_A.x = grade; if (fog) { if (density !== undefined) fog.density = density; if (far !== undefined) fog.far = far; }
      lights.forEach((l, i) => { l.intensity = powers[i]; }); if (sky) { sky.color.copy(colours![0]); sky.groundColor.copy(colours![1]); }
      if (pools) pools.x = pool; if (lamp) lamps!.uVolumeLight.value.copy(lamp); groundLight.uGroundLightOn.value = on;
      shadowMap.autoUpdate = autoUpdate; shadowMap.needsUpdate = needsUpdate; depth.setClear(1);
      renderer.toneMappingExposure = exposure; renderer.autoClear = autoClear; renderer.setClearColor(clear, alpha);
    }
  }
  private fill(renderer: THREE.WebGLRenderer, using: THREE.ShaderMaterial, to: THREE.WebGLRenderTarget | THREE.WebGL3DRenderTarget, layer = 0) {
    this.quad.material = using; renderer.setRenderTarget(to as THREE.WebGLRenderTarget, layer); renderer.render(this.flatScene, this.flatCamera);
  }

  /** That much of the way towards the new value. */
  private blend(renderer: THREE.WebGLRenderer, using: THREE.ShaderMaterial, to: THREE.WebGLRenderTarget | THREE.WebGL3DRenderTarget, share: number, layer = 0) {
    using.blendAlpha = share; const { autoClear } = renderer; renderer.autoClear = false;
    try { this.fill(renderer, using, to, layer); } finally { renderer.autoClear = autoClear; }
  }

  // A roof is wide and closed, and flat (its ridge aside) or level: leaves are neither, and a broad rib is round.
  private readonly smooth = screen({ uRoof: { value: null }, uStep: { value: 0 } }, /* glsl */`
    uniform sampler2D uRoof; uniform float uStep;
    vec4 high( vec2 by ) { return texture2D( uRoof, vAt + by * uStep ); }
    // how far three points in a row are off a straight line; at the roof's own edge there are no three
    // (x: the lowest, y: the highest)
    vec2 bend( vec4 c, vec2 way ) { vec4 a = high( way ), b = high( - way ); return a.g * b.g > 0.5 ? abs( a.rb + b.rb - 2.0 * c.rb ) : vec2( 0.0 ); }
    void main() {
      vec4 c = high( vec2( 0.0 ) ); vec2 most = max( bend( c, vec2( 1.0, 0.0 ) ), bend( c, vec2( 0.0, 1.0 ) ) );
      gl_FragColor = vec4( c.g > 0.5 && most.x < 0.1 ? 1.0 : 0.0, c.g, c.r, c.g > 0.5 && most.y < 0.25 ? 1.0 : 0.0 );
    }`);
  private readonly closed = screen({ uFlat: { value: null }, uReach: { value: 0 } }, /* glsl */`
    uniform sampler2D uFlat; uniform float uReach;
    // nothing open in a square of that many metres, and either smooth or, as a ceiling with lamps, beams and a stair is,
    // for the most part at one height
    void main() {
      vec4 all[ 49 ]; float covered = 0.0, smoothly = 0.0, level = 0.0;
      for ( int i = 0; i < 49; i ++ ) { all[ i ] = texture2D( uFlat, vAt + vec2( i % 7 - 3, i / 7 - 3 ) * uReach / 3.0 ); smoothly += all[ i ].r; covered += all[ i ].g; }
      for ( int j = 0; j < 5; j ++ ) {
        float high = all[ 8 + j * 8 ].b, same = 0.0;
        for ( int i = 0; i < 49; i ++ ) if ( all[ i ].g > 0.5 && abs( all[ i ].b - high ) < 0.06 ) same ++;
        level = max( level, same );
      }
      gl_FragColor = vec4( covered > 41.0 && ( smoothly > 34.0 || level > 23.0 ) ? 1.0 : 0.0, all[ 24 ].g, all[ 24 ].b, 1.0 );
    }`);
  /** r height of the ground, g 1 under a roof and three steps round it (six where something covers it), b height of what covers it, a 1 where anything does. Up in the maps is +z from here on. */
  private readonly together = screen({ uDepth: { value: null }, uWide: { value: null }, uRoof: { value: null }, uReach: { value: 0 }, uTop: { value: 0 }, uFar: { value: 0 }, uLevel: { value: 0 }, uHighest: { value: 0 } }, /* glsl */`
    uniform sampler2D uDepth, uWide, uRoof; uniform float uReach, uTop, uFar, uLevel, uHighest;
    void main() {
      vec2 at = vec2( vAt.x, 1.0 - vAt.y ); float d = texture2D( uDepth, at ).x, roof = 0.0, low = uTop + 100.0; vec2 over = texture2D( uRoof, at ).rg;
      if ( over.g > 0.5 ) for ( int j = -4; j <= 4; j ++ ) for ( int i = -4; i <= 4; i ++ ) // a cluttered ceiling beside a clear one is of the same house
        if ( texture2D( uWide, at + vec2( i, j ) * uReach / 2.0 ).r > 0.5 ) roof = 1.0;
      gl_FragColor = vec4( d < 1.0 ? uTop - d * uFar : uLevel, roof, over.g > 0.5 ? uHighest - over.r : low, over.g );
    }`);
  /** The strip along the outside of a house's walls belongs to it, whichever part of its ceiling was found first. */
  private readonly strip = screen({ uHouse: { value: null }, uReach: { value: 0 } }, /* glsl */`
    uniform sampler2D uHouse; uniform float uReach;
    void main() {
      vec4 c = texture2D( uHouse, vAt );
      if ( c.a < 0.5 ) for ( int j = -4; j <= 4; j ++ ) for ( int i = -4; i <= 4; i ++ ) {
        vec4 w = texture2D( uHouse, vAt + vec2( i, j ) * uReach / 4.0 );
        if ( w.a > 0.99 && w.g > 0.99 ) { c.g = 1.0; c.b = min( c.b, w.b ); }
      }
      gl_FragColor = c;
    }`);
  /** r: the top of what covers a place, by itself and not by a chimney or a rim; along the outside of the walls the lowest of theirs. No top is
   *  known (`uCut`, less than any roof's), and the lowest ceiling counts alone, where it is ragged, for there a tree stands over the house;
   *  over what sticks out of a house, an awning, a balcony or an outer stair: no wide roof of about that height is near; and between two
   *  houses up to some 2.5 m apart and a metre into them, or a wall there, which asks 2 m in front of itself, is in the other's rooms.
   *  g: 1 where no top is known and nothing of a house is there either (its wide ceilings end 1 m before its walls), nor such a gap.
   *  Every read names its level: without one, Direct3D has to write these loops out, some 2300 reads, while the page opens. */
  private readonly tops = screen({ uFlat: { value: null }, uWide: { value: null }, uRoof: { value: null }, uStep: { value: 0 }, uTexel: { value: 0 }, uCut: { value: 0 } }, /* glsl */`
    uniform sampler2D uFlat, uWide, uRoof; uniform float uStep, uTexel, uCut;
    float topAt( vec2 at ) {
      vec4 c = textureLod( uRoof, at, 0.0 ); if ( c.g < 0.5 ) return - 1.0;
      float there = 0.0, evenly = 0.0, house = 0.0, top = c.b;
      for ( int j = -2; j <= 2; j ++ ) for ( int i = -2; i <= 2; i ++ ) {
        vec2 by = at + vec2( i, j ) * 1.25 * uStep; vec4 f = textureLod( uFlat, by, 0.0 ); if ( f.g < 0.5 ) continue;
        there ++; evenly += f.a; if ( textureLod( uWide, by, 0.0 ).r > 0.5 && abs( textureLod( uRoof, by, 0.0 ).b - c.b ) < 1.5 ) house = 1.0;
      }
      if ( evenly < 0.55 * there || house < 0.5 ) return 0.0;
      for ( int j = -1; j <= 1; j ++ ) for ( int i = -1; i <= 1; i ++ ) { vec4 n = textureLod( uRoof, at + vec2( i, j ) * uTexel, 0.0 ); if ( n.g > 0.5 ) top = min( top, n.b ); }
      return top;
    }
    bool between( vec2 at, vec2 way ) {
      float one = 0.0, other = 0.0;
      for ( int k = 1; k <= 4; k ++ ) { vec2 by = way * float( k ) * 0.5 * uStep; one = max( one, textureLod( uRoof, at + by, 0.0 ).g ); other = max( other, textureLod( uRoof, at - by, 0.0 ).g ); }
      return min( one, other ) > 0.5;
    }
    // open, and a house within 2 m on two sides facing each other; on all four it is a hole in one roof, over a stair
    bool gap( vec2 at ) { return textureLod( uRoof, at, 0.0 ).g < 0.5 && between( at, vec2( 1.0, 0.0 ) ) != between( at, vec2( 0.0, 1.0 ) ); }
    void main() {
      vec2 at = vec2( vAt.x, 1.0 - vAt.y ); float top = topAt( at ), house = 0.0;
      for ( int i = 0; i < 5; i ++ ) if ( gap( at + uStep * vec2( i == 1 ? 1.0 : i == 2 ? - 1.0 : 0.0, i == 3 ? 1.0 : i == 4 ? - 1.0 : 0.0 ) ) ) { top = 0.0; house = 1.0; }
      if ( top < 0.0 ) { float least = 1e3; for ( int j = -2; j <= 2; j ++ ) for ( int i = -2; i <= 2; i ++ ) { float n = topAt( at + vec2( i, j ) * 1.25 * uStep ); if ( n >= 0.0 ) least = min( least, n ); } top = least < 1e3 ? least : 0.0; }
      for ( int j = -1; j <= 1; j ++ ) for ( int i = -1; i <= 1; i ++ ) house = max( house, textureLod( uWide, at + vec2( i, j ) * 1.25 * uStep, 0.0 ).r );
      gl_FragColor = vec4( uCut + top, top > 0.0 || house > 0.5 ? 0.0 : 1.0, 0.0, 1.0 );
    }`);
  private understand(renderer: THREE.WebGLRenderer, { across, cut, roof }: GroundLightTuning) {
    const { level } = this.next.place;
    this.smooth.uniforms.uRoof.value = this.roof.texture; this.smooth.uniforms.uStep.value = 1 / across; this.fill(renderer, this.smooth, this.flat);
    this.closed.uniforms.uFlat.value = this.flat.texture; this.closed.uniforms.uReach.value = 1.5 / across; this.fill(renderer, this.closed, this.wide);
    const u = this.together.uniforms; u.uDepth.value = this.next.colour.depthTexture; u.uWide.value = this.wide.texture; u.uRoof.value = this.roof.texture;
    u.uReach.value = 2.5 / across; u.uTop.value = level + cut; u.uFar.value = cut + DEEP; u.uLevel.value = level; u.uHighest.value = level + cut + roof; this.fill(renderer, this.together, this.house);
    this.strip.uniforms.uHouse.value = this.house.texture; this.strip.uniforms.uReach.value = 2.5 / across; this.fill(renderer, this.strip, this.next.ground);
    const t = this.tops.uniforms; t.uFlat.value = this.flat.texture; t.uWide.value = this.wide.texture; t.uRoof.value = this.roof.texture; t.uStep.value = 1 / across; t.uTexel.value = 1 / LIT; t.uCut.value = level + cut; this.fill(renderer, this.tops, this.next.tops);
  }

  /** The shell of the hall has come, gone or changed. */
  private enter({ shell, tuning, shot }: GroundLightNow) {
    if (!shell || shell.mask === this.noHall || !(tuning.walls > 0)) {
      this.planning = null; this.drop(this.coming); this.coming = null;
      if (this.hall?.seen && tuning.walls > 0 && !shot) this.going = true; else this.leave();
      return;
    }
    this.going = false;
    if (this.planning?.mask !== shell.mask) { this.planning = { mask: shell.mask, work: planHall(shell.mask) }; }
    const until = performance.now() + PLAN_MS; let r = this.planning.work.next(); while (!r.done && (shot || performance.now() < until)) r = this.planning.work.next();
    if (!r.done) return;
    const plan = r.value; this.planning = null; if (!plan) { this.noHall = shell.mask; return; }
    const map = new THREE.DataTexture(Uint16Array.from(plan.data, THREE.DataUtils.toHalfFloat), plan.nx, plan.nz, THREE.RGFormat, THREE.HalfFloatType); map.minFilter = map.magFilter = THREE.LinearFilter; map.needsUpdate = true;
    const deep = new THREE.Data3DTexture(plan.deep, plan.nx, plan.ny, plan.nz); deep.format = THREE.RedFormat; deep.unpackAlignment = 1; deep.minFilter = deep.magFilter = THREE.LinearFilter; deep.needsUpdate = true;
    this.eye.position.copy(plan.middle);
    const hall: Hall = { mask: shell.mask, plan, map, deep, views: this.colourTarget(SEEN * 6, SEEN * 2), next: 0, seen: false, thick: null, lit: false };
    if (this.hall?.seen) { this.drop(this.coming); this.coming = hall; } else { this.leave(); this.hall = hall; }
    this.frames = 0;   // a still picture settles anew
  }
  private drop(hall: Hall | null) { hall?.map.dispose(); hall?.deep.dispose(); hall?.views.depthTexture?.dispose(); hall?.views.dispose(); }
  private leave() { this.drop(this.hall); this.drop(this.coming); if (this.hall) this.noted = null; this.hall = this.coming = null; this.walled = this.changing = 0; this.going = false; }
  /** One of the twelve pictures of the shell from the middle of the hall: its frame six times, then its panes. */
  private lookRound(now: GroundLightNow, h: Hall) {
    const n = h.next % 6, panes = h.next >= 6, { scene, shell, renderer } = now, { lights, hooked } = sortScene(scene), left: THREE.Object3D[] = [], glass: THREE.Mesh[] = [];
    scene.traverseVisible((o) => {
      const m = o as Drawn; if (!m.isMesh && !m.isPoints && !m.isLine && !m.isSprite) return;
      const { transparent, transmission = 0 } = (Array.isArray(m.material) ? m.material[0] : m.material) as THREE.MeshPhysicalMaterial;
      if (!m.isMesh || !shell!.is(m) || transmission > 0 || transparent !== panes) left.push(m); else if (panes) glass.push(m as THREE.Mesh);
    });
    this.eye.up.set(...upFor(n)); this.eye.lookAt(new THREE.Vector3(...LOOKS[n]).add(this.eye.position)); this.eye.updateMatrixWorld(true);
    if (!(now.whole ?? plainly)(() => this.draw(now, h.views, left, null, [n * SEEN, panes ? SEEN : 0, SEEN, SEEN], lights, hooked, this.eye))) return;
    if (++h.next < 12) return;
    h.thick = thickPanes(glass, now.glass ?? {}); h.seen = true; arrivalMark('ground-light-walls');
    const u = this.sums.uniforms; u.uSeen.value = h.views.texture; u.uNeutral.value = this.tone.curve === 'neutral' ? 1 : 0; u.uVeil.value = this.tone.veil; this.fill(renderer, this.sums, this.shell); this.frames = 0;
    if (h !== this.coming) return;
    h.lit = this.hall!.lit; this.drop(this.hall); this.hall = h; this.coming = null; this.changing = GOES_OVER; // what the last one sent is still there, and changes from that
  }
  /** What the hall's light is made of just now, that light, and what the materials read of it. */
  private follow(now: GroundLightNow, settling: boolean, due = false) {
    const { renderer, light, tuning, shot, dt } = now, h = this.hall, over = !shot && this.goesOver;
    if (!(shot ? settling : due || over || this.follows++ % FOLLOW_AGAIN === 0) && this.noted === this.grid) return;
    const u = this.asks.uniforms, s = this.shine.uniforms, n = this.notes.uniforms; [u.uOpen.value, u.uUnder.value] = this.lit.textures; u.uMin.value.copy(s.uMin.value as THREE.Vector2); u.uAcross.value = tuning.across;
    for (const k of ['uSky', 'uSkyLod', 'uSkyPower', 'uVolume', 'uHall', 'uHallMin', 'uHallSize', 'uHallFoot']) u[k].value = s[k].value;
    u.uVolumeMin.value.copy(s.uVolumeMin.value); u.uVolumeSize.value.copy(s.uVolumeSize.value); u.uVolumeLight.value.copy(s.uVolumeLight.value);
    this.fill(renderer, this.asks, this.facts);
    const plain = (n.uPlainSky.value as THREE.Color).copy(light.hemi.color).multiplyScalar(light.hemi.intensity); n.uFacts.value = this.facts.texture; n.uSent.value = this.sent.texture; n.uWalls.value = this.walled = !h?.seen ? 0 : shot ? 1 : Math.min(1, Math.max(0, this.walled + (this.going ? -dt : dt) / WALLS_UP));
    if (h?.seen) {
      const v = this.sends.uniforms, { sun } = light; v.uFacts.value = this.facts.texture; v.uShell.value = this.shell.texture; v.uHow.value.set(tuning.walls, floorSeen(h.plan), h.thick ? 1 : 0); v.uSky.value.copy(plain);
      if (h.thick) { v.uThrough.value.copy(h.thick.through); v.uGlow.value.copy(h.thick.glow); }
      v.uTint.value = tuning.wallsTint ?? 1; toneOf(tuning, light.sun, v.uTone.value); v.uFar.value.copy(this.fromLamps(now)).multiplyScalar(wideAt(h.plan, h.plan.high / 2) * leftAt(h.plan.high / 2, tuning.lampsHigh ?? Infinity));
      const up = toSun.copy(sun.position).sub(sun.target.position).normalize().y; v.uSun.value.copy(sun.color).multiplyScalar(sun.intensity * onDome(up)); v.uInside.value.copy(sun.color).multiplyScalar(up > 0 ? sun.intensity * onWalls(up) : 0); v.uFloorSun.value.copy(sun.color).multiplyScalar(sun.intensity * Math.max(0, up));
      v.uTimes.value.set(tuning.wallsDay ?? 1, tuning.floorDay ?? tuning.wallsDay ?? 1);
      this.blend(renderer, this.sends, this.sent, !h.lit || shot ? 1 : over ? 1 - Math.exp(-4 * dt / GOES_OVER) : FOLLOWS); h.lit = this.sentNew = true;
    }
    n.uLow.value = (tuning.floor ?? 1) * byDay(light.sun);
    this.fill(renderer, this.notes, this.grid.target, LAYERS); this.noted = this.grid;
  }
  private readonly sums = screen({ uSeen: { value: null }, uVeil: { value: 0 }, uNeutral: { value: 0 } }, /* glsl */`
    uniform sampler2D uSeen; ${OWN}
    ${SUM_SHELL_GLSL}
    void main() { vec4 frame, pane; sumShell( uSeen, frame, pane ); gl_FragColor = gl_FragCoord.x < 1.0 ? frame : pane; }`);
  /** The light of the hall, from its shell and what is there: the plain `uSky` and the `uSun` on the panes the page knows by
   *  itself. Its second pixel is for an upright side of the shell itself, its third for the floor: under thick panes as much light, in the colour that comes to a wall.
   *  With the middle's a wall beside a door was black-green at noon, for it had the light of deep green panes it does not see. */
  private readonly sends = eased(screen({ uFacts: { value: null }, uShell: { value: null }, uHow: { value: new THREE.Vector3() }, uSky: { value: new THREE.Color() }, uSun: { value: new THREE.Color() }, uThrough: { value: new THREE.Color() }, uGlow: { value: new THREE.Color() }, uFar: { value: new THREE.Color() }, uTint: { value: 1 }, uTone: { value: new THREE.Vector4() }, uInside: { value: new THREE.Color() }, uFloorSun: { value: new THREE.Color() }, uTimes: { value: new THREE.Vector2(1, 1) } }, /* glsl */`
    uniform sampler2D uFacts, uShell; uniform vec3 uHow, uSky, uSun, uThrough, uGlow, uFar, uInside, uFloorSun; uniform vec2 uTimes; uniform float uTint; uniform vec4 uTone; ${HALL_GLSL}${WALL_GLSL}
    vec3 fact( int i ) { return texelFetch( uFacts, ivec2( i, 0 ), 0 ).rgb; }
    void main() {
      vec4 frame = texelFetch( uShell, ivec2( 0 ), 0 ); vec3 pane = texelFetch( uShell, ivec2( 1, 0 ), 0 ).rgb, glow = vec3( 0.0 );
      if ( uHow.z > 0.0 ) { pane = uThrough * ( 1.0 - frame.a ); glow = uGlow * ( 1.0 - frame.a ); }
      // who stands in a room of tinted glass takes its light for nearly white after a minute; a picture has to do that for him
      pane = mix( vec3( dot( pane, vec3( 0.2126, 0.7152, 0.0722 ) ) ), pane, uTint ); glow = mix( vec3( dot( glow, vec3( 0.2126, 0.7152, 0.0722 ) ) ), glow, uTint );
      vec3 sky = fact( 1 ) + uSky, ground = fact( 0 ), lamps = fact( 3 ) + uFar + pane * uInside, behind = ( pane + glow ) * sky + glow * uSun, c;
      // by day wallsDay or floorDay times as much, by how much of the light on the floor is the sun's: less with a low sun, so shade stays shade
      const vec3 seen = vec3( 0.2126, 0.7152, 0.0722 ); float times = 1.0 + ( ( gl_FragCoord.x < 2.0 ? uTimes.x : uTimes.y ) - 1.0 ) * sunShare( dot( uFloorSun, seen ), dot( sky, seen ) );
      for ( int i = 0; i < 3; i ++ ) c[ i ] = uHow.x * times * hallLit( frame[ i ], frame.a, behind[ i ], ground[ i ], lamps[ i ], uHow.y );
      if ( uHow.z > 0.0 && gl_FragCoord.x > 1.0 && gl_FragCoord.x < 2.0 ) {
        vec3 wall, luma = vec3( 0.2126, 0.7152, 0.0722 ); for ( int i = 0; i < 3; i ++ ) wall[ i ] = wallLit( frame[ i ], frame.a, behind[ i ], ground[ i ], lamps[ i ], uHow.y );
        c = wall * dot( c, luma ) / max( dot( wall, luma ), 1e-5 );
        c = mix( c, uTone.rgb * dot( c, luma ), uTone.a );
      }
      gl_FragColor = vec4( c, 1.0 );
    }`));
  /** The grid's last layer: see `groundLight`. */
  private readonly notes = screen({ uFacts: { value: null }, uSent: { value: null }, uPlainSky: { value: new THREE.Color() }, uWalls: { value: 0 }, uLow: { value: 0 } }, /* glsl */`
    uniform sampler2D uFacts, uSent; uniform vec3 uPlainSky; uniform float uWalls, uLow;
    void main() {
      ivec2 at = ivec2( gl_FragCoord.xy ); vec3 c = vec3( 0.0 );
      if ( at.y == 0 && at.x == 0 ) c = texelFetch( uFacts, ivec2( 2, 0 ), 0 ).rgb;
      if ( at.y < 2 && ( at.x == 1 || at.x == 2 ) && uWalls > 0.0 ) c = ( texelFetch( uSent, ivec2( at.x - 1, 0 ), 0 ).rgb - texelFetch( uFacts, ivec2( 1, 0 ), 0 ).rgb - uPlainSky ) * uWalls;
      if ( at.y == 1 && ( at.x == 1 || at.x == 2 ) ) c += ( texelFetch( uSent, ivec2( 2, 0 ), 0 ).rgb - texelFetch( uSent, ivec2( 0 ), 0 ).rgb ) * uWalls * uLow;
      gl_FragColor = vec4( c, 0.0 );
    }`);
  private readonly asks = screen({
    uOpen: { value: null }, uUnder: { value: null }, uMin: { value: new THREE.Vector2() }, uAcross: { value: 1 }, uSky: { value: null }, uSkyLod: { value: 0 }, uSkyPower: { value: 0 },
    uVolume: { value: null }, uVolumeMin: { value: new THREE.Vector3() }, uVolumeSize: { value: new THREE.Vector3(1, 1, 1) }, uVolumeLight: { value: new THREE.Color(0, 0, 0) },
    uHall: { value: null }, uHallMin: { value: new THREE.Vector2() }, uHallSize: { value: new THREE.Vector2() }, uHallFoot: { value: 0 },
  }, /* glsl */`
    uniform sampler2D uOpen, uUnder, uHall; uniform vec2 uMin, uHallMin, uHallSize; uniform float uAcross, uSkyLod, uSkyPower, uHallFoot; uniform samplerCube uSky;
    uniform highp sampler3D uVolume; uniform vec3 uVolumeMin, uVolumeSize, uVolumeLight;
    void main() {
      int what = int( vAt.x * 4.0 );
      if ( what == 1 || what == 2 ) { gl_FragColor = vec4( uSkyPower > 0.0 ? textureLod( uSky, vec3( 0.0, what == 1 ? 1.0 : - 1.0, 0.0 ), uSkyLod ).rgb * uSkyPower : vec3( 0.0 ), 1.0 ); return; }
      vec4 sum = vec4( 0.0 );
      if ( uHallSize.x > 0.0 ) for ( int i = 0; i < 256; i ++ ) {
        vec2 p = ( vec2( i % 16, i / 16 ) + 0.5 ) / 16.0; vec2 h = textureLod( uHall, p, 0.0 ).rg; if ( h.r < 0.5 ) continue;
        vec2 world = uHallMin + p * uHallSize;
        if ( what == 0 ) { vec2 at = ( world - uMin ) / uAcross; if ( all( equal( at, clamp( at, 0.0, 1.0 ) ) ) ) sum += textureLod( uOpen, at, 3.0 ) + textureLod( uUnder, at, 3.0 ); }
        else if ( uVolumeLight.r > 0.0 ) { vec3 at = ( vec3( world.x, uHallFoot + 0.6 * h.g, world.y ) - uVolumeMin ) / uVolumeSize; if ( all( equal( at, clamp( at, 0.0, 1.0 ) ) ) ) sum += vec4( 0.25 * textureLod( uVolume, at, 0.0 ).w * uVolumeLight, 1.0 ); }
      }
      gl_FragColor = vec4( sum.rgb / max( sum.a, 1e-3 ), sum.a );
    }`);

  /** A new place: what the grid knew stays where it was in the world. */
  private readonly carry = screen({ uGroundLight: { value: null }, uFromMin: { value: new THREE.Vector3() }, uFromSize: { value: new THREE.Vector3() }, uMin: { value: new THREE.Vector3() }, uSize: { value: new THREE.Vector3() }, uHigh: { value: 0 } }, /* glsl */`
    uniform highp sampler3D uGroundLight; uniform vec3 uFromMin, uFromSize, uMin, uSize; uniform float uHigh;
    ${IN_GRID}
    void main() {
      vec3 at = inGroundLight( vec3( uMin.x + vAt.x * uSize.x, uHigh, uMin.z + vAt.y * uSize.z ), uFromMin, uFromSize );
      gl_FragColor = all( equal( at.xy, clamp( at.xy, 0.0, 1.0 ) ) ) ? textureLod( uGroundLight, at, 0.0 ) : vec4( 0.0 );
    }`);
  private move(renderer: THREE.WebGLRenderer, { across, high }: GroundLightTuning) {
    const { x, z, level } = this.seen.place, to = this.other, from = this.grid;
    to.min.set(x - across / 2, level - UNDER, z - across / 2); to.size.set(across, high, across);
    // the first time there is nothing to take over yet: done all the same, or its program is made while somebody walks
    if (!this.filled) renderer.initRenderTarget(from.target);
    const u = this.carry.uniforms; u.uGroundLight.value = from.target.texture; u.uFromMin.value.copy(from.min); u.uFromSize.value.copy(from.size); u.uMin.value.copy(to.min); u.uSize.value.copy(to.size);
    for (let i = 0; i < LAYERS; i++) { u.uHigh.value = to.min.y + layerHeight(i, high); this.fill(renderer, this.carry, to.target, i); }
    this.grid = to; this.other = from;
  }

  private readonly shine = Object.assign(screen({
    uColour: { value: null }, uGround: { value: null }, uMin: { value: new THREE.Vector2() }, uAcross: { value: 1 }, uVeil: { value: 0 }, uNeutral: { value: 0 },
    uSun: { value: new THREE.Color() }, tMoving: { value: null }, tStill: { value: null }, uMoving: { value: new THREE.Matrix4() }, uStill: { value: new THREE.Matrix4() },
    uSky: { value: null }, uSkyLod: { value: 0 }, uSkyPower: { value: 0 }, uPlainSky: { value: new THREE.Color() },
    uVolume: { value: null }, uVolumeMin: { value: new THREE.Vector3() }, uVolumeSize: { value: new THREE.Vector3(1, 1, 1) }, uVolumeLight: { value: new THREE.Color(0, 0, 0) }, ...inHall(),
  }, /* glsl */`
    layout( location = 0 ) out vec4 inTheOpen; layout( location = 1 ) out vec4 underRoof;
    uniform sampler2D uColour, uGround; uniform vec2 uMin; uniform float uAcross, uSkyLod, uSkyPower;
    uniform vec3 uSun, uPlainSky, uVolumeMin, uVolumeSize, uVolumeLight; uniform mat4 uMoving, uStill;
    uniform highp sampler2DShadow tMoving, tStill; uniform samplerCube uSky; uniform highp sampler3D uVolume;
    ${OWN}
    ${IN_HALL}
    void main() {
      vec4 c = textureLod( uColour, vec2( vAt.x, 1.0 - vAt.y ), 1.0 ), g = textureLod( uGround, vAt, 0.0 );
      vec3 own = ownColour( c );
      vec2 side = min( vAt, 1.0 - vAt ); float known = smoothstep( 0.0, 0.08, min( side.x, side.y ) ) * step( 0.5, c.a );
      vec3 world = vec3( uMin.x + vAt.x * uAcross, g.r + 0.06, uMin.y + vAt.y * uAcross );
      // the sky: all of it in the open, some between leaves and ribs, a third in a room, where the page draws it in full
      float covered = textureLod( uGround, vAt, 3.0 ).a;
      vec3 above = uPlainSky + ( uSkyPower > 0.0 ? textureLod( uSky, vec3( 0.0, 1.0, 0.0 ), uSkyLod ).rgb * uSkyPower : vec3( 0.0 ) );
      vec3 light = mix( above, hallLight(), hallAt( world.xz ).r ) * mix( 1.0 - 0.6 * covered, 0.35, g.g );
      if ( uSun.r > 0.0 ) {
        // both maps: which of them holds a thing is the page's own affair, and one of them can be empty
        vec3 a = ( uMoving * vec4( world, 1.0 ) ).xyz, b = ( uStill * vec4( world, 1.0 ) ).xyz, e = smoothstep( vec3( 0.0 ), vec3( 0.06, 0.06, 0.001 ), min( a, 1.0 - a ) );
        known *= e.x * e.y * e.z;
        if ( known > 0.0 ) light += uSun * min( texture( tMoving, a ), texture( tStill, b ) );
      }
      if ( uVolumeLight.r > 0.0 ) {
        vec3 at = ( world + vec3( 0.0, 0.5, 0.0 ) - uVolumeMin ) / uVolumeSize;
        if ( all( equal( at, clamp( at, 0.0, 1.0 ) ) ) ) { vec4 v = textureLod( uVolume, at, 0.0 ); light += max( 0.0, 0.25 * v.w + 0.5 * v.y ) * uVolumeLight; }
      }
      // kept apart from here on, or the wide rays would mix a lawn into the room beside it
      vec4 sent = vec4( own * light, 1.0 ) * known; float roof = step( 0.5, g.g );
      inTheOpen = sent * ( 1.0 - roof ); underRoof = sent * roof * step( 0.9, textureLod( uGround, vAt, 1.0 ).a ); // not the strip under the eaves
    }`), { glslVersion: THREE.GLSL3 });
  /** The tone curve the materials wear, to be undone (groups/tone.ts). */
  tone = { curve: 'page', veil: 0 };
  private relight({ renderer, scene, light, lamps, tuning }: GroundLightNow) {
    const u = this.shine.uniforms, { x, z } = this.seen.place, { sun, baked, hemi } = light, moving = sun.shadow.map?.depthTexture ?? null, kept = stillMap(baked), still = kept?.map?.depthTexture ?? null;
    u.uColour.value = this.seen.colour.texture; u.uGround.value = this.seen.ground.texture; u.uMin.value.set(x - tuning.across / 2, z - tuning.across / 2); u.uAcross.value = tuning.across;
    u.uNeutral.value = this.tone.curve === 'neutral' ? 1 : 0; u.uVeil.value = this.tone.veil;
    const up = toSun.copy(sun.position).sub(sun.target.position).normalize().y;
    (u.uSun.value as THREE.Color).copy(sun.color).multiplyScalar(moving && sun.intensity > 0.01 ? sun.intensity * Math.max(0, up) : 0);
    u.tMoving.value = moving; u.tStill.value = still ?? moving; u.uMoving.value = sun.shadow.matrix; u.uStill.value = still ? kept!.matrix : sun.shadow.matrix;
    const map = scene.environment as (THREE.CubeTexture & { isPMREMTexture?: boolean }) | null, sky = map?.isPMREMTexture ? map : null;
    u.uSky.value = sky; u.uSkyLod.value = sky ? sky.mipmaps.length - 1 : 0; u.uSkyPower.value = sky ? Math.PI * scene.environmentIntensity : 0;
    (u.uPlainSky.value as THREE.Color).copy(hemi.color).multiplyScalar(hemi.intensity);
    if (lamps?.uVolume.value) { u.uVolume.value = lamps.uVolume.value; u.uVolumeMin.value = lamps.uVolumeMin.value; u.uVolumeSize.value = lamps.uVolumeSize.value; u.uVolumeLight.value.copy(lamps.uVolumeLight.value).multiplyScalar(tuning.lamps); } else u.uVolumeLight.value.setRGB(0, 0, 0);
    const h = this.hall, box = h?.seen ? h.mask.box : null; for (const to of [u, this.rays.uniforms]) {
      to.uHall.value = h?.map ?? null; to.uHallFoot.value = box?.[1] ?? 0; to.uHallSent.value = this.sent.texture;
      if (box) { to.uHallMin.value.set(box[0], box[2]); to.uHallSize.value.set(box[3] - box[0], box[5] - box[2]); } else to.uHallSize.value.set(0, 0);
    }
    this.fill(renderer, this.shine, this.lit);
  }

  private readonly rays = eased(screen({
    uOpen: { value: null }, uUnder: { value: null }, uGround: { value: null }, uTops: { value: null }, uMin: { value: new THREE.Vector3() }, uAcross: { value: 1 }, uHigh: { value: 0 }, uStrength: { value: 1 }, uRoofs: { value: 0 }, uHallDeep: { value: null }, uHallHigh: { value: 0 }, uFar: { value: new THREE.Color() },
    uSky: { value: null }, uSkyLod: { value: 0 }, uSkyPower: { value: 0 }, uPlainGround: { value: new THREE.Color() }, ...inHall(),
  }, /* glsl */`
    ${IN_HALL}
    uniform vec3 uPlainGround; uniform sampler2D uOpen, uUnder, uGround, uTops; uniform vec3 uMin; uniform float uAcross, uHigh, uStrength, uRoofs, uSkyLod, uSkyPower; uniform samplerCube uSky;
    // a level of the map without its squares showing: a B-spline over 4 by 4 texels, in four lookups
    vec4 litAt( sampler2D uLit, vec2 at, float lod ) {
      lod = max( 0.0, floor( lod + 0.5 ) ); if ( lod < 1.0 ) return textureLod( uLit, at, 0.0 );
      float size = ${LIT.toFixed(1)} / exp2( lod ); vec2 p = at * size - 0.5, f = fract( p ), i = p - f, g = 1.0 - f;
      vec2 w0 = g * g * g / 6.0, w3 = f * f * f / 6.0, w1 = 2.0 / 3.0 - 0.5 * f * f * ( 2.0 - f ), w2 = 1.0 - w0 - w1 - w3;
      vec2 a = w0 + w1, b = w2 + w3, x = ( i - 0.5 + w1 / a ) / size, y = ( i + 1.5 + w3 / b ) / size;
      return a.y * ( a.x * textureLod( uLit, x, lod ) + b.x * textureLod( uLit, vec2( y.x, x.y ), lod ) ) + b.y * ( a.x * textureLod( uLit, vec2( x.x, y.y ), lod ) + b.x * textureLod( uLit, y, lod ) );
    }
    ${IN_THE_HALL}
    uniform highp sampler3D uHallDeep; uniform float uHallHigh; uniform vec3 uFar;
    float howDeep( vec3 world ) { // outside its box, less by the way to it
      vec3 size = vec3( uHallSize.x, uHallHigh, uHallSize.y ), at = world - vec3( uHallMin.x, uHallFoot, uHallMin.y ), near = clamp( at, vec3( 0.0 ), size );
      return uHallSize.x > 0.0 ? max( 0.0, ${(2 * HALL_DEEP).toFixed(1)} * textureLod( uHallDeep, near / size, 0.0 ).r - distance( at, near ) ) : 0.0;
    }
    void main() {
      vec4 here = textureLod( uGround, vAt, 0.0 ); float inside = smoothstep( 0.1, 0.5, textureLod( uGround, vAt, 1.0 ).g ), y = max( uHigh, here.r + 0.05 );
      vec2 over = textureLod( uTops, vAt, 0.0 ).rg; float above = smoothstep( -0.2, 0.2, uHigh - here.b ), open = over.g, indoors = ${INDOORS_GLSL};
      vec4 sum = vec4( 0.0 ); vec2 hall = hallAt( uMin.xz + vAt * uAcross ); float walled = smoothstep( 0.2, 0.8, hall.r ); vec3 sent = hallLight();
      for ( int i = 0; i < 16; i ++ ) { // as many rays towards each part of the ground as a side that faces down gets light from it
        float part = ( float( i ) + 0.5 ) / 16.0, slant = sqrt( part / ( 1.0 - part ) ), turn = float( i ) * 2.39996323;
        vec2 way = vec2( cos( turn ), sin( turn ) ) * slant / uAcross; float drop = y - here.r;
        drop = max( 0.05, y - textureLod( uGround, vAt + way * drop, 1.0 ).r );
        vec2 at = vAt + way * drop; float lod = log2( max( 1.0, 0.3 * drop * ( 1.0 + slant ) / uAcross * ${LIT.toFixed(1)} ) );
        float wall = walled > 0.0 ? walled * ( 1.0 - smoothstep( 0.2, 0.8, hallAt( uMin.xz + at * uAcross ).r ) ) : 0.0; // it meets the hall's wall before the ground
        sum += wall * vec4( sent, 1.0 );
        if ( any( notEqual( at, clamp( at, 0.0, 1.0 ) ) ) ) continue;
        // walls: from under a roof one sees ground under a roof, from the open none of it
        if ( indoors < 1.0 ) sum += ( 1.0 - wall ) * ( 1.0 - indoors ) * litAt( uOpen, at, lod );
        if ( indoors > 0.0 ) sum += ( 1.0 - wall ) * indoors * litAt( uUnder, at, lod );
      }
      float known = smoothstep( 0.05, 0.4, sum.a / 16.0 ) * ( 1.0 - indoors * above );
      vec3 granted = uSkyPower > 0.0 ? textureLod( uSky, vec3( 0.0, -1.0, 0.0 ), uSkyLod ).rgb * uSkyPower : vec3( 0.0 );
      float deep = howDeep( vec3( uMin.x + vAt.x * uAcross, uHigh, uMin.z + vAt.y * uAcross ) );
      gl_FragColor = vec4( known * ( uStrength * sum.rgb / max( sum.a, 1e-3 ) - granted - uPlainGround ) + uFar * inTheHall( deep ), 0.0 );
      // mip 2 reaches 4 texels past a roof, 2 m at 256 m across: past 2.5 m, the strip that has the house's height in b, it must not
      float lowest = here.b, highest = over.r, roofHigh = ${ROOF_HIGH_GLSL}, covered = uRoofs > 0.0 ? inside * smoothstep( 0.2, 0.8, textureLod( uGround, vAt, 2.0 ).a ) : 0.0;
      gl_FragColor.a = ${HIGH_GLSL};
    }`));
  private gather(now: GroundLightNow, layer: number, ease: number) {
    const { tuning, renderer, light } = now;
    const u = this.rays.uniforms, s = this.shine.uniforms;
    [u.uOpen.value, u.uUnder.value] = this.lit.textures; u.uGround.value = this.seen.ground.texture; u.uTops.value = this.seen.tops.texture; u.uMin.value.copy(this.grid.min); u.uAcross.value = tuning.across; u.uHigh.value = this.grid.min.y + layerHeight(layer, tuning.high); u.uStrength.value = tuning.strength; u.uRoofs.value = this.rooms(now) ? 1 : 0;
    u.uHallDeep.value = this.hall?.seen ? this.hall.deep : null; u.uHallHigh.value = this.hall ? this.hall.mask.box[4] - this.hall.mask.box[1] : 0;
    u.uSky.value = s.uSky.value; u.uSkyLod.value = s.uSkyLod.value; u.uSkyPower.value = s.uSkyPower.value;
    const h = this.hall, up = h ? u.uHigh.value - h.mask.box[1] - 1 : 0; if (h?.seen) u.uFar.value.copy(this.fromLamps(now)).multiplyScalar(wideAt(h.plan, up) * lostAt(up, now.far?.reach ?? Infinity) * leftAt(up, tuning.lampsHigh ?? Infinity) * this.walled); else u.uFar.value.setRGB(0, 0, 0);
    (u.uPlainGround.value as THREE.Color).copy(light.hemi.groundColor).multiplyScalar(light.hemi.intensity);
    this.blend(renderer, this.rays, this.grid.target, ease, layer);
  }

  dispose() {
    if (this.over) return; this.over = true; this.forget(); this.asPage.dispose(); groundLight.uGroundLight.value = null;
    for (const s of [this.seen, this.next]) { s.colour.depthTexture?.dispose(); s.colour.dispose(); s.ground.dispose(); s.tops.dispose(); }
    for (const t of [this.lit, this.roof, this.flat, this.wide, this.house, this.facts, this.shell, this.sent, this.grid.target, this.other.target]) t.dispose();
    for (const m of [this.fromUnder, this.smooth, this.closed, this.together, this.strip, this.tops, this.carry, this.shine, this.rays, this.asks, this.sums, this.sends, this.notes]) m.dispose();
    this.quad.geometry.dispose();
  }
}
const toSun = new THREE.Vector3(), some = new THREE.Color(), NONE = new THREE.Color(0, 0, 0);
