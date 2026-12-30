import * as THREE from 'three';
import { STROKE_CONTACT } from './stroke-contact.ts';
import { UP, armTo, curlHand, legTo, palm, place, restHand, smooth, turn, type Arm, type Leg, type Spine } from './rig.ts';

// Cosmetic stand-in for an observed exchange. The sampler owns the contact time. An absent time means ready, never an automatic swing.
const REACH = 0.45; // palm to centre of the strings

// Split throat, wrapped handle, contrasting rim and a string bed. Geometry and materials shared across players.
let model: THREE.Group | undefined;
function strokeProp() {
  if (model) return model.clone();
  const group = new THREE.Group();
  const rim = new THREE.MeshStandardMaterial({ color: 0xf24121, roughness: .45 });
  const grip = new THREE.MeshStandardMaterial({ color: 0x182439 });
  const trim = new THREE.MeshStandardMaterial({ color: 0xfff1ca });
  const rod = (start: number, end: number, radius: number, material: THREE.Material, side = 0) => {
    const length = Math.hypot(end - start, side);
    const m = new THREE.Mesh(new THREE.CylinderGeometry(radius, radius, length, 10), material);
    m.rotation.x = Math.atan2(end - start, side);
    m.position.set(0, side / 2, (start + end) / 2);
    group.add(m);
  };
  rod(-.09, .105, .022, grip);
  rod(-.095, -.07, .025, trim);
  rod(.09, .12, .023, trim);
  for (const side of [-1, 1]) rod(.115, REACH - .133, .013, rim, side * .08);
  const a = .167, b = .133;
  const hoop = new THREE.Mesh(new THREE.TorusGeometry(b, .014, 8, 48), rim);
  hoop.scale.x = a / b;
  hoop.rotation.y = Math.PI / 2;
  hoop.position.z = REACH;
  group.add(hoop);
  const lines: number[] = [];
  for (let i = -7; i <= 7; i++) {
    const u = i / 8, v = Math.sqrt(1 - u * u);
    lines.push(0, b * u, REACH - a * v, 0, b * u, REACH + a * v);
    lines.push(0, -b * v, REACH + a * u, 0, b * v, REACH + a * u);
  }
  const strings = new THREE.BufferGeometry();
  strings.setAttribute('position', new THREE.Float32BufferAttribute(lines, 3));
  group.add(new THREE.LineSegments(strings, new THREE.LineBasicMaterial({ color: 0xfff6cb, transparent: true, opacity: .45 })));
  model = group;
  return group.clone();
}

type StrokeRig = {
  spine: Spine;
  holder: THREE.Object3D;
  arms: Arm[];
  legs: Leg[];
  ankle: THREE.Vector3[];
  treads: { sole: number; level: THREE.Quaternion }[];
};

/** Load over the back foot, drive through impact, then wrap up over the opposite shoulder.
 * The two halves of the drive meet with nonzero speed. No root motion or prior-frame state. */
function poseStroke(rig: StrokeRig, prop: THREE.Object3D, seconds?: number) {
  const { spine, holder, arms, legs, ankle, treads } = rig;
  const t = seconds !== undefined && Number.isFinite(seconds) ? seconds : -.55;
  const load = smooth((t + .55) / .32), drive = smooth((t + .23) / .46);
  const recover = smooth((t - .23) / .52);
  // Quadratic through wind-up, contact (drive = 1/2), and finish.
  const curve = (ready: number, back: number, hit: number, finish: number) => {
    const s = drive * 2 - 1;
    const value = hit + s * ((finish - back) / 2 + s * ((finish + back) / 2 - hit));
    return ready + (value - ready) * load * (1 - recover);
  };
  const local = (x: number, y: number, z: number) => holder.localToWorld(new THREE.Vector3(x, y, z));
  const dir = (x: number, y: number, z: number) => new THREE.Vector3(x, y, z).applyQuaternion(holder.quaternion);
  const twist = curve(-.1, -.68, .08, .87), drop = curve(.095, .145, .11, .07);
  const pelvis = spine.body.getWorldPosition(new THREE.Vector3());
  place(spine.body, pelvis.add(dir(curve(-.04, -.05, .02, .015), -drop, curve(0, .052, .015, -.045))));
  turn(spine.abdomen, dir(0, 0, 1), -.21);
  turn(spine.abdomen, UP, twist * .55);
  turn(spine.torso, UP, twist * .45);
  if (spine.head) turn(spine.head, UP, -.86 * twist - .16);
  legs.forEach((leg, i) => {
    const { sole, level } = treads[i], side = leg.side;
    const foot = local(.065 * side, sole, -.245 * side);
    const flat = new THREE.Quaternion().setFromAxisAngle(UP, .18 * side).multiply(holder.quaternion).multiply(level);
    legTo(leg, ankle[i], foot, dir(1, .15, -.32 * side), .995, flat);
  });
  const [x, y, z] = STROKE_CONTACT;
  const strike = local(curve(.36, -.22, x, .29), curve(1.03, .94, y, 1.41), curve(.21, .53, z - REACH, -.17));
  const balance = local(curve(.41, .47, .33, .11), curve(1.19, 1.17, 1.09, .94), curve(-.12, .04, -.4, -.42));
  const targets = arms.map(arm => {
    const right = arm.side < 0, target = right ? strike : balance;
    restHand(arm, 1);
    armTo(arm, target, 1, .97, holder, dir(-.3, -1, -.55 * arm.side));
    curlHand(arm, right ? 1 : .18);
    if (right) {
      prop.position.copy(holder.worldToLocal(palm(arm, new THREE.Vector3())));
      prop.rotation.set(-curve(.72, .34, 0, .9), curve(1.87, -1.06, 0, 2.42), 0, 'YXZ');
      prop.visible = true;
      prop.updateMatrixWorld(true);
    }
    return target;
  });
  return { targets, bent: { drop, bend: .21 } };
}

type Player = {
  stroke?: { seconds?: number }; strokeProp?: THREE.Group; spine?: Spine; arms: Arm[]; legs: Leg[]; ankle: THREE.Vector3[];
  pedals?: unknown; game?: unknown; heldArmOwner?: unknown; handActuator?: unknown; pointAim?: unknown; prevReach?: { length: number };
};

/** Whoever stands ready for the ball or strikes it, drawn (humans.ts); undefined where something else has the arms. */
export function drawStroke<V extends Player>(v: V, holder: THREE.Object3D, treadOf: (v: V, leg: number) => { sole: number; level: THREE.Quaternion }) {
  if (v.pedals || v.game || v.heldArmOwner || v.handActuator || v.pointAim || v.prevReach?.length || !v.spine || v.arms.length !== 2 || v.legs.length !== 2) return undefined;
  holder.updateMatrixWorld(true);
  if (!v.strokeProp) holder.add(v.strokeProp = strokeProp());
  return poseStroke({ holder, spine: v.spine, arms: v.arms, legs: v.legs, ankle: v.ankle, treads: v.legs.map((_, i) => treadOf(v, i)) }, v.strokeProp, v.stroke!.seconds);
}
