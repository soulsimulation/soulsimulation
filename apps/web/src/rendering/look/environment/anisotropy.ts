import type * as THREE from 'three';

/** Colour textures raised to a higher anisotropy, and how many materials ask for each. */
const raised = new Map<THREE.Texture, { was: number; users: number }>();
/** Changed since the last `applyAnisotropy`. */
const pending = new Set<THREE.Texture>();
type Textured = THREE.Material & { map?: THREE.Texture | null; emissiveMap?: THREE.Texture | null };

/** Sharper colour at a slant for one material's textures; returns the undo. Never lowers what a texture has. */
export function raiseAnisotropy(material: THREE.Material, to: number): (() => void) | undefined {
  const mine = [(material as Textured).map, (material as Textured).emissiveMap].filter((t): t is THREE.Texture => !!t && (raised.has(t) || t.anisotropy < to));
  if (!mine.length) return undefined;
  for (const t of mine) {
    const r = raised.get(t);
    if (r) r.users++; else raised.set(t, { was: t.anisotropy, users: 1 });
    if (t.anisotropy !== to) { t.anisotropy = to; pending.add(t); }
  }
  return () => { for (const t of mine) { const r = raised.get(t); if (r && !--r.users) { raised.delete(t); t.anisotropy = r.was; pending.add(t); } } };
}
/** three reads `anisotropy` only when it uploads a texture, and an uploaded one may have let go of its pixels: set it on
 *  the texture the card already holds. One not uploaded yet takes it by itself. */
export function applyAnisotropy(renderer: THREE.WebGLRenderer) {
  if (!pending.size) return;
  const gl = renderer.getContext() as WebGL2RenderingContext, ext = gl.getExtension('EXT_texture_filter_anisotropic'), max = renderer.capabilities.getMaxAnisotropy();
  if (ext) for (const t of pending) {
    const held = (renderer.properties.get(t) as { __webglTexture?: WebGLTexture }).__webglTexture;
    if (!held || (t as THREE.CubeTexture).isCubeTexture) continue;
    renderer.state.bindTexture(gl.TEXTURE_2D, held);
    gl.texParameterf(gl.TEXTURE_2D, ext.TEXTURE_MAX_ANISOTROPY_EXT, Math.min(t.anisotropy, max));
  }
  if (ext) renderer.state.unbindTexture();
  pending.clear();
}
