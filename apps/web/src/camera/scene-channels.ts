// #10946: Broadcast's scenes as channels. Left and right (or a sideways swipe) go to the scene before or after and stay
// there; the camera goes on covering it with its usual shots until the viewer goes on, or back to automatic.
// - `groupScenes`: who belongs together, from the director's own candidates (WorldDirector.ts); every Soul is in one scene.
// - `SceneBook`: a scene stays the same scene while people join and leave, and until it has been gone for a moment.
// - `Channels`: the order the arrows walk (`SceneRing` keeps it), the scene stayed on, its end and the count back.
// WorldBroadcast.ts tells `channels` what goes on, only while the page shows the line (SceneLine.tsx). No page, no three.js,
// no clock of its own.
import type { activityScore, DirectorBody, SubjectChoice } from './WorldDirector.ts';
import type { SceneFacts, SceneName } from './scene-names.ts';
import { RING_FRESH_MS } from '../hud/presses.ts';

/** `rank`: 0 several Souls, 1 one doing something, 2 one idle. `core`: the first so many members make the scene (they talk, they
 *  dance); the others only stand or sit with them. */
export type SceneGroup = { key: string; members: string[]; core: number; lead: string; rank: 0 | 1 | 2; choice: SubjectChoice };
/** Souls this near one another are together, and a scene reaches so far around its first Soul (a ring round a fire), m; a member of
 *  an activity farther than ACT_REACH from its middle has walked off (as in camera/broadcast-interest.ts). */
const NEAR = 3.2, REACH = 8, ACT_REACH = 10, STILL_NEAR = 5;
const middle = (v: number[]) => { v.sort((a, b) => a - b); const h = v.length >> 1; return v.length % 2 ? v[h]! : (v[h - 1]! + v[h]!) / 2; };
/** What goes on: each Soul there is in exactly one scene. First what the world or the director knows to be together (`activities`:
 *  the published ones that have begun; a talk, a game, a paired gesture, a ride), then Souls near one another who do something.
 *  Whoever sits or stands with several belongs to them; a scene of their own is for those who stand with nobody.
 *  `stayed`: the scene the viewer stays on. Those of it who are still near one another remain one scene, whatever they do now. */
