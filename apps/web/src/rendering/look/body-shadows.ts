/** Bodies that float over the ground stand in the sun like everything else and throw a shadow. Which: `subjects.bodies`.
 *
 *  The page draws a floating body without asking for a shadow (engine-view/floaters.ts), so its shadow maps never held one.
 *  Here it is asked for while the look is on. A scanned body has far more triangles than a shadow shows, so a coarse copy of
 *  it casts, which is drawn into the shadow maps only (gen-mesh/shadow-proxy.ts). What casts by itself is left alone.
 *
 *  The ground straight below gets no shade of its own: a body of 56 cm at 1.2 m hides about 6% of the sky, and in pictures
 *  with and without it nobody could tell them apart. */
import * as THREE from 'three';
import { ShadowProxyMesh, trackShadowProxies } from '../../gen-mesh/shadow-proxy.ts';
import { lookMatches } from './groups/subjects.ts';
import { insertShaderText } from './material-hooks.ts';
import type { LookPatch, LookShader } from './registry.ts';

/** More triangles than this in one mesh: a coarse copy casts. */
const HEAVY = 4000;
/** Steps of the coarse copy's grid along the longest side: 1.75 cm for a body of 56 cm. */
const GRID = 32;

/** The same shape, coarser: the corners in each cell of a grid become one, at their middle. Positions only. */
export function coarseCopy(from: THREE.BufferGeometry, grid = GRID): THREE.BufferGeometry {
  const at = from.attributes.position, index = from.index, count = index?.count ?? at.count, x = new Float32Array(at.count), y = new Float32Array(at.count), z = new Float32Array(at.count);
  // the box holds the numbers as they are kept here, 32 bits each: one read as 64 could leave a corner just outside it
  const p = new THREE.Vector3(), min = new THREE.Vector3(Infinity, Infinity, Infinity), max = min.clone().negate(); for (let i = 0; i < at.count; i++) { p.fromBufferAttribute(at, i); x[i] = p.x; y[i] = p.y; z[i] = p.z; min.min(p.set(x[i], y[i], z[i])); max.max(p); }
  const cell = Math.max(max.x - min.x, max.y - min.y, max.z - min.z) / grid || 1, side = grid + 1;
  const own = new Uint32Array(at.count), cells = new Int32Array(side ** 3).fill(-1), sum: number[] = [], many: number[] = [];
  for (let i = 0; i < at.count; i++) {
    const key = Math.floor((x[i] - min.x) / cell) + side * (Math.floor((y[i] - min.y) / cell) + side * Math.floor((z[i] - min.z) / cell));
    let k = cells[key]; if (k < 0) { cells[key] = k = many.length; sum.push(0, 0, 0); many.push(0); }
    own[i] = k; sum[3 * k] += x[i]; sum[3 * k + 1] += y[i]; sum[3 * k + 2] += z[i]; many[k]++;
  }
  const corners: number[] = [], seen = new Set<number>(), n = many.length, corner = (i: number) => own[index ? index.getX(i) : i];
  for (let i = 0; i + 2 < count; i += 3) {
    const a = corner(i), b = corner(i + 1), c = corner(i + 2); if (a === b || b === c || c === a) continue;
    const key = a < b && a < c ? (a * n + b) * n + c : b < c ? (b * n + c) * n + a : (c * n + a) * n + b; if (seen.has(key)) continue;
    seen.add(key); corners.push(a, b, c);
  }
  const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(sum.map((v, i) => v / many[Math.floor(i / 3)]), 3)); g.setIndex(corners);
  g.computeBoundingSphere(); return g;
}

type Cast = { model: string; undo: (() => void)[]; /** Its meshes, and those that do not cast yet. */ meshes: THREE.Mesh[]; wait: THREE.Mesh[]; /** Round all of it. */ ball: THREE.Sphere; /** It draws the dark under itself. */ own: boolean };
/** What the page says a holder draws (engine-view/floaters.ts), as `subjects.bodies` names it. */
const nameOf = (holder: THREE.Object3D) => `body:${String(holder.userData.bodyModel)}`;
const named = (of: readonly string[], name: string) => lookMatches(of, null, { name, userData: {}, parent: null } as unknown as THREE.Object3D);

const meshesOf = (holder: THREE.Object3D) => { const all: THREE.Mesh[] = []; holder.traverse((o) => { const m = o as THREE.Mesh; if (m.isMesh && !m.userData.shadowProxy) all.push(m); }); return all; };
/** It may cast itself: few triangles, or a shape that bends. */
const light = (m: THREE.Mesh) => (m.geometry.index?.count ?? m.geometry.attributes.position.count) / 3 <= HEAVY || (m as THREE.SkinnedMesh).isSkinnedMesh;

