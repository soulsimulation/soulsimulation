/** The next look: one switch, one record per world, one list of material patches and per-frame features (#9589).
 *
 *  Switch: `?look=next` on, `?look=off` off, else the world's `on` in worlds.ts. With it off a material keeps its own
 *  hooks and programs, and a frame costs one boolean check. It can be switched in a running page; a `?shot` page has
 *  `window.__soulsLookNext = { on, set(on), record, values(patch) }` for that (`values(null)` drops the overrides).
 *
 *  Add a value: a field with a neutral default in your group's file (groups/<group>.ts), and the world's own value in
 *  your group's block in worlds.ts. `tiered(full, phone)` stands in for a value that differs on phones; whoever reads
 *  `record.<group>.<field>` gets the plain value for this page's tier.
 *
 *  Patch materials, from your group's file or one it imports:
 *    const strength = { value: 0 };
 *    registerLookPatch({
 *      id: 'rim', order: 20, uniforms: { uRim: strength },
 *      applies: (material, object, record) => lookMatches(record.subjects.glass, material, object),
 *      patch: (shader) => insertShaderText(shader, 'fragmentShader', '#include <common>', 'uniform float uRim;')
 *        && insertShaderText(shader, 'fragmentShader', '#include <opaque_fragment>', 'gl_FragColor.rgb += uRim;'),
 *    });
 *  It runs once per material, in `order`, after the hooks the material already has. A shader text may read nothing per
 *  object. Material settings go in `enter`, which returns its undo. Suggested orders: 0-99 surface, 100-199 light,
 *  200-299 glass, 300+ last.
 *
 *  Do something each frame:
 *    registerLookFrame({ id: 'rim', frame: ({ record, night, changed }) => { strength.value = night * record.glass.rim; } });
 *  `start` may add lights or build maps and returns the undo; `frame` runs before each draw, after the page has set the
 *  sun, sky, camera and exposure (it may render to targets of its own). Neither runs with the look off.
 *
 *  Materials are found in the renderer's own list of what it has just drawn, so loaded, cloned, instanced and merged
 *  ones all arrive without a walk of the scene; the first link and a switch walk it once. */
export { LookNext, lookNextProbe, lookNextWanted, hourOfDay } from './runtime.ts';
export { registerLookPatch, registerLookFrame, type LookPatch, type LookFrame, type LookFrameContext } from './registry.ts';
export { insertShaderText } from './material-hooks.ts';
export { lookMatches } from './groups/subjects.ts';
export { tiered, type LookTier } from './tiered.ts';
export type { LookRecord, LookValues, WorldLookEntry } from './record.ts';