export function groupScenes(score: typeof activityScore, candidates: readonly SubjectChoice[], bodies: readonly DirectorBody[], activities: readonly { id: string; members: readonly string[] }[] = [], stayed: readonly string[] = []): SceneGroup[] {
  const byId = new Map(bodies.map((b) => [b.id, b])), left = new Set(byId.keys()), out: SceneGroup[] = [], alone = new Map<string, SubjectChoice>(), speaks = new Set<string>();
  const scores = new Map<string | undefined, ReturnType<typeof activityScore>>();
  const scored = (id: string) => { const a = byId.get(id)?.activity; let r = scores.get(a); if (!r) scores.set(a, r = score(a)); return r; };
  const does = (id: string) => scored(id).score >= 2.5 || speaks.has(id), rests = (id: string) => scored(id).label === 'resting', still = (id: string) => rests(id) || scored(id).label === 'idle';
  const apart = (a: string, b: string) => { const p = byId.get(a)!.p, q = byId.get(b)!.p; return Math.hypot(p[0]! - q[0]!, p[2]! - q[2]!); };
  /** Those left who are near one of `from`, then near one of those (`on`: only through such). */
  const grow = (from: string[], lead: string, takes: (id: string) => boolean, on: (id: string) => boolean) => {
    for (let i = 0; i < from.length; i++) { if (i > 0 && !on(from[i]!) && !core.has(from[i]!)) continue; for (const id of left) if (takes(id) && apart(from[i]!, id) < NEAR && apart(lead, id) <= REACH) { left.delete(id); from.push(id); } }
    return from;
  };
  let core = new Set<string>();
  /** The most of `stayed` who are still together, awake. */
  let together = [] as string[];
  for (const rest = new Set(stayed.filter((id) => left.has(id) && scored(id).label !== 'sleeping')); rest.size;) {
    const some = [[...rest][0]!]; rest.delete(some[0]!);
    for (let i = 0; i < some.length; i++) for (const id of rest) if (apart(some[i]!, id) < STILL_NEAR) { rest.delete(id); some.push(id); }
    if (some.length > together.length) together = some;
  }
  if (together.length < 2) together = [];
  const put = (key: string, own: string[], lead: string, choice: SubjectChoice, company = true) => {
    // (who of the scene stayed on is with these comes along, with all who are still together there)
    const along = own.some((id) => together.includes(id)) ? together.filter((id) => left.has(id) && !own.includes(id)) : [];
    if (along.length || own.some((id) => together.includes(id))) together = [];
    for (const id of [...own, ...along]) left.delete(id);
    core = new Set([...own, ...along]);
    const members = core.size > 1 && company ? grow([...core], lead, still, rests) : [...core];
    out.push({ key, members, core: own.length, lead, rank: members.length > 1 ? 0 : 1, choice });
  };
  const choice = (lead: string, members: string[]): SubjectChoice => { const { score, label } = scored(lead); return { ...(alone.get(lead) ?? { kind: 'subjects', key: 'soul:' + lead, label, score, focus: lead, phase: score >= 4 ? 'working' : 'idle', twoShot: false }), members }; };
  for (const a of activities) {
    const here = a.members.filter((id) => left.has(id)), x = here.length ? middle(here.map((id) => byId.get(id)!.p[0]!)) : 0, z = here.length ? middle(here.map((id) => byId.get(id)!.p[2]!)) : 0;
    const own = here.filter((id) => Math.hypot(byId.get(id)!.p[0]! - x, byId.get(id)!.p[2]! - z) <= ACT_REACH), key = 'activity:' + a.id;
    if (own.length > 1) put(key, own, own[0]!, { kind: 'subjects', key, label: 'together', score: 11, focus: own[0]!, members: own, phase: 'working', twoShot: false });
  }
  for (const c of candidates) {
    if (c.story) continue;
    if (/^(soul|group|arrival):/.test(c.key) || (c.key.startsWith('conversation:') && c.members.length < 2)) { if (c.key.startsWith('conversation:')) speaks.add(c.focus); if (!alone.has(c.focus)) alone.set(c.focus, c); continue; }
    const rides = c.key.startsWith('ride:') && left.has(c.focus);
    const own = (rides ? [c.focus, ...bodies.filter((b) => b.id !== c.focus && b.riding && apart(b.id, c.focus) < NEAR).map((b) => b.id)] : c.members).filter((id) => left.has(id));
    if (own.length) put(c.key, own, own.includes(c.focus) ? c.focus : own[0]!, c, !rides);
  }
  if (together.length) { const lead = [...together].sort((a, b) => scored(b).score - scored(a).score)[0]!, all = together; for (const id of all) left.delete(id); core = new Set(all); const own = does(lead) ? grow([...all], lead, does, does) : all; put('soul:' + lead, own, lead, choice(lead, own)); }
  for (const lead of [...left].filter(does).sort((a, b) => scored(b).score - scored(a).score || (a < b ? -1 : 1))) {
    if (!left.delete(lead)) continue;
    core = new Set(); const own = grow([lead], lead, does, () => true); put('soul:' + lead, own, lead, choice(lead, own));
  }
  for (const id of left) out.push({ key: 'soul:' + id, members: [id], core: 1, lead: id, rank: 1, choice: choice(id, [id]) });
  // (one alone who only sits, stands or sleeps comes last)
  for (const g of out) if (g.members.length === 1 && /^soul:/.test(g.key) && !speaks.has(g.lead) && /^(idle|resting|sleeping)$/.test(scored(g.lead).label)) g.rank = 2;
  return out;
}

export type Scene = SceneGroup & { id: string; first: string[]; born: number; place: readonly number[];
  /** When it was last there; what it is called, and the facts that were read last (a name changes with what goes on). */
  seen: number; gone: boolean; facts: SceneFacts; name: SceneName; /** When its facts were last read. */ told: number;
  /** Since when somebody has been with one who was alone. */
  withOthers: number | null; other: { sig: string; since: number } | null };
/** Seconds a scene may be missing before it has ended (people pass, a seat changes), and is remembered after that. */
export const SCENE_GRACE = 4, SCENE_KEPT = 20, NAME_HOLDS = 2, JOINED_AFTER = 6;
/** A thread or a published activity is one and the same however many of its people change. */
const named = (key: string) => /^(activity|conversation):/.test(key);

/** #10946: whether a scene is still going on. The page only knows that its people are no longer found together; the real
 *  starts and ends (`Happenings.over` of camera/happenings.ts, #10957) replace this line. */
export const stillOn = (s: Pick<Scene, 'seen'>, now: number): boolean => now - s.seen < SCENE_GRACE;

/** No name was asked for yet. */
const UNREAD: SceneName = { name: '', detail: '', by: [], sig: '' };

