// The one shader for see-through bodies: panes (groups/glass.ts, #9594) and round ones (groups/orbs.ts, #9595) differ in
// their values only. It adds no texture lookup.
import * as THREE from 'three';
import { insertShaderText } from './material-hooks.ts';
import { registerLookFrame, registerLookPatch } from './registry.ts';
import type { LookRecord } from './record.ts';
import { lookMatches } from './groups/subjects.ts';

/** `centre` and `rim` multiply the opacity the material has of its own (times its map), so fades and see-through maps
 *  keep working. Opacity over the angle is centre + (rim - centre) * (1 - cos)^power; glass by Fresnel's law (Schlick)
 *  is centre 0.04, rim 1, power 5. */
export const glassFilm = {
  /** Opacity looking straight through. */
  centre: 1,
  /** Opacity at a grazing angle. */
  rim: 1,
  /** How late it rises: higher keeps more of the body clear. */
  power: 3,
  /** Strength of what the surface mirrors: lights, and the environment where there is one. 1 is physical. */
  shine: 1,
  /** How much of the surroundings is mirrored looking straight in, against the rim (0 to 1). Below 1 a stack of bodies stays
   *  clear under a bright sky; 1 is physical. */
  mirrorCentre: 1,
  /** How much of the light the material gives off by itself is seen at noon, 0 to 1; at night all of it. A weak glow in
   *  full sun only veils what is behind. */
  glowByDay: 1,
  /** Colours of a soap film in what the surface mirrors, 0 to 1. */
  colours: 0,
  /** A body at least this many metres across draws its far side, then its near side: one more draw of its triangles.
   *  0: never. */
  bothSidesFrom: 0,
};
export type GlassFilm = typeof glassFilm;

/** The film's opacity over the cosine of the viewing angle, as the shader has it. */
export const filmOpacity = ({ centre, rim, power }: Pick<GlassFilm, 'centre' | 'rim' | 'power'>, cos: number) => centre + (rim - centre) * (1 - cos) ** power;

/** For other features to add to a film: change the values from a frame feature, by group. Neutral as they are. */
export const filmLight = {
  /** Light from the middle of the body, not its skin: rgb is added there, linear; a is the share (0 to 1) of the light the
   *  material gives off by itself that moves there too, and takes that colour. */
  glass: { value: new THREE.Vector4(0, 0, 0, 0) }, orbs: { value: new THREE.Vector4(0, 0, 0, 0) },
  /** How tightly that light keeps to the middle: it falls from there to the rim as the cosine of the viewing angle to this power. */
  tight: { value: 5 },
  /** 0: one even fall. Towards 1 the lamp has a shape: a small core, nearly white, and around it deeper colour at a third of
   *  the strength, so that the glass in front stays to be seen. */
  core: { value: 0 },
};
type Worn = THREE.Material & { envMap: THREE.Texture | null };
const wearing = { glass: new Set<Worn>(), orbs: new Set<Worn>() };
const mirrored = { glass: null as THREE.Texture | null, orbs: null as THREE.Texture | null };
/** x: strength of the mirrored surroundings at the rim, 1 as the lighting has them (the middle keeps `mirrorCentre`, and the glints of lights are not touched); y: `colours`;
 *  z: how much of the material's own light is seen now; w: `mirrorCentre`. */
export const filmMirror = { glass: { value: new THREE.Vector4(1, 0, 1, 1) }, orbs: { value: new THREE.Vector4(1, 0, 1, 1) } };
/** What these bodies mirror instead of the scene's environment, for three's own envMap slot; null, as it is until someone
 *  calls this, leaves the materials as they are and adds no sampler. `strength` is the rim's: the clear middle stays clear. */
export function setFilmReflection(group: 'glass' | 'orbs', map: THREE.Texture | null, strength = 1) {
  filmMirror[group].value.x = strength;
  if (mirrored[group] === map) return;
  mirrored[group] = map; if (map) given.add(map);
  for (const m of wearing[group]) { m.envMap = map ?? own.get(m) ?? null; m.needsUpdate = true; }
}
const own = new WeakMap<Worn, THREE.Texture | null>();
/** Every map set here so far: a material copied from one that wears a film brings it along, and it is not the copy's own. */
const given = new WeakSet<THREE.Texture>();

/* The page's fill lights bodies from one side so that they can be read; it stands for no sun or moon and throws no shadow. A
 * smooth pane showed it as one all the same, hard and white in the night. So what a pane mirrors of the lights without a
 * shadow, which come after those with one, is taken out again. Where nothing throws a shadow the sun is one of them: all stay. */
