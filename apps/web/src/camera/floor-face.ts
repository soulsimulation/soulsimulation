// #10938: where the face of who has the floor is filmed from, and a few who sit or stand close together as a whole. The planner looks for a Soul's place
// out of doors, from five to eight metres and at a standing head's height: of people round a table that was a back, a profile, or the head of
// whoever sits opposite. Here the place is near and in front, between two heads or well over them, and stands for the whole shot.
// Plain geometry; the caller says what is clear in the drawn scene.
type Vec3 = [number, number, number];
export type FacePose = { eye: Vec3; look: Vec3; fov: number };
/** `yaw`: the way it faces, from +x towards +z (radians). `sits`: how high its face and the top of its head are. */
export type FaceBody = { id: string; p: readonly number[]; yaw: number; sits: boolean };
/** What is filmed: `on` its face (one), or all of `bodies` that are in it (a whole); `others` may stand in the way. `was`: the place before it, and who was filmed from there. */
export type FaceAsk = { on: FaceBody[]; others: FaceBody[]; was: { eye: Vec3; id: string; p: readonly number[] } | null; took: (eye: Vec3) => void };

const DEG = Math.PI / 180;
/** `sides`: degrees from straight before it; `far`: metres away; `rise`: the lens over the face; `tall`: how much of it the picture shows (m), its face in the
 *  upper third; `wide`, `over`: a line to a face passes so far beside another head, or over it. */
export const FACE = { sides: [28, -28, 18, -18, 40, -40, 55, -55, 0], far: [3.2, 2.5, 4.2], rise: [.2, .5, .9, 1.4], tall: 1.7, low: .33, wide: .36, over: .08, room: .9,
  /** (seen in films of a card table: the top of a seated head is at 1.5 m) */
  sits: { face: 1.25, top: 1.52 }, stands: { face: 1.58, top: 1.85 } } as const;
/** A whole of at most `most` people within `reach` metres of their middle. */
export const WHOLE = { most: 6, reach: 2.6, fov: 38, fill: .8, pitch: [18, 26, 36], bearings: 24, turn: 80 * DEG } as const;

const faceY = (b: FaceBody) => b.p[1]! + (b.sits ? FACE.sits : FACE.stands).face, topY = (b: FaceBody) => b.p[1]! + (b.sits ? FACE.sits : FACE.stands).top;
const wrap = (a: number) => Math.atan2(Math.sin(a), Math.cos(a));
/** Whether another's head is in the way of the line from `eye` to the face of `b`. */
export function hidden(eye: readonly number[], b: FaceBody, others: readonly FaceBody[]): boolean {
  const dx = b.p[0]! - eye[0]!, dz = b.p[2]! - eye[2]!, l = dx * dx + dz * dz || 1;
  return others.some((o) => {
    if (o.id === b.id) return false;
    const u = ((o.p[0]! - eye[0]!) * dx + (o.p[2]! - eye[2]!) * dz) / l; if (u <= 0 || u >= .97) return false;
    return Math.hypot(eye[0]! + dx * u - o.p[0]!, eye[2]! + dz * u - o.p[2]!) < FACE.wide && eye[1]! + (faceY(b) - eye[1]!) * u < topY(o) + FACE.over;
  });
}
const crowds = (eye: readonly number[], all: readonly FaceBody[]) => all.some((o) => Math.hypot(eye[0]! - o.p[0]!, eye[2]! - o.p[2]!) < FACE.room && eye[1]! < topY(o) + .6);
type Place = FacePose & { cost: number };

