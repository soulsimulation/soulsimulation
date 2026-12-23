// One look hook per material, chained onto whatever onBeforeCompile and customProgramCacheKey it already has.
import * as THREE from 'three';
import type { LookPatch, LookPatchContext, LookShader } from './registry.ts';

type Compile = THREE.Material['onBeforeCompile'];
type Key = THREE.Material['customProgramCacheKey'];
/** What the look did to one material. `uniforms` only grows: three keeps one uniform map per material, from its latest
 *  compile, and reuses earlier programs with it, so that map must serve every program the material ever had. */
type State = { patches: readonly LookPatch[]; suffix: string; uniforms: Record<string, THREE.IUniform>; compile: Compile | null; bumps: number; context: Omit<LookPatchContext, 'material'> };

const states = new WeakMap<THREE.Material, State>();
const beneathCompile = new WeakMap<Compile, Compile>(), beneathKey = new WeakMap<Key, Key>();
/** Patches already in a shader text: a material copied by hand can carry its source's hook as well as its own. */
const applied = new WeakMap<LookShader, Set<string>>();
const warned = new Set<string>();
export function lookWarn(id: string, why: unknown) { if (warned.has(id)) return; warned.add(id); console.warn(`look: ${id} left out:`, why); }

/** The material's own hooks, cache key and version, as if the look had never touched it. The batcher compares these, so a
 *  patched material stays in its merged batch. */
export function compileUnderLook(m: THREE.Material): Compile { let c = m.onBeforeCompile, b; while ((b = beneathCompile.get(c))) c = b; return c; }
export function keyUnderLook(m: THREE.Material): Key { let k = m.customProgramCacheKey, b; while ((b = beneathKey.get(k))) k = b; return k; }
export const versionUnderLook = (m: THREE.Material) => m.version - (states.get(m)?.bumps ?? 0);
export function keyValueUnderLook(m: THREE.Material): string { return keyValue(m, compileUnderLook(m), keyUnderLook(m)); }
/** three's default key is the text of `this.onBeforeCompile`, so the original key needs the original hook in its place. */
const keyValue = (m: THREE.Material, compile: Compile, key: Key): string => m.onBeforeCompile === compile ? key.call(m) : key.call(Object.create(m, { onBeforeCompile: { value: compile } }) as THREE.Material);

/** Give a material these patches (none: its original program). Recompiles only when the set differs from what it has, or
 *  something else replaced its hook since. */
export function setMaterialPatches(material: THREE.Material, patches: readonly LookPatch[], context: Omit<LookPatchContext, 'material'>) {
  let state = states.get(material);
  if (!state && !patches.length) return;
  if (!state) states.set(material, state = { patches: [], suffix: '', uniforms: {}, compile: null, bumps: 0, context });
  state.context = context;
  const suffix = patches.map((p) => p.variant ? `${p.id}(${p.variant(context.record)})` : p.id).join(','), lost = patches.length > 0 && material.onBeforeCompile !== state.compile;
  if (suffix === state.suffix && !lost) return;
  state.patches = patches; state.suffix = suffix;
  if (lost) install(material, state);
  recompile(material, state);
}
/** Counted, so the batcher does not take it for a change of the material. */
function recompile(material: THREE.Material, state: State) { material.needsUpdate = true; state.bumps++; }
export const lookHookCurrent = (m: THREE.Material) => { const s = states.get(m); return !s?.patches.length || s.compile === m.onBeforeCompile; };
/** Put the original hooks back (the view is closing). A hook someone chained on top keeps ours beneath it, doing nothing. */
export function releaseMaterial(material: THREE.Material) {
  const s = states.get(material); if (!s) return;
  if (s.suffix) { s.patches = []; s.suffix = ''; recompile(material, s); }
  s.uniforms = {};
  if (material.onBeforeCompile !== s.compile) return;
  const own = material as unknown as Record<string, unknown>, proto = Object.getPrototypeOf(material) as THREE.Material, compile = compileUnderLook(material), key = keyUnderLook(material);
  if (compile === proto.onBeforeCompile) delete own.onBeforeCompile; else material.onBeforeCompile = compile;
  if (key === proto.customProgramCacheKey) delete own.customProgramCacheKey; else material.customProgramCacheKey = key;
  s.compile = null;
}

function install(material: THREE.Material, state: State) {
  const compile = compileUnderLook(material), key = keyUnderLook(material);
  const hook: Compile = function (this: THREE.Material, shader, renderer) { compile.call(this, shader, renderer); run(this, state, shader); };
  const cacheKey: Key = function (this: THREE.Material) { return keyValue(this, compile, key) + (state.suffix && `|look:${state.suffix}`); };
  beneathCompile.set(hook, compile); beneathKey.set(cacheKey, key);
  material.onBeforeCompile = state.compile = hook; material.customProgramCacheKey = cacheKey;
}

function run(material: THREE.Material, state: State, shader: LookShader) {
  let done = applied.get(shader); if (!done) applied.set(shader, done = new Set());
  for (const p of state.patches) {
    if (done.has(p.id)) continue;
    done.add(p.id);
    const { vertexShader, fragmentShader } = shader, before = new Set(Object.keys(shader.uniforms));
    let ok = true, why: unknown = 'the shader text it edits is not there';
    try { ok = p.patch?.(shader, { ...state.context, material }) !== false; } catch (e) { ok = false; why = e; }
    if (!ok) { shader.vertexShader = vertexShader; shader.fragmentShader = fragmentShader; lookWarn(p.id, why); continue; }
    for (const k of Object.keys(shader.uniforms)) if (!before.has(k)) state.uniforms[k] = shader.uniforms[k];
    Object.assign(state.uniforms, p.uniforms);
  }
  Object.assign(shader.uniforms, state.uniforms);
}

/** Put `text` after (or before) an anchor of the shader, normally an `#include <chunk>` line. False if it is not there. */
export function insertShaderText(shader: LookShader, stage: 'vertexShader' | 'fragmentShader', anchor: string, text: string, where: 'after' | 'before' = 'after'): boolean {
  const at = shader[stage].indexOf(anchor); if (at < 0) return false;
  const cut = where === 'after' ? at + anchor.length : at;
  shader[stage] = `${shader[stage].slice(0, cut)}\n${text}\n${shader[stage].slice(cut)}`;
  return true;
}