const BODY = new THREE.Sphere(), MESH = new THREE.Sphere();
export class BodyShadows {
  private readonly scene: THREE.Scene;
  private readonly all = new Map<THREE.Object3D, Cast>();
  private readonly coarse = new Map<THREE.BufferGeometry, THREE.BufferGeometry>();
  private readonly unseen = new THREE.MeshBasicMaterial({ name: 'shadow-proxy', colorWrite: false, depthWrite: false, side: THREE.DoubleSide });
  /** Metres through the thickest of them, any way: nothing of a body is farther than this from the rest of it. */
  deep = 0;
  constructor(scene: THREE.Scene) { this.scene = scene; }
  get count() { return this.all.size; }

  /** Once a frame: bodies come, go, and change from a stand-in to their model when that has loaded. A coarse copy takes 10 to
   *  30 ms to make, so one is made a frame, or all at once (`now`) while nobody sees the world yet; a body whose copy is
   *  still to come throws no shadow until then. */
  update(of: readonly string[], now = false): void {
    const here = new Set<THREE.Object3D>();
    if (of.length) for (const o of this.scene.children) if (o.name === 'floaters') for (const holder of o.children) here.add(holder);
    for (const [holder, { model, undo }] of this.all) if (!here.has(holder) || model !== nameOf(holder) || !named(of, model)) { for (const u of undo) u(); this.all.delete(holder); }
    let left = now ? Infinity : 1;
    for (const holder of here) {
      let b = this.all.get(holder); if (!b) { const model = nameOf(holder); if (!named(of, model)) continue; const meshes = meshesOf(holder); this.all.set(holder, b = { model, undo: [], meshes, wait: meshes.filter((m) => !m.castShadow), ball: new THREE.Sphere(), own: meshes.some((m) => m.userData.contact) }); }
      if (b.wait.length) b.wait = b.wait.filter((m) => {
        if (light(m)) { m.castShadow = true; b.undo.push(() => { m.castShadow = false; }); return false; }
        let g = this.coarse.get(m.geometry); if (!g) { if (left < 1) return true; left--; this.coarse.set(m.geometry, g = coarseCopy(m.geometry)); }
        b.undo.push(this.stand(m, g)); return false;
      });
    }
    this.deep = 0;
    for (const { meshes, ball } of this.all.values()) {
      BODY.makeEmpty(); for (const { geometry: g, matrixWorld } of meshes) { if (!g.boundingSphere) g.computeBoundingSphere(); BODY.union(MESH.copy(g.boundingSphere!).applyMatrix4(matrixWorld)); }
      this.deep = Math.max(this.deep, 2 * BODY.radius); ball.copy(BODY);
    }
  }
  /** The balls round those that are drawn and do not darken the ground themselves. */
  *balls(): Generator<THREE.Sphere> { for (const [holder, { ball, own }] of this.all) if (holder.visible && !own) yield ball; }
  private stand(m: THREE.Mesh, g: THREE.BufferGeometry): () => void {
    const stand = new ShadowProxyMesh(g, this.unseen); stand.name = 'shadow-proxy'; stand.userData.shadowProxy = true; stand.castShadow = true;
    m.add(stand); trackShadowProxies(stand, this.scene);
    return () => { stand.removeFromParent(); };
  }
  dispose() { this.update([]); for (const g of this.coarse.values()) g.dispose(); this.coarse.clear(); this.unseen.dispose(); }
}

/** What a named body's surface wears: it stands in the shade of other things (#10272).
 *
 *  The page draws these bodies with `receiveShadow` off, which in three is a switch inside the shader: both of the sun's maps
 *  are there and nobody asks them. This asks both and takes the darker, so what stands in both counts once. The second keeps
 *  still things, or those of one space (still-sun.ts), and never a body. The first, about the camera, holds all the rest, and
 *  with it the coarse copy above: a point asks there from as far towards the sun as a body is thick, past all of its own.
 *  Each point asks for itself, and as softly as the ground does: a shadow's edge runs from the floor over the body. The
 *  page's filter turns its sixteen reads anew at each pixel; sand hides that, on pale glaze it is a fine weave. Here they
 *  stand still: each blends four texels and the disc is at most 3.5 wide, so they leave no gaps. It takes no texture more. */
