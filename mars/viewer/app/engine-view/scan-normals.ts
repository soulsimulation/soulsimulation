// Seven scanned heads were turned after their shading normals had been stored: the shape stands upright, the normals still
// point as they did before, so the lit side was dark and the light came from behind (#9607). The files stay as they are,
// because a body's released identity holds its file's checksum; the page turns the normals once, as the file arrives.
//
// A file is known by its packed shape: how many bytes it has and how many points, with the normals inside it. A file that
// was mended itself has another length, or its normals beside the pack, and is left alone, as is every file not listed.
import { Matrix4, Quaternion, type BufferAttribute, type BufferGeometry, type Mesh, type Vector4Tuple } from 'three';
import type { GLTF } from 'three/addons/loaders/GLTFLoader.js';

/** `<bytes of the packed shape>/<points>`: the turn (x, y, z, w) from the stored normals to the shape. Measured on each file. */
const TURNS: Record<string, Vector4Tuple> = {
  '85477/12788': [-0.00079, -0.00029, 0.99948, 0.03225], // Verdelis
  '70554/10365': [-0.00079, 0.99989, -0.00041, -0.01493], // Kalama
  '119994/17186': [0.00004, 0.99799, 0.00018, -0.06339], // Shuijing
  '121381/18251': [0.00007, 0.99889, -0.00014, -0.04719], // Kweku
  '105108/15295': [0.00014, 0.99798, 0.00031, -0.06355], // Ada
  '131955/19872': [-0.00005, 0.99687, 0.00015, -0.07911], // Dark Blue
  '125628/18851': [0.00007, 0.99798, 0.00026, -0.06354], // Green Patterns Blue
};
const PACK = 'KHR_draco_mesh_compression';
type Json = { bufferViews?: { byteLength: number }[]; meshes?: { primitives: { extensions?: Record<string, { bufferView: number; attributes: Record<string, number> } | undefined> }[] }[] };

/** Turn the normals (and tangents) of the shapes in a loaded file that need it; the shape itself never moves. Call it once a file. */
export function turnScanNormals({ scene, parser }: Pick<GLTF, 'scene' | 'parser'>): void {
  const json = parser?.json as Json | undefined, done = new Set<BufferGeometry>();
  if (json) scene.traverse((o) => {
    const { geometry } = o as Mesh, at = parser.associations.get(o) as { meshes?: number; primitives?: number } | undefined;
    if (!geometry || done.has(geometry) || at?.meshes === undefined) return;
    done.add(geometry);
    const pack = json.meshes?.[at.meshes]?.primitives[at.primitives ?? 0]?.extensions?.[PACK];
    if (pack?.attributes.NORMAL === undefined) return;
    const turn = TURNS[`${json.bufferViews?.[pack.bufferView]?.byteLength}/${geometry.getAttribute('position')?.count}`];
    if (!turn) return;
    const m = new Matrix4().makeRotationFromQuaternion(new Quaternion(...turn).normalize());
    for (const name of ['normal', 'tangent']) { const a = geometry.getAttribute(name) as BufferAttribute | undefined; if (a) { a.transformDirection(m); a.needsUpdate = true; } }
  });
}
