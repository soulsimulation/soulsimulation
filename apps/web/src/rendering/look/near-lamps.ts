// The few lamps nearest the camera, in a fixed number of places (#9601). A place never jumps from one lamp to another: its
// light fades out, the place moves, and it fades in there. Pure arithmetic: no three.js, no scene.
export type Lamp = { x: number; y: number; z: number; weight: number };
export type LampPlace = {
  x: number; y: number; z: number;
  /** The lamp's weight times how far it has faded in. */
  strength: number;
};
type Place = LampPlace & { lamp: Lamp | null; weight: number; level: number };

/** Seconds for a light to come or go, and for a place to close two thirds of the way to a lamp that drifted. */
const FADE_S = 0.7, FOLLOW_S = 0.5;
/** A lamp that has a place keeps it until another counts this many times more: two lamps at one distance do not take turns. */
const KEEP = 1.4;

export class NearLamps {
  /** As many as were asked for, always the same objects. */
  readonly places: readonly LampPlace[];
  private readonly held: Place[];
  private lamps: readonly Lamp[] = [];
  private readonly wanted: (Lamp | null)[];
  private readonly score: number[];
  constructor(count: number) {
    this.places = this.held = Array.from({ length: count }, () => ({ x: 0, y: 0, z: 0, strength: 0, lamp: null, weight: 0, level: 0 }));
    this.wanted = Array.from({ length: count }, () => null); this.score = Array.from({ length: count }, () => 0);
  }
  /** The lamps as they now stand. A held lamp is the new one nearest to it, within `same` metres; none: it has gone. */
  follow(lamps: readonly Lamp[], same: number) {
    this.lamps = lamps;
    const taken = new Set<Lamp>();
    for (const p of this.held) {
      if (!p.lamp) continue;
      let best: Lamp | null = null, least = same * same;
      for (const l of lamps) { const d = (l.x - p.x) ** 2 + (l.y - p.y) ** 2 + (l.z - p.z) ** 2; if (d <= least && !taken.has(l)) { least = d; best = l; } }
      if (best) taken.add(best);
      p.lamp = best;
    }
  }
  /** Once a frame. `at`: the point the lamps should be near; `dt` seconds, Infinity: be there at once. */
  step(at: { x: number; y: number; z: number }, dt: number) {
    const { held, wanted, score } = this, n = held.length, now = dt === Infinity;
    wanted.fill(null); score.fill(0);
    for (const l of this.lamps) {
      let s = l.weight / ((l.x - at.x) ** 2 + (l.y - at.y) ** 2 + (l.z - at.z) ** 2 + 4);
      if (!now) for (const p of held) if (p.lamp === l) { s *= KEEP; break; }
      if (!(s > score[n - 1])) continue;
      let i = n - 1; for (; i > 0 && s > score[i - 1]; i--) { score[i] = score[i - 1]; wanted[i] = wanted[i - 1]; }
      score[i] = s; wanted[i] = l;
    }
    for (const p of held) {
      const i = p.lamp ? wanted.indexOf(p.lamp) : -1;
      if (i >= 0) {
        const l = wanted[i]!, k = 1 - Math.exp(-dt / FOLLOW_S);
        wanted[i] = null; // has its place
        p.x += (l.x - p.x) * k; p.y += (l.y - p.y) * k; p.z += (l.z - p.z) * k; p.weight += (l.weight - p.weight) * k;
        p.level = Math.min(1, p.level + dt / FADE_S);
      } else if ((p.level = Math.max(0, p.level - dt / FADE_S)) === 0) p.lamp = null;
    }
    for (const p of held) {
      if (!p.lamp && p.level === 0) {
        const i = wanted.findIndex((l) => l !== null), l = i < 0 ? null : wanted[i]!;
        if (l) { wanted[i] = null; p.lamp = l; p.x = l.x; p.y = l.y; p.z = l.z; p.weight = l.weight; if (now) p.level = 1; }
      }
      p.strength = p.weight * p.level * p.level * (3 - 2 * p.level);
    }
  }
}