const NO_FILL = /* glsl */`
	#if NUM_DIR_LIGHT_SHADOWS > 0 && NUM_DIR_LIGHTS > NUM_DIR_LIGHT_SHADOWS
	ReflectedLight filmFill = ReflectedLight( vec3( 0.0 ), vec3( 0.0 ), vec3( 0.0 ), vec3( 0.0 ) );
	#pragma unroll_loop_start
	for ( int i = 0; i < NUM_DIR_LIGHTS; i ++ ) {
		#if UNROLLED_LOOP_INDEX >= NUM_DIR_LIGHT_SHADOWS
		getDirectionalLightInfo( directionalLights[ i ], directLight );
		RE_Direct( directLight, geometryPosition, geometryNormal, geometryViewDir, geometryClearcoatNormal, material, filmFill );
		#endif
	}
	#pragma unroll_loop_end
	filmSpark = max( filmSpark - filmFill.directSpecular, vec3( 0.0 ) );
	#endif`;
/* What is mirrored, and light the body gives off, are not thinned by its transparency. The frame is blended after the
 * tone curve and display encoding, so they cannot simply be added to what is behind: they take their share of the cover
 * instead, as bright as they will be shown, which is right around middle greys and never burns out a bright sky. Colour
 * stays unmultiplied until three's own last chunk, so the tone curve, fog and later patches see an ordinary colour. */
const BODY = (group: 'glass' | 'orbs') => /* glsl */`{
	vec3 filmSpark = reflectedLight.directSpecular;${group === 'glass' ? NO_FILL : ''}
	float filmCos = clamp( abs( dot( normal, geometryViewDir ) ), 0.0, 1.0 );
	float filmRim = pow( 1.0 - filmCos, uGlassFilm.z );
	float filmAlpha = clamp( diffuseColor.a * mix( uGlassFilm.x, uGlassFilm.y, filmRim ), 0.0, 1.0 );
	vec3 filmThrough = max( outgoingLight - reflectedLight.directSpecular - reflectedLight.indirectSpecular - totalEmissiveRadiance, vec3( 0.0 ) ) * filmAlpha;
	vec3 filmMirror = filmSpark + reflectedLight.indirectSpecular * mix( uGlassMirror.w, uGlassMirror.x, filmRim );
	if ( uGlassMirror.y > 0.0 ) { // a soap film: thicker at the foot, and the path through it longer at the rim
		float filmThick = 2.1 - 0.9 * dot( normal, viewMatrix[ 1 ].xyz ) + 0.2 * sin( 5.0 * dot( normal, viewMatrix[ 0 ].xyz ) );
		vec3 filmHue = 0.5 + 0.5 * cos( 6.2831853 * ( filmThick * ( 0.55 + 0.9 * filmCos ) + vec3( 0.0, 0.33, 0.67 ) ) );
		filmMirror *= mix( vec3( 1.0 ), 0.35 + 1.5 * filmHue, uGlassMirror.y );
	}
	float filmMiddle = pow( filmCos, uGlassTight );
	float filmHot = max( uGlassGlow.r, max( uGlassGlow.g, uGlassGlow.b ) );
	vec3 filmLamp = vec3( filmMiddle ), filmTint = filmHot > 0.0 ? uGlassGlow.rgb / filmHot : vec3( 1.0 );
	if ( uGlassCore > 0.0 ) filmLamp = mix( filmLamp, 0.33 * filmMiddle * filmTint + pow( filmCos, 9.0 * uGlassTight ) * mix( vec3( 1.0 ), 1.0 / max( filmTint, vec3( 0.2 ) ), 0.4 ), uGlassCore );
	vec3 filmOwn = mix( vec3( 1.0 ), filmTint * filmLamp, uGlassGlow.a );
	vec3 filmGlow = totalEmissiveRadiance * diffuseColor.a * uGlassMirror.z * filmOwn + uGlassGlow.rgb * filmLamp * min( diffuseColor.a * 20.0, 1.0 );
	// a hole in the map, or a body faded out, mirrors nothing; what it gives off stays as strong as without the film
	vec3 filmAdd = filmMirror * uGlassFilm.w * min( diffuseColor.a * 20.0, 1.0 ) + filmGlow;
	float filmShown = max( filmAdd.r, max( filmAdd.g, filmAdd.b ) );
	#ifdef TONE_MAPPING
		filmShown *= toneMappingExposure;
	#endif
	float filmCover = filmAlpha + ( 1.0 - filmAlpha ) * min( filmShown, 1.0 );
	gl_FragColor = vec4( ( filmThrough + filmAdd ) / max( filmCover, 1e-4 ), filmCover );
}`;