export class SceneBook {
  private list: Scene[] = []; private next = 0; private turn = 0;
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
  private fit(s: Scene, g: SceneGroup, at: (id: string) => readonly number[] | undefined, stay: string | null, most: string | null): number {
    const has = (ids: readonly string[]) => ids.filter((id) => g.members.includes(id)).length;
    const first = has(s.first), last = has(s.members), same = named(g.key) && g.key === s.key;
    if (!last && !same) return 0;
    // (the scene the viewer stays on goes with its people into whatever they join, and out of it again)
    // (when several part, with the one the camera has shown most; one alone is that one, whoever joined)
    if (s.id === stay && (most && s.first.length > 1 && s.members.includes(most) ? g.members.includes(most) : first === s.first.length)) return 1000;
    const several = s.first.length > 1;
    if (several && g.members.length < 2 && !same) {
      // (one is left: the scene goes on while that one still does the same in the same place)
      const p = at(g.members[0]!);
      if (g.rank === 2 || g.choice.label !== s.choice.label || !p || Math.hypot(p[0]! - s.place[0]!, p[2]! - s.place[2]!) > 4) return 0;
    } else if (several && last < 2 && !same) return 0;
    return 4 * first + 2 * last + Number(same) + (s.id === stay ? .5 : 0) - Number(s.gone) * .25;
  }
  update(groups: readonly SceneGroup[], now: number, at: (id: string) => readonly number[] | undefined, read: ((members: readonly string[], g: SceneGroup) => { facts: SceneFacts; name: SceneName }) | null, stay: string | null = null, some = false, most: string | null = null): Scene[] {
    this.turn++;
    // (only groups with somebody of the scene, or under its key, can be it)
    const of = new Map<string, SceneGroup>(), keys = new Map(groups.map((g) => [g.key, g])); for (const g of groups) for (const id of g.members) of.set(id, g);
    const pairs = this.list.flatMap((s) => [...new Set([...s.first, ...s.members].map((id) => of.get(id)).concat(keys.get(s.key)))].flatMap((g) => (g ? [{ s, g, fit: this.fit(s, g, at, stay, most) }] : []))).filter((x) => x.fit > 0).sort((a, b) => b.fit - a.fit || a.s.born - b.s.born);
    const used = new Set<Scene>(), found = new Set<SceneGroup>();
    for (const { s, g } of pairs) {
      if (used.has(s) || found.has(g)) continue;
      used.add(s); found.add(g);
      const members = [...s.members.filter((id) => g.members.includes(id)), ...g.members.filter((id) => !s.members.includes(id))];
      // (one alone who is joined for more than a high five becomes a scene of several: those are its first people)
      if (s.first.length > 1 || members.length < 2) s.withOthers = null;
      // (not while the viewer stays on them: it is their scene still when the others go on)
      else if (now - (s.withOthers ??= now) >= JOINED_AFTER && s.id !== stay) { s.first = members; s.withOthers = null; }
      Object.assign(s, { ...g, members, seen: now, gone: false, place: at(g.lead) ?? s.place });
      // (`some`: the list is closed; the scene stayed on is read each time, the others in turn, or when their name is wrong)
      if (read && (!some || s.id === stay || s.name === UNREAD || (Number(s.id) + this.turn) % 3 === 0 || s.name.by.some((id) => !members.includes(id)))) this.tell(s, read(members, g), now);
    }
    for (const g of groups) if (!found.has(g)) this.list.push({ ...g, id: String(++this.next), first: [...g.members], born: now, place: at(g.lead) ?? [0, 0, 0], seen: now, gone: false, withOthers: null, other: null, told: now, ...(read?.(g.members, g) ?? { facts: { people: [] }, name: UNREAD }) });
    for (const s of this.list) if (!stillOn(s, now)) s.gone = true;
    this.list = this.list.filter((s) => now - s.seen < SCENE_KEPT || s.id === stay);
    return this.on(now);
  }
  /** What a scene is called now: a name changes once the new facts have held for a moment, and at once when it names somebody who
   *  left, when nothing was known before, or when nobody has looked for a while. */
  tell(s: Scene, told: { facts: SceneFacts; name: SceneName }, now: number) {
    const unknown = s.name === UNREAD || now - s.told > NAME_HOLDS ||  !s.facts.people.some((p) => p.name) && told.facts.people.some((p) => p.name);
    s.facts = told.facts; s.told = now;
    const lost = unknown || s.name.by.some((id) => !s.members.includes(id)), changed = told.name.sig !== s.name.sig;
    s.other = changed ? (s.other?.sig === told.name.sig ? s.other : { sig: told.name.sig, since: now }) : null;
    if (lost || (changed && now - s.other!.since >= NAME_HOLDS)) { s.name = told.name; s.other = null; }
    else if (!changed) s.name = { ...s.name, detail: told.name.name === s.name.name ? told.name.detail : s.name.detail };
  }
}

