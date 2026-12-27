// #11506: the page shows an edit a moment after the world took it. An edit made in that moment from what the page shows
// would take the last one back: a turn right after a move carried the old spot, and a second press of a turn asked for the
// same turn again. So where a thing stands is taken from here: as the world last took it, until the page shows that.
import type { BuildNode } from '../v2-engine/creator-build.ts';
import type { Op } from '../v2-engine/creator-socket.ts';

type Nodes = ReadonlyMap<string, BuildNode>;
type Known = { node: BuildNode; shown: Set<string>; until: number };
/** So long at most the page is behind: later, what it shows is what there is. */
const BEHIND_MS = 5000;
const UNTURNED: NonNullable<BuildNode['rot']> = [1 << 30, 0, 0, 0];
const stand = (n: BuildNode | undefined) => (n ? `${n.parent} ${n.pos} ${n.rot}` : 'not there');

export class AsAsked {
  private readonly things = new Map<string, Known>();
  private readonly now: () => number;
  constructor(now: () => number = () => performance.now()) { this.now = now; }

  /** The world took `op`: a move, or a place whose thing is `id` from now on. */
  took(nodes: Nodes, op: Op, id?: string): void {
    if (op.op === 'remove') { this.things.delete(op.node); return; }
    if (op.op !== 'move' && op.op !== 'place') return; // nothing it moves
    const of = op.op === 'move' ? op.node : id; if (!of) return;
    const was = this.over(nodes).get(of), at: [number, number, number] = [op.at.x, op.at.y, op.at.z];
    const node: BuildNode | null = op.op === 'place' ? { id: of, kind: op.kind, parent: op.parent, pos: at, rot: [...UNTURNED] } : was ? { ...was, pos: at, rot: op.rot ?? was.rot } : null;
    if (!node) return;
    // what the page may still show on its way here: how the thing stood, and each stand asked for since
    const shown = this.things.get(of)?.shown ?? new Set([stand(nodes.get(of))]); shown.add(stand(was));
    this.things.set(of, { node, shown, until: this.now() + BEHIND_MS });
  }
  /** Something else was done, an undo say: from now on the page's word counts again. */
  forget(): void { this.things.clear(); }

  /** The world's things, each where it stands as last asked for. The page's own word comes back as soon as it shows that stand, or one
   *  nobody asked for here (the world settled it, or another hand moved it). */
  over(nodes: Nodes): Nodes {
    let out: Map<string, BuildNode> | null = null;
    for (const [id, k] of this.things) {
      const now = nodes.get(id), s = stand(now);
      if (this.now() > k.until || s === stand(k.node) || !k.shown.has(s)) { this.things.delete(id); continue; }
      (out ??= new Map(nodes)).set(id, now ? { ...now, pos: k.node.pos, rot: k.node.rot } : k.node);
    }
    return out ?? nodes;
  }
}

/** Presses of a turn, summed until they can go as one edit: while a key or a button is held, and while the world still answers. */
export class Turns {
  private want: { id: string; yaw: number } | null = null; private held = false; private going = false;
  private readonly send: (id: string, yaw: number) => Promise<unknown>; private readonly free: () => boolean;
  constructor(send: (id: string, yaw: number) => Promise<unknown>, free: () => boolean = () => true) { this.send = send; this.free = free; }
  /** What is still to be asked for: the box shows it. */
  get waiting(): { id: string; yaw: number } | null { return this.want; }
  step(id: string, yaw: number, held = false): void {
    this.held = held; this.want = { id, yaw: (this.want?.id === id ? this.want.yaw : 0) + yaw }; this.go();
  }
  letGo(): void { this.held = false; this.go(); }
  /** Asks for what is waiting, if nothing holds it back; to be called again when the page is free. */
  go(): void {
    if (!this.want || this.held || this.going || !this.free()) return;
    const { id, yaw } = this.want; this.want = null;
    if (Math.abs(Math.sin(yaw / 2)) < 1e-6) return; // once round, or there and back
    this.going = true; void this.send(id, yaw).catch(() => null).then((took) => { this.going = false; if (!took) this.want = null; this.go(); });
  }
  forget(): void { this.want = null; this.held = false; }
}