/** The material mirrors what its group mirrors from now on; returns the undo. */
export function wearFilm(group: 'glass' | 'orbs', material: THREE.Material): () => void {
  const worn = material as Worn, envMap = worn.envMap && given.has(worn.envMap) ? null : worn.envMap;
  own.set(worn, envMap); wearing[group].add(worn); worn.envMap = mirrored[group] ?? envMap;
  return () => { wearing[group].delete(worn); worn.envMap = envMap; };
}

/** World size of the largest extent, metres; instanced bodies are never one large shell. */
function across(object: THREE.Object3D | null): number {
  const mesh = object as THREE.Mesh | null;
  if (!mesh?.isMesh || (mesh as THREE.InstancedMesh).isInstancedMesh) return 0;
  mesh.updateWorldMatrix(true, false); // it may not have been drawn yet
  if (!mesh.geometry.boundingSphere) mesh.geometry.computeBoundingSphere();
  return 2 * mesh.geometry.boundingSphere!.radius * mesh.matrixWorld.getMaxScaleOnAxis();
}

/** Does this material wear the group's film? */
export const isFilm = (group: 'glass' | 'orbs', material: THREE.Material, object: THREE.Object3D | null, { subjects }: LookRecord) => material.transparent && (material as THREE.MeshStandardMaterial).isMeshStandardMaterial === true
  && lookMatches(subjects[group], material, object) && (group === 'orbs' || !lookMatches(subjects.orbs, material, object));

/** Materials that wear thick coloured panes (./pane-glass.ts). */
export const paneWears = new WeakSet<THREE.Material>();
/** Does this material wear thick coloured panes: a shell that carries their numbers, in a world that gives them a thickness? */
export function isPane(material: THREE.Material, object: THREE.Object3D | null, record: LookRecord): boolean {
  if (!(record.glass.thickness > 0) || !isFilm('glass', material, object, record)) return false;
  if (!object) return paneWears.has(material); // asked again after its mesh has gone
  const { _pane: pane, color } = (object as THREE.Mesh).geometry?.attributes ?? {};
  return !!color && !!pane && pane.itemSize === 3 && !(object as THREE.InstancedMesh).isInstancedMesh;
}

/** The film for the bodies a subject names, with the values of the group of the same name; not for those `except` takes. */
export function registerGlassFilm(group: 'glass' | 'orbs', order: number, values: (record: LookRecord) => GlassFilm,
  except: (material: THREE.Material, object: THREE.Object3D | null, record: LookRecord) => boolean = () => false) {
  const film = { value: new THREE.Vector4(1, 1, 3, 1) };
  registerLookPatch({
    id: `film-${group}`, order, uniforms: { uGlassFilm: film, uGlassGlow: filmLight[group], uGlassTight: filmLight.tight, uGlassCore: filmLight.core, uGlassMirror: filmMirror[group] },
    // a body named as both is an orb
    applies: (material, object, record) => isFilm(group, material, object, record) && !except(material, object, record),
    patch: (shader) => shader.fragmentShader.includes('#include <lights_fragment_begin>')
      && insertShaderText(shader, 'fragmentShader', '#include <common>', 'uniform vec4 uGlassFilm; // centre, rim, power, shine\nuniform vec4 uGlassGlow; // filmLight\nuniform vec4 uGlassMirror;\nuniform float uGlassTight, uGlassCore;')
      && insertShaderText(shader, 'fragmentShader', '#include <opaque_fragment>', BODY(group)),
    enter: (material, object, { record }) => {
      const { premultipliedAlpha, side, shadowSide } = material, from = values(record).bothSidesFrom;
      material.premultipliedAlpha = true;
      const takeOff = wearFilm(group, material);
      if (from > 0 && side === THREE.FrontSide && across(object) >= from) {
        material.side = THREE.DoubleSide; // three draws a see-through one far side first
        material.shadowSide = shadowSide ?? THREE.BackSide; // its shadow stays the one a front side casts
      }
      return () => { takeOff(); material.premultipliedAlpha = premultipliedAlpha; material.side = side; material.shadowSide = shadowSide; };
    },
  });
  registerLookFrame({ id: `film-${group}`, frame: ({ record, changed, night }) => {
    const v = values(record), m = filmMirror[group].value;
    m.z = v.glowByDay + (1 - v.glowByDay) * Math.min(1, Math.max(0, night || 0));
    if (!changed) return;
    film.value.set(v.centre, v.rim, v.power, v.shine); m.y = v.colours; m.w = v.mirrorCentre;
  } });
}
