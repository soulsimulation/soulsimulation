// Arms clear of a wide body (#7949): in the rest, idle and moving clips, each upper arm opens out from the shoulder by just
// enough that its hand rests beside the shaped body's own hips and thighs (and what hangs on them: a skirt, a tunic's hem),
// never inside them. One rule from the posed body itself, no table per build: the hand and the body under it are posed
// with each clip, the hand's overlap with the body's side at its own height is measured, and the arm turns out by the
// angle that clears it at the hand's distance from the shoulder. Other clips (sitting, carrying, waving, tools) keep their
// arms: their hands go where their contacts say.
import * as THREE from 'three';
import {createRig, type Template} from '../../../../mars/viewer/app/engine-view/people.ts';

/** The clips whose hands hang or swing at the body's sides. */
export const REST_CLIPS = ['Idle', 'Idle_Neutral', 'Idle_LookAround_Loop', 'Idle_Tired_Loop', 'Idle_Talking_Loop', 'Walk', 'Run', 'Jog_Fwd_Loop', 'Sprint_Loop'] as const;
/** How far beside the body's outline a hand rests (m, the kit's bind scale), and how many poses of a clip are measured. */
export const ARM_CLEAR = 0.012;
const SAMPLES = 10, BAND = 0.035, DEPTH = 0.07, TURNS = 3, SLACK = 1e-9;
const HAND = /^(Wrist|Thumb\d|Index\d|Middle\d|Ring\d|Pinky\d)([LR])$/, SIDE_BODY = /^(Hips|Body|Abdomen|UpperLeg[LR]|LowerLeg[LR])$/;

