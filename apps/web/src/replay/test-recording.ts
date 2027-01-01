// For tests: the recording of one person whom the test moves tick by tick, as the old engine's recorder wrote it (mars-take/4).
// The recordings that the old engine made of the same scripts were compared with these when it was deleted (#12300): the same
// tracks, changes, entities and ticks.
import { hashOf } from '../../../../packages/protocol/src/hash.ts';
import { ANG_Q, POS_Q, TAKE_SCHEMA, type ChangeEvent, type PoseSample, type Take } from './take/types.ts';

/** What a script sets on the person; undefined takes the field away. */
export type RecordedPerson = {
  activity: string; hands?: { left?: readonly number[]; right?: readonly number[] };
  baseActivity?: string; seatHeight?: number; instrument?: string;
};
const FIELDS = ['activity', 'level', 'hands', 'baseActivity', 'seatHeight', 'instrument'] as const;
type Moment = { pose: PoseSample; fields: Record<string, unknown> };
const q = (v: number, by: number) => Math.round(v * by);

export class PersonRecording {
  readonly person: RecordedPerson = { activity: 'idle' };
  readonly pose: { p: [number, number, number]; yaw: number };
  private readonly moments: Moment[] = [];
  private cutAt = 0;
  private readonly name: string;
  private readonly id: string;

  constructor(name: string, id: string, x = 0, z = 0, yaw = 0, first: Partial<RecordedPerson> = {}) {
    this.name = name; this.id = id; this.pose = { p: [x, 0, z], yaw };
    Object.assign(this.person, first);
    this.moments.push(this.now());
  }
  get tick() { return this.moments.length - 1; }
  /** One tick passes: what the test set since the last one is in the recording at this tick. */
  step() { this.moments.push(this.now()); }
  /** Waves or not, as the old engine's pose of a wave set it. */
  waves(on: boolean) {
    this.person.activity = on ? 'wave' : 'idle';
    if (on) this.person.baseActivity = 'idle'; else delete this.person.baseActivity;
  }
  /** The recording of all ticks until now. */
  whole(): Take { return this.between(0, this.tick); }
  /** The recording of the ticks since the last part, as a live stream's parts come. */
  part(): Take { const from = this.cutAt; this.cutAt = this.tick; return this.between(from, this.tick); }

  private now(): Moment {
    const { p, yaw } = this.pose, h = this.person.hands, mm = (v?: readonly number[]) => v?.map((n) => q(n, POS_Q));
    return { pose: [this.tick + 1, q(p[0], POS_Q), q(p[1], POS_Q), q(p[2], POS_Q), q(yaw, ANG_Q)],
      fields: structuredClone({ ...this.person, level: 0, hands: h && { ...(h.left && { left: mm(h.left) }), ...(h.right && { right: mm(h.right) }) } }) };
  }
  private between(from: number, to: number): Take {
    const { id } = this, at = this.moments.slice(from, to + 1), changes: ChangeEvent[] = [[0, id, 'present', true]];
    at.forEach((m, t) => { for (const f of FIELDS) {
      const v = m.fields[f], was = t ? at[t - 1].fields[f] : undefined;
      if (JSON.stringify(v) !== JSON.stringify(was)) changes.push([t, id, f, v ?? null]);
    } });
    // a sample that the line between its neighbours gives is left out, and so is standing still at the end
    const samples = at.map((m, t): PoseSample => [t, m.pose[1], m.pose[2], m.pose[3], m.pose[4]]);
    const same = (a: PoseSample, b: PoseSample) => [1, 2, 3, 4].every((i) => a[i] === b[i]);
    const track = samples.filter((s, t) => t === 0 || (t === samples.length - 1 ? !same(s, samples[t - 1])
      : [1, 2, 3, 4].some((i) => samples[t + 1][i] - s[i] !== s[i] - samples[t - 1][i])));
    const entity = (m: Moment) => {
      const { hands: _, ...fields } = m.fields, [, x, y, z, yaw] = m.pose;
      return { id, def: 'human', kind: 'human' as const, pose: { p: [x / POS_Q, y / POS_Q, z / POS_Q], yaw: yaw / ANG_Q }, human: JSON.parse(JSON.stringify(fields)) };
    };
    const state = (tick: number) => ({ schema: 'mars-world/1', base: { campus: this.name, staticHash: hashOf(this.name) }, tick,
      entities: { [id]: entity(this.moments[tick]) }, regions: {}, env: {}, inventory: 'finite', rng: [0, 0, 0, 0] });
    const take = { schema: TAKE_SCHEMA, baselineStateHash: hashOf(state(from)), rulesVersion: this.name, dt: 0.05, startTick: from, ticks: to - from,
      keyframeEvery: 20, tracks: { [id]: track }, changes, events: [], finalStateHash: hashOf(state(to)), finalState: state(to),
      entities0: { [id]: entity(at[0]) }, removed: [] };
    return { ...take, id: hashOf(take).slice(0, 24) } as unknown as Take;
  }
}
