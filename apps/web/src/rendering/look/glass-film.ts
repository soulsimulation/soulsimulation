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
  /** A body at least this many metres across draws its far side, then its near side: one more draw of its triangles.
   *  0: never. */
  bothSidesFrom: 0,
};
export type GlassFilm = typeof glassFilm;

/** The film's opacity over the cosine of the viewing angle, as the shader has it. */
export const filmOpacity = ({ centre, rim, power }: Pick<GlassFilm, 'centre' | 'rim' | 'power'>, cos: number) => centre + (rim - centre) * (1 - cos) ** power;

/* What is mirrored, and light the body gives off, are not thinned by its transparency. The frame is blended after the
 * tone curve and display encoding, so they cannot simply be added to what is behind: they take their share of the cover
 * instead, as bright as they will be shown, which is right around middle greys and never burns out a bright sky. Colour
 * stays unmultiplied until three's own last chunk, so the tone curve, fog and later patches see an ordinary colour. */
const BODY = /* glsl */`{
	float filmCos = clamp( abs( dot( normal, geometryViewDir ) ), 0.0, 1.0 );
	float filmAlpha = clamp( diffuseColor.a * mix( uGlassFilm.x, uGlassFilm.y, pow( 1.0 - filmCos, uGlassFilm.z ) ), 0.0, 1.0 );
	vec3 filmMirror = reflectedLight.directSpecular + reflectedLight.indirectSpecular;
	vec3 filmThrough = max( outgoingLight - filmMirror - totalEmissiveRadiance, vec3( 0.0 ) ) * filmAlpha;
	// a hole in the map, or a body faded out, mirrors nothing; what it gives off stays as strong as without the film
	vec3 filmAdd = filmMirror * uGlassFilm.w * min( diffuseColor.a * 20.0, 1.0 ) + totalEmissiveRadiance * diffuseColor.a;
	float filmShown = max( filmAdd.r, max( filmAdd.g, filmAdd.b ) );
	#ifdef TONE_MAPPING
		filmShown *= toneMappingExposure;
	#endif
	float filmCover = filmAlpha + ( 1.0 - filmAlpha ) * min( filmShown, 1.0 );
	gl_FragColor = vec4( ( filmThrough + filmAdd ) / max( filmCover, 1e-4 ), filmCover );
}`;

/** World size of the largest extent, metres; instanced bodies are never one large shell. */
function across(object: THREE.Object3D | null): number {
  const mesh = object as THREE.Mesh | null;
  if (!mesh?.isMesh || (mesh as THREE.InstancedMesh).isInstancedMesh) return 0;
  mesh.updateWorldMatrix(true, false); // it may not have been drawn yet
  if (!mesh.geometry.boundingSphere) mesh.geometry.computeBoundingSphere();
  return 2 * mesh.geometry.boundingSphere!.radius * mesh.matrixWorld.getMaxScaleOnAxis();
}

/** The film for the bodies a subject names, with the values of the group of the same name. */
export function registerGlassFilm(group: 'glass' | 'orbs', order: number, values: (record: LookRecord) => GlassFilm) {
  const film = { value: new THREE.Vector4(1, 1, 3, 1) };
  registerLookPatch({
    id: `film-${group}`, order, uniforms: { uGlassFilm: film },
    // a body named as both is an orb
    applies: (material, object, { subjects }) => material.transparent && (material as THREE.MeshStandardMaterial).isMeshStandardMaterial
      && lookMatches(subjects[group], material, object) && (group === 'orbs' || !lookMatches(subjects.orbs, material, object)),
    patch: (shader) => shader.fragmentShader.includes('#include <lights_fragment_begin>')
      && insertShaderText(shader, 'fragmentShader', '#include <common>', 'uniform vec4 uGlassFilm; // centre, rim, power, shine')
      && insertShaderText(shader, 'fragmentShader', '#include <opaque_fragment>', BODY),
    enter: (material, object, { record }) => {
      const { premultipliedAlpha, side, shadowSide } = material, from = values(record).bothSidesFrom;
      material.premultipliedAlpha = true;
      if (from > 0 && side === THREE.FrontSide && across(object) >= from) {
        material.side = THREE.DoubleSide; // three draws a see-through one far side first
        material.shadowSide = shadowSide ?? THREE.BackSide; // its shadow stays the one a front side casts
      }
      return () => { material.premultipliedAlpha = premultipliedAlpha; material.side = side; material.shadowSide = shadowSide; };
    },
  });
  registerLookFrame({ id: `film-${group}`, frame: ({ record, changed }) => { if (!changed) return; const v = values(record); film.value.set(v.centre, v.rim, v.power, v.shine); } });
}