const bodyDeep = { value: 0 };
/** Before each draw: how far that is, in the first map's own depth. */
export function stepPastBodies(deep: number, { near, far }: { near: number; far: number }) { bodyDeep.value = deep / (far - near); }
/** Every surface asks the first map from a little nearer to the sun than it lies, 8 cm, so that nothing shades itself. Of a
 *  body that stands on the ground that takes the lower end of its legs' shadow. What is drawn into the map as much nearer
 *  (`userData.nearer` of the map's camera, metres; creatures/bugbot/make.ts) keeps it whole. */
export function giveBack(map: THREE.DirectionalLightShadow | undefined, on = true) { const c = map?.camera; if (c) c.userData.nearer = on ? -map.bias * (c.far - c.near) : 0; }
export const bodyShade: LookPatch = {
  id: 'body-shade', order: 40,
  applies: (material, object, { subjects: { bodies } }, tier) => {
    if (tier !== 'full' || !bodies.length || !(material as THREE.MeshStandardMaterial).isMeshStandardMaterial) return false;
    for (let o = object; o; o = o.parent) if (typeof o.userData.bodyModel === 'string') return named(bodies, nameOf(o));
    return false;
  },
  uniforms: { uBodyDeep: bodyDeep },
  patch: (shader) => askMaps(shader),
};
const LIGHTS = '#include <lights_fragment_begin>', PARS = '#include <shadowmap_pars_fragment>';
const GLSL = /* glsl */`
#if defined( USE_SHADOWMAP ) && NUM_DIR_LIGHT_SHADOWS == 2
uniform float uBodyDeep;
#ifdef SHADOWMAP_TYPE_PCF
float bodySun( sampler2DShadow map, DirectionalLightShadow s, vec3 at, float nearer, int reads ) {
	#ifdef USE_REVERSED_DEPTH_BUFFER
		at.z -= s.shadowBias - nearer;
	#else
		at.z += s.shadowBias - nearer;
	#endif
	if ( any( lessThan( at.xy, vec2( 0.0 ) ) ) || any( greaterThan( at.xy, vec2( 1.0 ) ) ) || at.z > 1.0 ) return 1.0;
	float lit = 0.0; vec2 wide = s.shadowRadius / s.shadowMapSize;
	for ( int k = 0; k < reads; k ++ ) lit += texture( map, vec3( at.xy + vogelDiskSample( k, reads, 0.0 ) * wide, at.z ) );
	return mix( 1.0, lit / float( reads ), s.shadowIntensity );
}
#define BODY_SUN( i, nearer, reads ) bodySun( directionalShadowMap[ i ], directionalLightShadows[ i ], vDirectionalShadowCoord[ i ].xyz, nearer, reads )
#else
#define BODY_SUN( i, nearer, reads ) getShadow( directionalShadowMap[ i ], directionalLightShadows[ i ].shadowMapSize, directionalLightShadows[ i ].shadowIntensity, directionalLightShadows[ i ].shadowBias - nearer, directionalLightShadows[ i ].shadowRadius, vDirectionalShadowCoord[ i ] )
#endif
// how much sun is left. The side away from the sun gets none, and full shade gets no darker: nothing to ask there
float bodyLit( float facing ) {
	if ( facing <= 0.0 ) return 1.0;
	float lit = BODY_SUN( 1, 0.0, 16 );
	return lit > 0.0 ? min( lit, BODY_SUN( 0, uBodyDeep, 8 ) ) : lit;
}
#endif`;
const BOTH = 'bodyLit( max( dot( geometryNormal, directLight.direction ), dot( geometryClearcoatNormal, directLight.direction ) ) );';
/** Where a surface receives no shadows, both maps too, the first from beyond the body. False where the page has no second
 *  map. With the map of a whole space (sun-shade.ts) the same choice stands there a second time, under a name of its own. */
export function askMaps(shader: LookShader, lights: string = THREE.ShaderChunk.lights_fragment_begin): boolean {
  const page = /(\? min\( getShadow\( directionalShadowMap\[ i \][^;]*\), getShadow\( directionalShadowMap\[ 1 \][^;]*\) \) : )1\.0;/, whole = '? LOOK_SUN_SHADE : 1.0;';
  if (!shader.fragmentShader.includes(LIGHTS) || !page.test(lights) || (lights.includes('LOOK_SUN_SHADE') && !lights.includes(whole))) return false;
  if (!insertShaderText(shader, 'fragmentShader', PARS, GLSL)) return false;
  const text = lights.replace(whole, `? LOOK_SUN_SHADE : ${BOTH}`).replace(page, (_, received: string) => received + BOTH);
  shader.fragmentShader = shader.fragmentShader.replace(LIGHTS, () => text);
  return true;
}
