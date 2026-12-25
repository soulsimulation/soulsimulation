// The longest side the page keeps of a model's pictures, by what they are for (why these sizes: texture-budget.ts).
export const FULL = typeof location !== 'undefined' && new URLSearchParams(location.search).get('tex') === 'full';
export const CAP: Record<string, number> = { map: 1024, emissiveMap: 1024, normalMap: 512, roughnessMap: 512, metalnessMap: 512, aoMap: 512, bumpMap: 512, alphaMap: 1024 };
/** The same, by the names a glTF file gives them. */
export const FILE_CAP = { baseColorTexture: CAP.map, metallicRoughnessTexture: CAP.roughnessMap, normalTexture: CAP.normalMap, occlusionTexture: CAP.aoMap, emissiveTexture: CAP.emissiveMap };
