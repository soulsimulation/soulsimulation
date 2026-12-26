// #10946: Broadcast's scenes as channels. Left and right (or a sideways swipe) go to the scene before or after and stay
// there; the camera goes on covering it with its usual shots until the viewer goes on, or back to automatic.
// - `groupScenes`: who belongs together, from the director's own candidates (WorldDirector.ts); every Soul is in one scene.
// - `SceneBook`: a scene stays the same scene while people join and leave, and until it has been gone for a moment.
// - `Channels`: the order the arrows walk (touch/soul-swipe.ts keeps it), the scene stayed on, its end and the count back.
// WorldBroadcast.ts tells `channels` what goes on, only while the page shows the line (SceneLine.tsx). No page, no three.js,
// no clock of its own.
import { activityScore, type DirectorBody, type SubjectChoice } from './WorldDirector.ts';
import type { SceneFacts, SceneName } from './scene-names.ts';
import { SoulSwipe } from './touch/soul-swipe.ts';

/** `rank`: 0 several Souls, 1 one doing something, 2 one idle. */
export type SceneGroup = { key: string; members: string[]; lead: string; rank: 0 | 1 | 2; choice: SubjectChoice };
const NEAR = 3.2;
/** What goes on, from the director's candidates, best first: a shared activity before the talk within it; Souls near one another
 *  are one scene when they do something (as in the director's own shots), and whoever stands idle is a scene of their own. */
export function groupScenes(candidates: readonly SubjectChoice[], bodies: readonly DirectorBody[]): SceneGroup[] {
  const byId = new Map(bodies.map((b) => [b.id, b])), taken = new Set<string>(), out: SceneGroup[] = [];
  const does = (id: string) => activityScore(byId.get(id)?.activity).score >= 2.5;
  const shared = (c: SubjectChoice) => Number(c.story?.kind === 'activity');
  for (const c of [...candidates].sort((a, b) => shared(b) - shared(a))) {
    if (c.story && c.story.kind !== 'activity') continue;
    const near = /^(soul|group):/.test(c.key), rides = c.key.startsWith('ride:'), p = byId.get(c.focus)?.p;
    const all = rides && p ? [c.focus, ...bodies.filter((b) => b.id !== c.focus && b.riding && Math.hypot(b.p[0]! - p[0]!, b.p[2]! - p[2]!) < NEAR).map((b) => b.id)]
      : near ? c.members.filter((id) => id === c.focus || (does(id) && does(c.focus))) : c.story?.members ?? c.members;
    const members = all.filter((id) => byId.has(id) && !taken.has(id));
    if (!members.length || (near && taken.has(c.focus))) continue;
    members.forEach((id) => taken.add(id));
    const lead = members.includes(c.focus) ? c.focus : members[0]!;
    const idle = near && /^(idle|resting|company|sleeping|group)$/.test(c.label) && !/walk|run|swim|tread/.test(byId.get(lead)?.activity ?? '') && (activityScore(byId.get(lead)?.activity).score <= 2.5);
    out.push({ key: c.key, members, lead, rank: members.length > 1 ? 0 : idle ? 2 : 1, choice: c });
  }
  return out;
}

export type Scene = SceneGroup & { id: string; first: string[]; born: number; place: readonly number[];
  /** When it was last there; what it is called, and the facts that were read last (a name changes with what goes on). */
  seen: number; gone: boolean; facts: SceneFacts; name: SceneName;
  /** Since when somebody has been with one who was alone. */
  withOthers: number | null; other: { sig: string; since: number } | null };
/** Seconds a scene may be missing before it has ended (people pass, a seat changes), and is remembered after that. */
export const SCENE_GRACE = 4, SCENE_KEPT = 20, NAME_HOLDS = 2, JOINED_AFTER = 6;
/** A thread or a published activity is one and the same however many of its people change. */
const named = (key: string) => /^(activity|conversation):/.test(key);

/** #10946: whether a scene is still going on. The page only knows that its people are no longer found together; the real
 *  starts and ends (`Happenings.over` of camera/happenings.ts, #10957) replace this line. */
export const stillOn = (s: Pick<Scene, 'seen'>, now: number): boolean => now - s.seen < SCENE_GRACE;

