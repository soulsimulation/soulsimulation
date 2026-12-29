/** The next look: one switch, one record per world, one list of material patches and per-frame features (#9589).
 *
 *  Switch: `?look=next` on, `?look=off` off, else the site's word (look-switch.mjs), else the world's `on` in worlds.ts (and LOOK_WORLDS in first-names.ts). With it
 *  off a material keeps its own hooks and programs, and a frame costs one check. It can be switched in a running page; a
 *  `?shot` page has `window.__soulsLookNext = { on, set(on), record, values(patch) }` for that (`values(null)` drops the
 *  overrides). `set` and `values` return a promise: wait for it.
 *
 *  Loading: runtime.ts and all it imports (every group, by way of record.ts) are a chunk of their own, which a page fetches
 *  only when it wants the look. A new file that a group's file imports is in that chunk without more ado. Page code outside
 *  this folder may import values from first-load.ts and first-names.ts only, or the look is back in everybody's first load
 *  (first-load.test.ts watches).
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
 *  `groundHeight(x, z)` in it is the height of the page's own ground there, null where it is not known: no read from the card.
 *  `start` may add lights or build maps and returns the undo; `frame` runs before each draw, after the page has set the
 *  sun, sky, camera and exposure (it may render to targets of its own). Neither runs with the look off.
 *
 *  Work on the drawn picture (tier `full`; scene-passes.ts says how the scene is kept for it):
 *    let material: THREE.ShaderMaterial;
 *    registerLookPass({
 *      id: 'haze', order: 100, gives: 'light', wants: (record) => record.air.haze > 0,
 *      start: ({ uniforms }) => {
 *        material = passMaterial(`uniform float uHaze; void main() { float away = -lookView( vUv ).z, left = exp( -away * uHaze );
 *          gl_FragColor = vec4( vec3( 0.1 ) * ( 1.0 - left ), left ); }`, { ...uniforms, uHaze: { value: 0 } });
 *        return () => material.dispose();
 *      },
 *      draw: ({ record, map, fill }) => {
 *        const to = map('haze', 0.5); material.uniforms.uHaze.value = record.air.haze; fill(material, to); return to.texture;
 *      },
 *    });
 *  `gives: 'light'` returns light to add (rgb) and how much of the picture stays behind it (alpha); `gives: 'shade'` returns
 *  how much of the light from the sky and from bounces is left (rgb), and never touches direct sun, lamps or glow. All of
 *  SCENE_GLSL can be called: lookDepth, lookIsSky, lookView, lookNormal, lookWorld, lookOnScreen, lookScene. Light is in
 *  the units of a material's outgoingLight; tone curve and encoding come once, at the end. `map(name, scale)` is a target kept
 *  between frames. A map smaller than the scene is enlarged along its edges. `ownContact: true` leaves the page's own
 *  contact shading out. While no pass wants to run, the page draws as it did.
 *
 *  Materials are found in the renderer's own list of what it has just drawn, so loaded, cloned, instanced and merged
 *  ones all arrive without a walk of the scene; the first link and a switch walk it once. */
export { LookNext } from './runtime.ts';
export { lookNextWanted, hourOfDay } from './first-load.ts';
export { registerLookPatch, registerLookFrame, registerLookPass, type LookPatch, type LookFrame, type LookFrameContext, type LookPass, type LookPassContext } from './registry.ts';
export { passMaterial, SCENE_GLSL } from './scene-passes.ts';
export { insertShaderText } from './material-hooks.ts';
export { lookMatches } from './groups/subjects.ts';
export { tiered, type LookTier } from './tiered.ts';
export type { LookRecord, LookValues, WorldLookEntry } from './record.ts';