/** #10946: the order the arrows walk, kept across presses: what is new joins at its end, what is gone stays in it and is stepped
 *  over. It is made again when nobody pressed for as long as a swipe's ring lasts (`held`: never, while somebody stays). */
export class SceneRing {
  private ring: string[] | null = null; private at = -Infinity;
  /** The next of `present` from `from`, or null. */
  step(from: string, present: readonly string[], dir: 1 | -1, now: number, make: () => string[], held = false): string | null {
    const ring = this.hold(present, now, make, held), here = new Set(present), n = ring.length, i = ring.indexOf(from), at = i >= 0 ? i : dir > 0 ? -1 : 0;
    for (let k = 1; k <= n; k++) { const id = ring[(((at + dir * k) % n) + n) % n]!; if (here.has(id)) return id; }
    return null;
  }
  hold(present: readonly string[], now: number, make: () => string[], held = false): readonly string[] {
    this.ring = [...(this.kept(present, now, held) ?? make())]; this.at = now; return this.ring;
  }
  /** The kept ring with what is new at its end, or null when it is old. */
  kept(present: readonly string[], now: number, held = false): readonly string[] | null {
    if (!this.ring || !held && now - this.at > RING_FRESH_MS) return null;
    for (const id of present) if (!this.ring.includes(id)) this.ring.push(id);
    return this.ring;
  }
  reset() { this.ring = null; this.at = -Infinity; }
}

/** A scene as the line shows it. */
export type SceneRow = { /** Its people (entity ids). */ members?: readonly string[]; id: string; name: string; detail: string; mine: boolean; idle: boolean; ended: boolean };
/** `on`: the scene stayed on, null while Broadcast chooses; `lit`: the scene in the picture; `ended`: seconds until automatic,
 *  once the scene stayed on has ended; `at`: its place among those that go on, from 1; `gone`: a scene just chosen that had ended; `presses` counts what the viewer asked for. */
export type SceneList = { rows: readonly SceneRow[]; count: number; on: SceneRow | null; lit: string | null; at: number; ended: number | null; nobody: boolean; gone: string | null; presses: number; /** Chosen by its people (`goTo`): stayed on until automatic. */ held: boolean };
export const BACK_AFTER_MS = 8_000;
/** The open list asks every 5 s (SceneLine.tsx). */
const LOOKED_MS = 6_000;
const NONE: SceneList = { rows: [], count: 0, on: null, lit: null, at: 0, ended: null, nobody: false, gone: null, presses: 0, held: false };

export class Channels {
  private readonly swipe = new SceneRing();
  private readonly hears = new Set<() => void>();
  private live: readonly SceneRow[] = []; private known = new Map<string, SceneRow>();
  private lit: string | null = null; private stay: string | null = null; private place = 0;
  /** When each scene of the list was last going on: one that has ended leaves the list after a while. */
  private readonly last = new Map<string, number>();
  private backAt: number | null = null; private pressed = 0; private nobody = false; private gone: string | null = null; private kept = false; private looked = -Infinity;
  /** The names of what goes on, read when they are first needed. */
  private names: (() => readonly SceneRow[]) | null = null;
  private told: SceneList = NONE; private sig = '';
  private readonly clock: () => number;
  constructor(clock: () => number = () => performance.now()) { this.clock = clock; }

  /** Whether the page shows the line, or somebody is stayed with. */
  get wanted(): boolean { return this.hears.size > 0 || this.kept; }
  /** Whether anything but the number of scenes is shown: somebody stays on one, or the list is open. */
  get detailed(): boolean { return this.stay !== null || this.open; }
  /** The list is open. */
  get open(): boolean { return this.clock() - this.looked < LOOKED_MS; }
  /** The scene the viewer stays on. */
  get on(): string | null { return this.stay; }
  subscribe = (f: () => void): (() => void) => { this.hears.add(f); return () => { this.hears.delete(f); if (!this.hears.size && !this.kept) this.automatic(); }; };
  read = (): SceneList => this.told;