export class SceneBook {
  private list: Scene[] = []; private next = 0;
  clear() { this.list = []; }
  get(id: string | null): Scene | null { return this.list.find((s) => s.id === id) ?? null; }
  /** The scenes going on, in the order they are shown: several Souls, one doing something, one idle; the oldest first. */
  on(now: number): Scene[] {
    const there = this.list.filter((s) => stillOn(s, now)), wait = there.filter((s) => s.seen < now);
    // (its people come apart: while it may still go on, each of them is in it, and not once more on their own)
    return there.filter((s) => !wait.some((o) => o !== s && s.born > o.seen && s.members.every((id) => o.members.includes(id)))).sort((a, b) => a.rank - b.rank || a.born - b.born || Number(a.id) - Number(b.id));
  }
  /** The scene that all of a scene's people are in now, when they joined others. */
  joined(s: Scene, now: number): Scene | null {
    return this.list.find((o) => o !== s && o.seen === now && o.members.length > s.members.length && s.members.every((id) => o.members.includes(id))) ?? null;
  }
  /** How much a group found now is the scene `s` of before: 0 not at all. Its first people count most, then those last there. */
  private fit(s: Scene, g: SceneGroup, at: (id: string) => readonly number[] | undefined, stay: string | null): number {
    const has = (ids: readonly string[]) => ids.filter((id) => g.members.includes(id)).length;
    const first = has(s.first), last = has(s.members), same = named(g.key) && g.key === s.key;
    if (!last && !same) return 0;
    const several = s.first.length > 1;
    if (several && g.members.length < 2 && !same) {
      // (one is left: the scene goes on while that one still does the same in the same place)
      const p = at(g.members[0]!);
      if (g.rank === 2 || g.choice.label !== s.choice.label || !p || Math.hypot(p[0]! - s.place[0]!, p[2]! - s.place[2]!) > 4) return 0;
    } else if (several && last < 2 && !same) return 0;
    return 4 * first + 2 * last + Number(same) + (s.id === stay ? .5 : 0) - Number(s.gone) * .25;
  }
  update(groups: readonly SceneGroup[], now: number, at: (id: string) => readonly number[] | undefined, read: (members: readonly string[], g: SceneGroup) => { facts: SceneFacts; name: SceneName }, stay: string | null = null): Scene[] {
    const pairs = this.list.flatMap((s) => groups.map((g) => ({ s, g, fit: this.fit(s, g, at, stay) }))).filter((x) => x.fit > 0).sort((a, b) => b.fit - a.fit || a.s.born - b.s.born);
    const used = new Set<Scene>(), found = new Set<SceneGroup>();
    for (const { s, g } of pairs) {
      if (used.has(s) || found.has(g)) continue;
      used.add(s); found.add(g);
      const members = [...s.members.filter((id) => g.members.includes(id)), ...g.members.filter((id) => !s.members.includes(id))];
      // (one alone who is joined for more than a high five becomes a scene of several: those are its first people)
      if (s.first.length > 1 || members.length < 2) s.withOthers = null;
      else if (now - (s.withOthers ??= now) >= JOINED_AFTER) { s.first = members; s.withOthers = null; }
      Object.assign(s, { ...g, members, seen: now, gone: false, place: at(g.lead) ?? s.place });
      const told = read(members, g);
      const unknown = !s.facts.people.some((p) => p.name) && told.facts.people.some((p) => p.name);
      s.facts = told.facts;
      const lost = unknown || s.name.by.some((id) => !members.includes(id)), changed = told.name.sig !== s.name.sig;
      s.other = changed ? (s.other?.sig === told.name.sig ? s.other : { sig: told.name.sig, since: now }) : null;
      if (lost || (changed && now - s.other!.since >= NAME_HOLDS)) { s.name = told.name; s.other = null; }
      else if (!changed) s.name = { ...s.name, detail: told.name.name === s.name.name ? told.name.detail : s.name.detail };
    }
    for (const g of groups) if (!found.has(g)) this.list.push({ ...g, id: String(++this.next), first: [...g.members], born: now, place: at(g.lead) ?? [0, 0, 0], seen: now, gone: false, withOthers: null, other: null, ...read(g.members, g) });
    for (const s of this.list) if (!stillOn(s, now)) s.gone = true;
    this.list = this.list.filter((s) => now - s.seen < SCENE_KEPT || s.id === stay);
    return this.on(now);
  }
}

/** A scene as the line shows it. */
export type SceneRow = { id: string; name: string; detail: string; mine: boolean; idle: boolean; ended: boolean };
/** `on`: the scene stayed on, null while Broadcast chooses; `lit`: the scene in the picture; `ended`: seconds until automatic,
 *  once the scene stayed on has ended; `at`: its place in the list, from 1; `presses` counts what the viewer asked for. */
export type SceneList = { rows: readonly SceneRow[]; count: number; on: SceneRow | null; lit: string | null; at: number; ended: number | null; nobody: boolean; presses: number };
export const BACK_AFTER_MS = 8_000;
const NONE: SceneList = { rows: [], count: 0, on: null, lit: null, at: 0, ended: null, nobody: false, presses: 0 };

