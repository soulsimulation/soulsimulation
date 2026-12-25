// Only the two catalogue inputs of the joined build.
export function inputPath(kind) {
  const file = new Map([
    ['mars:deck_single', 'construction/deck_single'],
    ['mars:shade_site', 'carpentry/shade_site'],
    ['mars:deck_row_2_storey_2', 'construction/deck_row_2_storey_2'],
  ]).get(kind);
  if (!file) throw new Error(`unknown build plan ${kind}`);
  return new URL(`../../../content/kinds/${file}.json`, import.meta.url);
}
