// #9609, #9610: roughness and maps of scanned surfaces.
import type * as THREE from 'three';
import { keepMapFiles } from '../../../gen-mesh/texture-budget.ts';
import { raiseMaps, type MapSizes } from '../larger-maps.ts';
import { registerLookFrame, registerLookPatch } from '../registry.ts';
import type { LookRecord } from '../record.ts';
import type { LookTier } from '../tiered.ts';
import { lookMatches } from './subjects.ts';

/** `of`: a pattern of the subject's material, mesh, thing or entity (subjects.ts), or `body:<model>` for a floating body
 *  ('body:kalama', 'body:*'). `px`: the largest side of each map, by material slot. The first entry that fits counts. */
export type SubjectMaps = { of: string; px: MapSizes };

export const surface = {
  /** Subjects seen from so near that the page's usual map sizes (1024 px colour, 512 px the rest) are too coarse:
   *  `[{ of: 'body:kalama', px: { map: 2048, normalMap: 2048 } }]`. Never on phones. On the card a 2048 px map takes
   *  22 MB, a 1024 px one 5.6 MB, a 512 px one 1.4 MB, so name few subjects and only the maps that gain: colour and
   *  normals do. 'body:*' names every floating body, about 38 MB each: near 500 MB for the 13 scanned heads.
   *  A scan's roughness is camera noise at full size, and once low-passed (tools/floaters/roughness.mjs) it shows
   *  nothing at 2048 px that it does not at 512. */
  maps: [] as readonly SubjectMaps[],
};

/** What a floating body's view says it draws (mars/viewer/app/engine-view/floaters.ts). */
function bodyOf(object: THREE.Object3D | null): string | null {
  for (let o = object; o; o = o.parent) if (typeof o.userData.bodyModel === 'string') return `body:${o.userData.bodyModel}`;
  return null;
}
/** Does a pattern (`body:<model>`) name the floating body this is part of? */
export const namesBody = (patterns: readonly string[], object: THREE.Object3D | null): boolean => { const body = patterns.length ? bodyOf(object) : null; return !!body && lookMatches(patterns, { name: body } as THREE.Material, null); };
export function mapsFor(maps: readonly SubjectMaps[], material: THREE.Material, object: THREE.Object3D | null): MapSizes | null {
  if (!maps.length) return null;
  const body = bodyOf(object), named = body && { name: body } as THREE.Material;
  return maps.find(({ of }) => lookMatches([of], material, object) || (named && lookMatches([of], named, null)))?.px ?? null;
}

const wanted = ({ surface: { maps } }: LookRecord, tier: LookTier) => tier === 'full' && maps.length > 0;
// Asked in the look's first drawn frame, while the world is still loading, so that a page without the look holds no file.
// A subject loaded before the look is switched on in a running page may keep its usual size; accepted.
registerLookFrame({ id: 'surface-maps', start: ({ record, tier }) => wanted(record, tier) ? keepMapFiles() : undefined });
registerLookPatch({
  id: 'surface-maps', order: 5, named: true,
  applies: (material, object, record, tier) => wanted(record, tier) && mapsFor(record.surface.maps, material, object) !== null,
  enter: (material, object, { record }) => raiseMaps(material, mapsFor(record.surface.maps, material, object) ?? {}),
});