/** Opens the rest clips' arms of a composed template in place (its own copies of those clips' UpperArm tracks). */
export function openArms(t: Template): {clip: string; L: number; R: number}[] {
  const r = createRig(t);
  let mesh: THREE.SkinnedMesh | undefined; r.model.traverse(o => { if ((o as THREE.SkinnedMesh).isSkinnedMesh) mesh = o as THREE.SkinnedMesh; });
  if (!mesh) return [];
  const m = mesh, bones = m.skeleton.bones, J = m.geometry.attributes.skinIndex, W = m.geometry.attributes.skinWeight;
  // what each joint's points are for: 1 and 2 a left and a right hand, 3 the body's side
  const use = bones.map(b => { const h = HAND.exec(b.name); return h ? (h[2] === 'L' ? 1 : 2) : SIDE_BODY.test(b.name) ? 3 : 0; });
  const dominant = (i: number) => { let b = 0, bw = -1; for (let k = 0; k < 4; k++) { const w = W.getComponent(i, k); if (w > bw) { bw = w; b = J.getComponent(i, k); } } return use[b] ?? 0; };
  const hands: Record<'L' | 'R', number[]> = {L: [], R: []}, body: number[] = [];
  // one vertex per place (the kit splits vertices by colour), and of the body only its sides from the knees to the waist
  const P = m.geometry.attributes.position, seen = new Set<number>(), joint = (n: string) => bones.find(b => b.name === n);
  const bind = (n: string) => { const b = joint(n); return b ? m.worldToLocal(b.getWorldPosition(new THREE.Vector3())).y : NaN; };
  r.model.updateMatrixWorld(true); const knee = bind('LowerLegL'), waist = bind('Hips') + 0.2;
  for (let i = 0; i < J.count; i++) {
    const x = P.getX(i), y = P.getY(i), key = (millimetres(x) * 65536 + millimetres(y)) * 65536 + millimetres(P.getZ(i)); if (seen.has(key)) continue; seen.add(key);
    const n = dominant(i);
    if (n === 1 || n === 2) hands[n === 1 ? 'L' : 'R'].push(i);
    else if (n === 3 && Math.abs(x) > 0.04 && !(y < knee - 0.05) && !(y > waist)) body.push(i);
  }
  const upper = {L: bones.find(b => b.name === 'UpperArmL'), R: bones.find(b => b.name === 'UpperArmR')};
  if (!upper.L || !upper.R || !hands.L.length || !hands.R.length) return [];
  r.mixer.stopAllAction();
  const out: {clip: string; L: number; R: number}[] = [];
  let playing: THREE.AnimationAction | undefined;
  const play = (clip: THREE.AnimationClip, time: number) => {
    if (playing?.getClip() !== clip) { r.mixer.stopAllAction(); playing = r.mixer.clipAction(clip); playing.reset().setEffectiveWeight(1).play(); }
    playing!.time = time; r.mixer.update(0);
  };
  const skin = {body: posedPoints(m, body), L: posedPoints(m, hands.L), R: posedPoints(m, hands.R)}, near = new Int32Array(body.length);
  /** Per side, how far (m, mesh space) the hand must move out to rest beside the body at its own height, over the clip. */
  const overlap = (clip: THREE.AnimationClip) => {
    const need = {L: 0, R: 0, dropL: 0, dropR: 0};
    for (let s = 0; s < SAMPLES; s++) {
      play(clip, clip.duration * s / SAMPLES); r.model.updateMatrixWorld(true);
      const matrices = skinMatrices(m), pts = skin.body(matrices);
      for (const side of ['L', 'R'] as const) {
        const sign = side === 'L' ? 1 : -1, shoulder = m.worldToLocal(upper[side]!.getWorldPosition(new THREE.Vector3())), hv = skin[side](matrices);
        let lo = Infinity, hi = -Infinity, inner = Infinity, back = Infinity, front = -Infinity;
        for (let h = 0; h < hv.length; h += 3) { const x = hv[h] * sign, y = hv[h + 1], z = hv[h + 2]; if (y < lo) lo = y; if (y > hi) hi = y; if (x < inner) inner = x; if (z < back) back = z; if (z > front) front = z; }
        lo -= BAND; hi += BAND; back -= DEPTH + SLACK; front += DEPTH + SLACK;
        // of the body only the points beside the hand, and farther out than what is already cleared for its innermost point
        let n = 0, low = Infinity, high = -Infinity, outer = -Infinity;
        for (let p = 0; p < pts.length; p += 3) {
          const x = pts[p] * sign, y = pts[p + 1], z = pts[p + 2]; if (!(x > 0 && y > lo && y < hi && z > back && z < front && x + ARM_CLEAR - inner > need[side])) continue;
          near[n++] = p; if (y < low) low = y; if (y > high) high = y; if (x > outer) outer = x;
        }
        if (n) for (let h = 0; h < hv.length; h += 3) {
          const x = hv[h] * sign, y = hv[h + 1], z = hv[h + 2]; if (outer + ARM_CLEAR - x <= need[side] || y < low - BAND - SLACK || y > high + BAND + SLACK) continue;
          let edge = -Infinity;
          for (let k = 0; k < n; k++) { const p = near[k], out = pts[p] * sign; if (out > edge && Math.abs(pts[p + 1] - y) < BAND && Math.abs(pts[p + 2] - z) < DEPTH) edge = out; }
          const d = edge + ARM_CLEAR - x;
          if (d > need[side]) { need[side] = d; need[side === 'L' ? 'dropL' : 'dropR'] = Math.max(0.2, shoulder.y - y); }
        }
      }
    }
    return need;
  };
  const meshQ = m.getWorldQuaternion(new THREE.Quaternion()), fwd = new THREE.Vector3(0, 0, 1);
  for (const name of REST_CLIPS) {
    const i = t.gltf.animations.findIndex(c => c.name === name); if (i < 0) continue;
    let clip = t.gltf.animations[i]; const turned = {L: 0, R: 0}, first = clip, parents = new Map<number, Record<'L' | 'R', THREE.Quaternion>>();
    // the turns change the upper arms only, so what holds them stands the same at a key in every turn, for both arms
    const parentAt = (time: number) => {
      let p = parents.get(time); if (!p) { play(first, time); const of = (b: THREE.Bone) => b.parent!.getWorldQuaternion(new THREE.Quaternion()); parents.set(time, p = {L: of(upper.L!), R: of(upper.R!)}); }
      return p;
    };
    for (let turn = 0; turn < TURNS; turn++) {
      const need = overlap(clip); if (need.L <= 1e-4 && need.R <= 1e-4) break;
      const angle = {L: need.L > 1e-4 ? Math.atan2(need.L, need.dropL) : 0, R: need.R > 1e-4 ? -Math.atan2(need.R, need.dropR) : 0};
      clip = turnArms(clip, angle, parentAt, meshQ, fwd);
      turned.L += angle.L; turned.R += angle.R;
    }
    if (clip !== t.gltf.animations[i]) { t.gltf.animations[i] = clip; out.push({clip: name, L: +turned.L.toFixed(4), R: +turned.R.toFixed(4)}); }
  }
  r.mixer.stopAllAction(); r.mixer.uncacheRoot(r.model);
  return out;
}