  private order(): string[] {
    const ids = this.live.map((s) => s.id);
    // (a scene that has just ended keeps its place, so an arrow goes on from there)
    if (this.stay && !ids.includes(this.stay)) ids.splice(Math.min(this.place, ids.length), 0, this.stay);
    return ids;
  }
  /** The next (1) or the scene before (-1), from the one stayed on or in the picture; and stay there. */
  step(dir: 1 | -1): void {
    this.nobody = !this.live.length; this.gone = null;
    const next = this.swipe.step(this.stay ?? this.lit ?? '', this.live.map((s) => s.id), dir, this.clock(), () => this.order(), this.stay !== null);
    if (next) this.go(next); else { this.pressed++; this.tell(); }
  }
  /** The scene going on with the most of these bodies, and stay there until `automatic`: no end of it gives the camera back (`held`). False: none of them is in any. */
  goTo(bodies: readonly string[]): boolean {
    const n = (s: SceneRow) => bodies.filter((id) => s.members?.includes(id)).length, best = [...this.live].sort((a, b) => n(b) - n(a) || (a.members?.length ?? 0) - (b.members?.length ?? 0))[0];
    if (!best || !n(best)) return false;
    this.kept = true; this.go(best.id, true); return true;
  }
  /** Stayed on until `automatic`. */
  get held(): boolean { return this.kept && this.stay !== null; }
  go(id: string, kept = false): void {
    // (it ended just as it was chosen: what is on goes on, and the viewer is told)
    if (!this.live.some((s) => s.id === id)) { this.gone = this.known.get(id)?.name || null; this.pressed++; this.tell(); return; }
    this.gone = null; this.kept = kept; this.named();
    const ring = this.swipe.hold(this.live.map((s) => s.id), this.clock(), () => this.order(), this.stay !== null);
    this.stay = id; this.place = Math.max(0, ring.indexOf(id)); this.backAt = null; this.nobody = false; this.pressed++; this.tell();
  }
  /** The list is being looked at: its order stays. */
  hold(): void { this.looked = this.clock(); if (this.live.length) { this.named(); this.swipe.hold(this.live.map((s) => s.id), this.clock(), () => this.order(), this.stay !== null); this.tell(); } }
  private named() { if (!this.names) return; this.live = this.names(); this.names = null; for (const s of this.live) this.known.set(s.id, s); }
  automatic(): void { if (this.stay !== null) this.swipe.reset(); this.stay = null; this.kept = false; this.backAt = null; this.nobody = false; this.gone = null; this.tell(); }
  /** What goes on now, the scene in the picture, and the scene stayed on when its people have joined another. `names`: the same
   *  rows with their names, asked for only when they are needed. */
  hear(live: readonly SceneRow[], lit: string | null, joined: string | null = null, names: (() => readonly SceneRow[]) | null = null): void {
    this.live = live; this.lit = lit; this.names = names;
    // (a scene keeps the name it was last shown by: one that ends while nobody looks is still called something)
    for (const s of live) { this.known.set(s.id, s.name ? s : { ...s, name: this.known.get(s.id)?.name ?? '', detail: this.known.get(s.id)?.detail ?? '' }); this.last.set(s.id, this.clock()); }
    if (live.length) this.nobody = false;
    if (this.stay && !live.some((s) => s.id === this.stay)) {
      const now = this.clock();
      if (joined && live.some((s) => s.id === joined)) { this.stay = joined; this.backAt = null; }
      else if (this.kept) { /* its people have gone: the camera stays where they were */ }
      else if (this.backAt === null) { this.backAt = now + BACK_AFTER_MS; this.gone = null; } // (what is told now is the end of this one)
      else if (now >= this.backAt) { this.automatic(); return; }
    } else this.backAt = null;
    this.tell();
  }
  private tell() {
    const now = this.clock(), ids = this.swipe.kept(this.live.map((s) => s.id), now, this.stay !== null) ?? this.order();
    const rows = ids.flatMap((id) => { const l = this.live.find((s) => s.id === id);
      if (!l && id !== this.stay && now - (this.last.get(id) ?? -Infinity) > SCENE_KEPT * 1000) return [];
      const k = l ?? this.known.get(id); return k && (l || k.name || id === this.stay) ? [l ? k : { ...k, ended: true }] : []; });
    for (const id of this.known.keys()) if (!ids.includes(id)) { this.known.delete(id); this.last.delete(id); }
    const i = rows.findIndex((s) => s.id === this.stay);
    if (i >= 0) this.place = i;
    const next: SceneList = { rows, count: this.live.length, on: i < 0 ? null : rows[i]!, lit: this.stay ?? this.lit, at: rows.slice(0, i + 1).filter((s) => !s.ended).length, nobody: this.nobody, gone: this.gone, presses: this.pressed, held: this.held,
      ended: this.backAt === null ? null : Math.max(1, Math.ceil((this.backAt - now) / 1000)) };
    const sig = JSON.stringify(next);
    if (sig === this.sig) return;
    this.sig = sig; this.told = next;
    for (const f of [...this.hears]) f();
  }
}
/** The page's one line of scenes: WorldBroadcast.ts tells it, SceneLine.tsx shows it. */
export const channels = new Channels();