/** The places one face is filmed from, the best first: each sees it, by the heads round it. */
export function facePlaces(a: FaceAsk): Place[] {
  const b = a.on[0]!, y = faceY(b), out: Place[] = [], was = a.was;
  // (two who face each other keep their sides of the picture: the camera stays on its side of the line between them)
  const side = (e: readonly number[]) => (was ? (b.p[0]! - was.p[0]!) * (e[2]! - was.p[2]!) - (b.p[2]! - was.p[2]!) * (e[0]! - was.p[0]!) : 0);
  for (const far of FACE.far) for (const turn of FACE.sides) for (const rise of FACE.rise) {
    const at = b.yaw + turn * DEG, eye: Vec3 = [b.p[0]! + Math.cos(at) * far, y + rise, b.p[2]! + Math.sin(at) * far];
    if (crowds(eye, a.others) || hidden(eye, b, a.others)) continue;
    const again = was && was.id === b.id ? Math.abs(wrap(at - Math.atan2(was.eye[2] - b.p[2]!, was.eye[0] - b.p[0]!))) < 40 * DEG : was && side(eye) * side(was.eye) < 0;
    out.push({ eye, look: [b.p[0]!, y - FACE.low, b.p[2]!], fov: 2 * Math.atan(FACE.tall / 2 / far) / DEG, cost: Math.abs(Math.abs(turn) - 28) / 60 + rise * .35 + Math.abs(far - 3.2) * .2 + (again ? .35 : 0) });
  }
  return out.sort((p, q) => p.cost - q.cost);
}
/** The places a few who are close together are filmed from: the most of their faces first, `on[0]`'s, who has it, counting twice. */
export function wholePlaces(a: FaceAsk, aspect: number): Place[] {
  const on = a.on, n = on.length, x = on.reduce((s, b) => s + b.p[0]!, 0) / n, z = on.reduce((s, b) => s + b.p[2]!, 0) / n, y = on.reduce((s, b) => s + faceY(b), 0) / n - .35;
  const r = Math.max(...on.map((b) => Math.hypot(b.p[0]! - x, b.p[2]! - z))) + .45, far = Math.max(3.4, r / Math.min(1, aspect) / WHOLE.fill / Math.tan(WHOLE.fov * DEG / 2)), out: Place[] = [];
  for (let i = 0; i < WHOLE.bearings; i++) for (const pitch of WHOLE.pitch) {
    const at = i * 2 * Math.PI / WHOLE.bearings, flat = far * Math.cos(pitch * DEG), eye: Vec3 = [x + Math.cos(at) * flat, y + far * Math.sin(pitch * DEG), z + Math.sin(at) * flat];
    if (crowds(eye, [...on, ...a.others])) continue;
    const seen = on.reduce((s, b, k) => s + (Math.abs(wrap(Math.atan2(eye[2] - b.p[2]!, eye[0] - b.p[0]!) - b.yaw)) < WHOLE.turn && !hidden(eye, b, a.others) ? k ? 1 : 2 : 0), 0);
    if (seen) out.push({ eye, look: [x, y, z], fov: WHOLE.fov, cost: pitch / 60 - seen });
  }
  return out.sort((p, q) => p.cost - q.cost);
}
/** The first of them with room for the lens and nothing of the drawn scene before the face (the faces, of a whole). */
export function facePose(a: FaceAsk, aspect: number, clear: (eye: Vec3, as: FacePose) => boolean, reach: (eye: Vec3, to: Vec3) => number): FacePose | null {
  const whole = a.on.length > 1, sees = (eye: Vec3, b: FaceBody, down: number) => { const q: Vec3 = [b.p[0]!, faceY(b) - down, b.p[2]!]; return reach(eye, q) >= Math.hypot(q[0] - eye[0], q[1] - eye[1], q[2] - eye[2]) - .3; };
  let left = 24;
  for (const q of whole ? wholePlaces(a, aspect) : facePlaces(a)) {
    if (!left--) break;
    if (!(whole ? a.on.every((b) => sees(q.eye, b, 0)) : sees(q.eye, a.on[0]!, 0) && sees(q.eye, a.on[0]!, .22)) || !clear(q.eye, q)) continue;
    a.took(q.eye); return { eye: q.eye, look: q.look, fov: q.fov };
  }
  return null;
}
