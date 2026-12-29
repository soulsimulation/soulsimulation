// The live copy's nodes by id, which also keeps what stands in or on each: what a body holds is then found from the body down,
// and not by going from every thing in the world up to whatever carries it (bridge.ts observeHeld, with each part).
import { isBody } from './world-state.ts';
import type { NodeRec } from './source/source.ts';

/** How many frames may lie between a thing and the body that has it (a loop of frames never ends otherwise). */
const DEEP = 32;

export class NodeTree extends Map<string, NodeRec> {
  /** By a frame's id, the nodes whose record names it, whether or not the frame itself is in the copy. */
  private readonly within = new Map<string, Set<string>>();

  override set(id: string, n: NodeRec): this {
    const was = this.get(id)?.parent ?? null, now = n.parent ?? null;
    if (was !== now) {
      this.leave(id, was);
      if (now !== null) { const there = this.within.get(now); if (there) there.add(id); else this.within.set(now, new Set([id])); }
    }
    return super.set(id, n);
  }

  override delete(id: string): boolean {
    this.leave(id, this.get(id)?.parent ?? null);
    return super.delete(id);
  }

  override clear(): void { this.within.clear(); super.clear(); }

  /** The nodes that stand in or on `frame` itself. */
  *childrenOf(frame: string | null): IterableIterator<NodeRec> { for (const id of frame === null ? [] : this.within.get(frame) ?? []) yield this.get(id)!; }

  /** Every thing that body `id` has: in its hands, in or on what it holds, and so on. What another body on it has is that one's. */
  carriedBy(id: string): NodeRec[] {
    const body = this.get(id), out: NodeRec[] = [];
    if (!body || !isBody(body)) return out;
    let frames = [id];
    for (let deep = 0; frames.length && deep <= DEEP; deep++) {
      const next: string[] = [];
      for (const f of frames) for (const c of this.within.get(f) ?? []) {
        const n = this.get(c)!;
        if (isBody(n)) continue;
        out.push(n); next.push(c);
      }
      frames = next;
    }
    return out;
  }

  private leave(id: string, frame: string | null): void {
    const there = frame === null ? undefined : this.within.get(frame);
    if (there?.delete(id) && !there.size) this.within.delete(frame!);
  }
}
