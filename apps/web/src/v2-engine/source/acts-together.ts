// #12191: who does something together, by the world's own word. A joint act (a hug, a dance, a round of a creator's own, a load two
// carry) is a node with its members (field 4) and whether it has started (field 2: 2); one whose members stand in pairs says who is
// whose partner (field 5). A thing with roles (a card table, a band) names who has them by its kind's own links. No act and no thing
// is known here by its name. The bridge records it as parts arrive, so a look back has it as the live page does (a thing's roles only
// where the look back has its links: whoever plays it).
import { nativeId, type CrewMember } from './carry-fields.ts';

/** From `at` (world µs) on a body is in the act `of`, or in none. Two who are partners in it have a word of their own. */
export type Joined = { at: number; of: string | null };
type Act = { id: string; kind: string; fields?: Readonly<Record<number, unknown>>; crewMembers?: readonly CrewMember[]; crewPairs?: readonly (readonly (string | null)[])[]; links?: readonly [string, string][]; players?: readonly string[] };
const own = (link: string) => !link.startsWith('souls:');

/** Who is whose partner in an activity whose members stand in pairs (native field 5, `replica::activity::F_PAIRS`): each pair's two bodies,
 *  null for a free place. Anything but whole pairs says nothing (an older crew has a number of holders there). */
export function crewPairs(v: unknown): (string | null)[][] | undefined {
  if (!Array.isArray(v) || !v.length) return undefined;
  try { return v.map((pair) => { if (!Array.isArray(pair) || pair.length !== 2) throw Error('pair'); return pair.map((id) => (Array.isArray(id) ? nativeId(id) : null)); }); } catch { return undefined; }
}

/** The names of the roles a kind's entry gives, in a creator's own whole entry and in the build's short copy of the library's (vite.config.ts). */
export const rolesIn = (entry: { roles?: unknown }): string[] => Object.keys((entry.roles ?? {}) as object);

export class Together {
  private readonly acts = new Map<string, Act>();
  private readonly roles = new Map<string, ReadonlySet<string>>();
  /** A kind's own record, as the page has it. */
  private readonly entryOf: (kind: string) => Uint8Array | undefined;
  constructor(entryOf: (kind: string) => Uint8Array | undefined) { this.entryOf = entryOf; }
  /** (A talk is judged by its lines, not by who is in it.) A kind's record may come anew: its roles are read again. */
  see(n: Act & { defines?: string }): void {
    if (n.defines) this.roles.delete(n.defines);
    if (n.crewMembers && n.kind.split('@')[0] !== 'souls:conversation' || n.players?.length || n.links?.some(([type]) => own(type))) this.acts.set(n.id, n); else this.acts.delete(n.id);
  }
  gone(id: string): void { this.acts.delete(id); }
  /** The names of the roles a kind's entry gives; asked for until the entry is there (it can come after the thing). */
  private rolesOf(kind: string): ReadonlySet<string> | undefined {
    let roles = this.roles.get(kind); const bytes = roles ? undefined : this.entryOf(kind); if (!bytes) return roles;
    try { roles = new Set(rolesIn(JSON.parse(new TextDecoder().decode(bytes)))); } catch { roles = new Set(); /* a malformed entry has none */ }
    this.roles.set(kind, roles); return roles;
  }
  /** What each body is in from `at` on; an act comes before a thing's role (who hugs at the card table hugs). */
  observe(at: number, tracks: ReadonlyMap<string, { node: { soul?: string | null } | null; joined?: Joined[] }>): void {
    const now = new Map<string, string>(), say = (bodies: readonly string[], word: string) => { if (new Set(bodies).size > 1) for (const b of bodies) now.set(b, word); };
    for (const n of this.acts.values()) if (!n.crewMembers) {
      const has = n.links?.some(([type]) => own(type)) ? this.rolesOf(n.kind) : undefined;
      say([...(n.links ?? []).flatMap(([type, end]) => (own(type) && has?.has(type.slice(type.indexOf(':') + 1).split('@')[0]) ? [end] : [])), ...(n.players ?? [])], n.id);
    }
    for (const n of this.acts.values()) if (n.crewMembers && n.fields?.[2] === 2) {
      if (n.crewPairs) n.crewPairs.forEach((pair, k) => { if (pair.every((b) => b !== null)) say(pair as string[], `${n.id}#${k}`); });
      else say(n.crewMembers.map((m) => m.body), n.id);
    }
    for (const [id, t] of tracks) {
      // (a kind's link may name the Soul, not the body)
      const of = now.get(id) ?? now.get(t.node?.soul?.replace(/^soul-(\w+)-(\d+)$/, '$1.$2') ?? '') ?? null;
      if ((t.joined?.at(-1)?.of ?? null) !== of) (t.joined ??= []).push({ at, of });
    }
  }
  /** Keeps the last word before `cut` and what came after it. */
  forget(joined: Joined[] | undefined, cut: number): void { while (joined && joined.length > 1 && joined[1].at < cut) joined.shift(); }
}

export function joinedAt(joined: readonly Joined[] | undefined, t: number): string | null {
  let of: string | null = null;
  for (const j of joined ?? []) { if (j.at > t) break; of = j.of; }
  return of;
}