export class Channels {
  private readonly swipe = new SoulSwipe();
  private readonly hears = new Set<() => void>();
  private live: readonly SceneRow[] = []; private known = new Map<string, SceneRow>();
  private lit: string | null = null; private stay: string | null = null; private place = 0;
  /** When each scene of the list was last going on: one that has ended leaves the list after a while. */
  private readonly last = new Map<string, number>();
  private backAt: number | null = null; private pressed = 0; private nobody = false;
  private told: SceneList = NONE; private sig = '';
  private readonly clock: () => number;
  constructor(clock: () => number = () => performance.now()) { this.clock = clock; }

  /** Whether the page shows the line: only then are the scenes worked out. */
  get wanted(): boolean { return this.hears.size > 0; }
  /** The scene the viewer stays on. */
  get on(): string | null { return this.stay; }
  subscribe = (f: () => void): (() => void) => { this.hears.add(f); return () => { this.hears.delete(f); if (!this.hears.size) { this.live = []; this.automatic(); } }; };
  read = (): SceneList => this.told;

  private order(): string[] {
    const ids = this.live.map((s) => s.id);
    // (a scene that has just ended keeps its place, so an arrow goes on from there)
    if (this.stay && !ids.includes(this.stay)) ids.splice(Math.min(this.place, ids.length), 0, this.stay);
    return ids;
  }
  /** The next (1) or the scene before (-1), from the one stayed on or in the picture; and stay there. */
  step(dir: 1 | -1): void {
    this.nobody = !this.live.length;
    const next = this.swipe.step(this.stay ?? this.lit ?? '', this.live.map((s) => s.id), dir, this.clock(), () => this.order(), true);
    if (next) this.go(next); else { this.pressed++; this.tell(); }
  }
  go(id: string): void {
    if (!this.live.some((s) => s.id === id)) return;
    const ring = this.swipe.hold(this.live.map((s) => s.id), this.clock(), () => this.order());
    this.stay = id; this.place = Math.max(0, ring.indexOf(id)); this.backAt = null; this.nobody = false; this.pressed++; this.tell();
  }
  /** The list is being looked at: its order stays. */
  hold(): void { if (this.live.length) { this.swipe.hold(this.live.map((s) => s.id), this.clock(), () => this.order()); this.tell(); } }
  automatic(): void { this.stay = null; this.backAt = null; this.nobody = false; this.tell(); }
  /** What goes on now, the scene in the picture, and the scene stayed on when its people have joined another. */
  hear(live: readonly SceneRow[], lit: string | null, joined: string | null = null): void {
    this.live = live; this.lit = lit;
    for (const s of live) { this.known.set(s.id, s); this.last.set(s.id, this.clock()); }
    if (live.length) this.nobody = false;
    if (this.stay && !live.some((s) => s.id === this.stay)) {
      const now = this.clock();
      if (joined && live.some((s) => s.id === joined)) { this.stay = joined; this.backAt = null; }
      else if (this.backAt === null) this.backAt = now + BACK_AFTER_MS;
      else if (now >= this.backAt) { this.automatic(); return; }
    } else this.backAt = null;
    this.tell();
  }
  private tell() {
    const now = this.clock(), ids = this.swipe.kept(this.live.map((s) => s.id), now) ?? this.order();
    const rows = ids.flatMap((id) => { const l = this.live.find((s) => s.id === id);
      if (!l && id !== this.stay && now - (this.last.get(id) ?? -Infinity) > SCENE_KEPT * 1000) return [];
      const k = l ?? this.known.get(id); return k ? [l ? k : { ...k, ended: true }] : []; });
    for (const id of this.known.keys()) if (!ids.includes(id)) { this.known.delete(id); this.last.delete(id); }
    const i = rows.findIndex((s) => s.id === this.stay);
    if (i >= 0) this.place = i;
    const next: SceneList = { rows, count: this.live.length, on: i < 0 ? null : rows[i]!, lit: this.stay ?? this.lit, at: i + 1, nobody: this.nobody, presses: this.pressed,
      ended: this.backAt === null ? null : Math.max(1, Math.ceil((this.backAt - now) / 1000)) };
    const sig = JSON.stringify(next);
    if (sig === this.sig) return;
    this.sig = sig; this.told = next;
    for (const f of [...this.hears]) f();
  }
}
/** The page's one line of scenes: WorldBroadcast.ts tells it, SceneLine.tsx shows it. */
export const channels = new Channels();