/** A place's coordinate to the millimetre as a whole number, with zero's two signs apart, for one key per place. */
const millimetres = (v: number) => Math.round(Math.abs(v) * 1000) * 2 + (v < 0 ? 1 : 0);
/** Each joint's matrix from the bind pose to the present pose, one after another. */
export function skinMatrices(mesh: THREE.SkinnedMesh): Float64Array {
  const {bones, boneInverses} = mesh.skeleton, out = new Float64Array(bones.length * 16), one = new THREE.Matrix4();
  for (let b = 0; b < bones.length; b++) out.set(one.multiplyMatrices(bones[b].matrixWorld, boneInverses[b]).elements, b * 16);
  return out;
}
/** Where the given vertices of a skinned mesh are in a pose, x, y, z each, in the mesh's own space. The arithmetic is
 *  SkinnedMesh.getVertexPosition's, step for step, so the numbers are the same; what does not change with the pose (the
 *  bind places, joints and weights) is read once, and each joint's matrix is multiplied once a pose, not once a vertex. */
export function posedPoints(mesh: THREE.SkinnedMesh, vertices: readonly number[]): (matrices: Float64Array) => Float64Array {
  const {position, skinIndex, skinWeight} = mesh.geometry.attributes, n = vertices.length, bind = new Float64Array(n * 4), joints = new Int32Array(n * 4), weights = new Float64Array(n * 4), out = new Float64Array(n * 3), v = new THREE.Vector4();
  vertices.forEach((i, k) => {
    v.set(position.getX(i), position.getY(i), position.getZ(i), 1).applyMatrix4(mesh.bindMatrix).toArray(bind, k * 4);
    for (let c = 0; c < 4; c++) { joints[k * 4 + c] = skinIndex.getComponent(i, c) * 16; weights[k * 4 + c] = skinWeight.getComponent(i, c); }
  });
  const e = mesh.bindMatrixInverse.elements;
  return m => {
    for (let k = 0; k < n; k++) {
      const at = k * 4, bx = bind[at], by = bind[at + 1], bz = bind[at + 2], bw = bind[at + 3]; let x = 0, y = 0, z = 0;
      for (let c = at; c < at + 4; c++) {
        const w = weights[c]; if (w === 0) continue; const j = joints[c];
        x += (m[j] * bx + m[j + 4] * by + m[j + 8] * bz + m[j + 12] * bw) * w;
        y += (m[j + 1] * bx + m[j + 5] * by + m[j + 9] * bz + m[j + 13] * bw) * w;
        z += (m[j + 2] * bx + m[j + 6] * by + m[j + 10] * bz + m[j + 14] * bw) * w;
      }
      const w = 1 / (e[3] * x + e[7] * y + e[11] * z + e[15]);
      out[k * 3] = (e[0] * x + e[4] * y + e[8] * z + e[12]) * w; out[k * 3 + 1] = (e[1] * x + e[5] * y + e[9] * z + e[13]) * w; out[k * 3 + 2] = (e[2] * x + e[6] * y + e[10] * z + e[14]) * w;
    }
    return out;
  };
}

/** A copy of `clip` whose UpperArm rotations each turn by `angle` (radians, about the body's forward axis in mesh space) at
 *  every key, applied in the parent bone's frame as posed at that key, so the arm opens out from the shoulder as a whole. */
function turnArms(clip: THREE.AnimationClip, angle: Record<'L' | 'R', number>, parentAt: (time: number) => Record<'L' | 'R', THREE.Quaternion>, meshQ: THREE.Quaternion, fwd: THREE.Vector3): THREE.AnimationClip {
  const tracks = clip.tracks.map(tr => /^UpperArm[LR]\.quaternion$/.test(tr.name) ? tr.clone() : tr), R = new THREE.Quaternion(), L = new THREE.Quaternion();
  for (const side of ['L', 'R'] as const) {
    if (!angle[side]) continue;
    const k = tracks.findIndex(tr => tr.name === `UpperArm${side}.quaternion`); if (k < 0) continue;
    const tr = tracks[k], vals = tr.values;
    // the turn in world space: about the body's forward axis as the mesh holds it
    const axis = fwd.clone().applyQuaternion(meshQ).normalize(); R.setFromAxisAngle(axis, angle[side]);
    for (let f = 0; f < tr.times.length; f++) {
      const P = parentAt(tr.times[f])[side];
      L.fromArray(vals, f * 4);
      // L' = P⁻¹ · R · P · L: the bone's world rotation turned by R about its own joint
      const out = P.clone().invert().multiply(R).multiply(P).multiply(L).normalize();
      out.toArray(vals as unknown as number[], f * 4);
    }
  }
  return new THREE.AnimationClip(clip.name, clip.duration, tracks);
}
