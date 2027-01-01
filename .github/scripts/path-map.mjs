// The path map: which suites a change needs, by folder. ci-scope.mjs picks the CI jobs from it, and tools/proof/tier.mjs
// prints it beside a change's proof tier. Paths no rule names (root files, the lockfile, worlds/, vendor/, infra/,
// e2e/, .github/ ...) select every suite; docs, Engine v2 and the other tools select none here (ci-scope.mjs picks their
// own jobs by path).
/** The suites. V3-walk and V3-packages are both the packages job's, V3-bundle is types-web's. */
export const STEPS = ['V1-types', 'V2-build-root', 'V3-packages', 'V3-mars-engine', 'V3-client-cli', 'V3-launcher-unit', 'V3-walk', 'V3-bundle', 'V4-web'];
export const SCOPE_RULES = [
  // The people's character set, their models and the campus scenes: the page, the prepared bodies, the launcher and the kinds' tools read them, so every suite.
  ['apps/web/public-assets/', null],
  // The body-authoring tests and one of world-compiler's use these of the page's modules, so the packages job runs too.
  ...['people/', 'things/', 'replay/', 'ground/spatial/', 'drawing/retry.ts', 'drawing/three-resources.ts']
    .map(path => [`apps/web/src/${path}`, ['V1-types', 'V2-build-root', 'V3-bundle', 'V3-mars-engine', 'V3-packages', 'V4-web']]),
  // The page's people, things and replay have their own suite (V3-mars-engine), run by CI's mars-engine leg.
  ['apps/web/', ['V1-types', 'V2-build-root', 'V3-bundle', 'V3-mars-engine', 'V4-web']],
  // Owned music inputs feed the generated web playlist as well as package composition checks.
  ['packages/music/', ['V1-types', 'V2-build-root', 'V3-bundle', 'V3-packages', 'V4-web']],
  // The page draws with the camera and with these modules of two other packages.
  ...['packages/camera/', 'packages/engine-contract/src/office-stair-guards.ts', ...['action-profile', 'body-motion', 'hash', 'math', 'rng', 'spatial'].map(n => `packages/protocol/src/${n}.ts`)]
    .map(path => [path, ['V1-types', 'V2-build-root', 'V3-bundle', 'V3-mars-engine', 'V3-packages', 'V3-walk', 'V4-web']]),
  // V3-walk audits fixed world fixtures and a fresh Eden genesis, which the packages produce.
  ['packages/', ['V1-types', 'V3-packages', 'V3-walk']],
  ['tools/client-eval/', ['V3-client-cli']],
  ['tools/world-launcher/', ['V3-launcher-unit']],
  // The page's tests import the freeze yardstick (#8087), whose pinned numbers are apps/web/test/smooth-holds.test.mjs.
  ['tools/page/smooth/', ['V1-types', 'V4-web']],
  // CI's packages leg runs the body-authoring renderer tests (ci.yml).
  ['tools/make/body-authoring/', ['V3-packages']],
  ['tools/', []],
  ['docs/', []],
  // Engine v2 (#2635): CI's `v2` job (ci-scope.mjs) is its check (K15, #2637)
  ['v2/', []],
];
const ROOT_DOCS = /^[^/]+\.md$|^LICENSE$/;
export function scopeFor(files) {
  const byArea = {}, unmapped = [], picked = new Set();
  for (const file of files.filter(Boolean)) {
    const rule = ROOT_DOCS.test(file) ? ['docs/', []] : SCOPE_RULES.find(([prefix]) => file.startsWith(prefix));
    if (!rule?.[1]) { unmapped.push(file); continue; }
    byArea[rule[0]] = (byArea[rule[0]] || 0) + 1;
    for (const step of rule[1]) picked.add(step);
  }
  const diff = { files: files.filter(Boolean).length, byArea, unmapped: unmapped.slice(0, 20), unmappedCount: unmapped.length };
  if (unmapped.length) return { resolved: 'full', steps: [...STEPS], diff };
  if (!picked.size) return { resolved: 'none', steps: [], diff };
  return { resolved: 'scoped', steps: STEPS.filter(step => picked.has(step)), diff };
}
