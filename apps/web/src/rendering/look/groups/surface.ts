// #9609, #9610: roughness and maps of scanned surfaces.
import type * as THREE from 'three';
import { keepMapFiles, raiseMaps, type MapSizes } from '../../../gen-mesh/texture-budget.ts';
import { registerLookPatch } from '../registry.ts';
import { lookMatches } from './subjects.ts';

/** `of`: a pattern of the subject's material, mesh, thing or entity (subjects.ts), or `body:<model>` for a floating body
 *  ('body:kalama', 'body:*'). `px`: the largest side of each map, by material slot. The first entry that fits counts. */
export type SubjectMaps = { of: string; px: MapSizes };

export const surface = {
  /** Subjects seen from so near that the page's usual map sizes (1024 px colour, 512 px the rest) are too coarse:
   *  `[{ of: 'body:*', px: { map: 2048, normalMap: 2048 } }]`. Never on phones. On the card a 2048 px map takes 22 MB, a
   *  1024 px one 5.6 MB, a 512 px one 1.4 MB, so name few subjects and only the maps that gain: colour and normals do.
   *  A scan's roughness is camera noise at full size, and once low-passed (tools/floaters/roughness.mjs) it shows
   *  nothing at 2048 px that it does not at 512. */
  maps: [] as readonly SubjectMaps[],
};

/** What a floating body's view says it draws (mars/viewer/app/engine-view/floaters.ts). */
function bodyOf(object: THREE.Object3D | null): string | null {
  for (let o = object; o; o = o.parent) if (typeof o.userData.bodyModel === 'string') return `body:${o.userData.bodyModel}`;
  return null;
}
export function mapsFor(maps: readonly SubjectMaps[], material: THREE.Material, object: THREE.Object3D | null): MapSizes | null {
  if (!maps.length) return null;
  const body = bodyOf(object), named = body && { name: body } as THREE.Material;
  return maps.find(({ of }) => lookMatches([of], material, object) || (named && lookMatches([of], named, null)))?.px ?? null;
}

registerLookPatch({
  id: 'surface-maps', order: 5,
  applies: (material, object, { surface: { maps } }, tier) => {
    if (tier !== 'full' || !maps.length) return false;
    keepMapFiles();
    return mapsFor(maps, material, object) !== null;
  },
  enter: (material, object, { record }) => raiseMaps(material, mapsFor(record.surface.maps, material, object) ?? {}),
});
