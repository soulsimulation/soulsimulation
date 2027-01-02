// #10946: what a scene is called in Broadcast's scene line. Only facts the page shows anyway: the kind of a shared activity,
// the name of a thing or a place, what a body is drawn doing, who is there. Never words somebody said, a machine's id or a
// guess; a private conversation is called by its people and nothing more. The first line of the rule that has its fact is
// the name, and the second line says what the name leaves out. Plain data in and out; `SceneReader` reads the facts from the
// stream's nodes.
import { activityWords, knownPlace, looksLikeId } from '../places/place-names.ts';
import { thingWords } from '../v2-engine/doing.ts';
import { USES, type NodeRec } from '../v2-engine/source/source.ts';
import { placedOf } from '../v2-engine/world-state.ts';

/** Somebody in a scene: the page's entity id, the public name (null: not known yet), and whether it is the viewer's own. */
export type Person = { id: string; name: string | null; mine?: boolean; /** Only stands or sits with those who talk or do it. */ beside?: boolean;
  /** What this one is drawn doing, no mere posture; and whether a public line of theirs was heard a moment ago. */
  does?: string; spoke?: boolean };
/** What is publicly known of a scene. Absent: not known. */
export type SceneFacts = {
  /** Those there, the scene's first people first. */
  people: readonly Person[];
  /** The words of the activity they share, "Dance". */
  shared?: string | null;
  /** What several carry between them, "a beam", and what it is for. */
  load?: { what: string; to: string | null } | null;
  /** What they are aboard of, "Balloon". */
  aboard?: string | null;
  /** The thing all of them are at, "Supper table"; `bare`: it has no name, these are its kind's words ("Bench"); `going`: it is
   *  kept for them and they are on their way to it. */
  thing?: string | null;
  bare?: boolean;
  going?: boolean;
  /** The named place they are in, or (`near`) the nearest one. */
  place?: string | null;
  near?: boolean;
  /** What they are drawn doing, "painting" (of several, what the most of them do; `people` says who); `idle`: only a posture ("standing", "sitting"). */
  doing?: string | null;
  idle?: boolean;
  /** A public line of one of them was heard a moment ago; `private`: what they say to one another is not for everyone. */
  talk?: boolean;
  private?: boolean;
};
/** `by`: whose names the name is made of; `sig`: the facts it is made of, so it is made again only when they change. */
export type SceneName = { name: string; detail: string; by: string[]; sig: string };

const COUNT = ['Nobody', 'A Soul', 'Two Souls', 'Three Souls', 'Four Souls', 'Five Souls', 'Six Souls', 'Seven Souls', 'Eight Souls', 'Nine Souls', 'Ten Souls'];
const souls = (n: number) => COUNT[n] ?? `${n} Souls`;
export const cap = (s: string) => (s ? s[0]!.toUpperCase() + s.slice(1) : s);
/** From this many letters on a name leaves its people less room. */
const LONG = 24;

/** The people by name: up to four; from five on three (two beside a long name) "and N others". The viewer's own first. */
export function peopleWords(people: readonly Person[], beside = ''): string {
  const known = people.filter((p) => p.name).sort((a, b) => Number(!!b.mine) - Number(!!a.mine)).map((p) => p.name!);
  if (!known.length) return people.length ? souls(people.length) : '';
  const most = people.length <= 4 ? 4 : beside.length > LONG ? 2 : 3, shown = known.slice(0, most), rest = people.length - shown.length;
  if (rest > 0) return `${shown.join(', ')} and ${rest === 1 ? '1 other' : `${rest} others`}`;
  return shown.length === 1 ? shown[0]! : `${shown.slice(0, -1).join(', ')} and ${shown.at(-1)}`;
}

/** The people as a name: all of them up to three, from four on two "and N others". */
const crowd = (people: readonly Person[]): string => {
  const known = people.filter((p) => p.name).sort((a, b) => Number(!!b.mine) - Number(!!a.mine)), shown = known.slice(0, people.length > 3 ? 2 : 3), rest = people.length - shown.length;
  return !shown.length ? souls(people.length) : rest ? `${shown.map((p) => p.name).join(', ')} and ${rest === 1 ? '1 other' : `${rest} others`}` : peopleWords(shown);
};
const at = (what: string, place: string) => `${what} at ${place.replace(/^The /, 'the ')}`;
const line = (...parts: (string | null | undefined | false)[]) => parts.filter(Boolean).join(' · ');

/** The rule. `short`: the second line when the name holds the people already. */
export function sceneName(f: SceneFacts): SceneName {
  // (a second line never repeats the name)
  const n = f.people.length, place = f.place && f.place !== f.thing && f.place !== f.aboard ? (f.near ? `Near ${f.place}` : f.place) : '';
  const all = (name: string) => peopleWords(f.people, name);
  // (a name made of people says everybody there, so the second line has no people)
  // (who talks, or does it: not those who only stand by)
  const core = f.people.filter((p) => !p.beside), who = crowd(core), by = f.people.map((p) => p.id);
  const said = (rule: number, name: { name: string; detail: string; by?: string[] }, ...facts: (string | null | undefined | boolean)[]): SceneName =>
    ({ by: [], ...name, sig: [rule, ...facts].join('|') });
  const nobody = !f.people.some((p) => p.name);
  // (a deed names a scene only by those who do it, a talk only by those who spoke: the others are "with" them)
  const some = (is: (p: Person) => boolean) => { const own = core.filter(is); return own.length ? own : core; };
  const doers = some((p) => p.does === f.doing), all_do = doers.length === core.length, spoke = some((p) => !!p.spoke);
  const and = (own: readonly Person[]) => { const others = own.length < core.length ? core.filter((p) => !own.includes(p)) : []; return others.length ? `With ${crowd(others)}` : ''; };
  if (f.private) return said(0, { name: crowd(f.people), detail: '', by }, crowd(f.people));
  if (n > 1) {
    if (f.shared && !f.load) { const name = place && !f.near ? at(f.shared, f.place!) : f.shared; return said(1, { name, detail: all(name) }, f.shared, f.near ? '' : f.place); }
    if (f.load) { const name = `Carrying ${f.load.what}`; return said(3, { name, detail: line(f.load.to && `For ${f.load.to}`, all(name)) }, f.load.what); }
    if (f.aboard) { const name = `${f.aboard} ride`; return said(4, { name, detail: all(name) }, f.aboard); }
    if (f.thing) return said(5, { name: f.thing, detail: line(f.talk ? 'Talking' : f.doing && !f.idle && all_do && cap(f.doing), all(f.thing)) }, f.thing);
    if (nobody) return said(10, { name: souls(n), detail: line(f.talk ? 'Talking' : f.doing && !f.idle && all_do && cap(f.doing), place) }, 'nobody');
    // (a talk within a larger company: the place is what one sees)
    if (n > 3 && f.place && !f.near && (f.talk ? core.length < n : !f.doing || f.idle || 2 * doers.length < n)) return said(5, { name: f.place, detail: line(f.talk && 'Talking', all(f.place)) }, f.place);
    if (f.talk) return said(6, { name: `${crowd(spoke)} ${spoke.length > 1 ? 'talking' : 'speaking'}`, detail: line(and(spoke), place), by }, 'talk', crowd(spoke), who);
    if (f.doing && !f.idle) return said(7, { name: `${crowd(doers)} ${f.doing}`, detail: line(and(doers), place), by }, f.doing, crowd(doers), who);
    return said(10, { name: crowd(f.people), detail: place, by }, crowd(f.people));
  }
  const one = f.people[0]?.name ?? souls(1), its = f.thing && (f.bare ? `the ${f.thing[0]!.toLowerCase()}${f.thing.slice(1)}` : f.thing);
  const there = its && (f.going ? `Going to ${its}` : `At ${its}`);
  if (f.load) return said(3, { name: `${one} carrying ${f.load.what}`, detail: line(f.load.to && `For ${f.load.to}`, place), by }, f.load.what);
  if (f.aboard) return said(4, { name: `${one} riding`, detail: f.aboard, by }, f.aboard);
  // what is done (sleeping, too), then the thing it is done at, then only how somebody stands there
  if (f.doing && (!f.idle || !JUST_THERE.test(f.doing))) return said(7, { name: `${one} ${f.doing}`, detail: there || place, by }, f.doing);
  if (its && !f.going) return said(8, { name: at(one, its), detail: place, by }, its);
  if (f.talk) return said(6, { name: `${one} speaking`, detail: place, by }, 'talk');
  if (f.doing) return said(9, { name: `${one}, ${f.doing}`, detail: place, by }, f.doing);
  return said(10, { name: one, detail: place, by }, '');
}

/** Two scenes of one name: each has its place added, else its first person. */
export function distinctNames<T extends { name: string; facts: SceneFacts }>(scenes: readonly T[]): string[] {
  const counts = new Map<readonly string[], Map<string, number>>();
  const count = (of: readonly string[], n: string) => { let m = counts.get(of); if (!m) { counts.set(of, m = new Map()); for (const x of of) m.set(x, (m.get(x) ?? 0) + 1); } return m.get(n) ?? 0; };
  const names = scenes.map((s) => s.name);
  // (a name made of people is told apart by them already)
  const own = (s: T) => s.facts.people.some((p) => p.name && s.name.startsWith(p.name));
  const placed = scenes.map((s, i) => (!own(s) && count(names, s.name) > 1 && s.facts.place && !s.facts.near && !s.name.includes(s.facts.place) ? `${s.name}, ${s.facts.place}` : names[i]!));
  return scenes.map((s, i) => (!own(s) && count(placed, placed[i]!) > 1 ? (s.facts.people.find((p) => p.name && !s.name.startsWith(p.name))?.name ? `${s.name}, ${s.facts.people.find((p) => p.name)!.name}` : placed[i]!) : placed[i]!));
}

const plain = (kind: string) => kind.split('@')[0]!.split(':').pop()!;
/** An activity's kind in words: `dance-together` "Dance", `story-circle` "Story circle". */
export const sharedWords = (kind: string) => cap(plain(kind).replace(/[-_]activity$/, '').replace(/^play[-_]|[-_]together$/, '').replace(/[-_]+/g, ' '));
const JUST_THERE = /^(standing|sitting)$/;
/** A hand on a thing: how something is done, not what. */
const HAND = /^(operate|touch|reach)$/;
const POSTURE = /^(idle|stand|sit|sit-ground|lie|sleep|nap|rest|settle|ride)$/;
/** What a body is drawn doing, in words, and whether it is only a posture. */
export function doingWords(activity: string | undefined): { doing: string | null; idle: boolean } {
  const drawn = (activity ?? 'idle').replace(/^mars:/, ''), a = HAND.test(drawn) ? 'idle' : drawn, words = activityWords(a);
  // (a word for an action ends in -ing, "painting"; one that does not would read as a name beside a name)
  const doing = a === 'idle' ? 'standing' : /^[a-z]+ing\b/i.test(words) ? words[0]!.toLowerCase() + words.slice(1) : null;
  return { doing, idle: POSTURE.test(a) || !doing };
}

type Nodes = ReadonlyMap<string, NodeRec>;
type Area = { name: string; at: readonly [number, number]; outline: readonly number[][] | null; /** Half its extent along x and z, m. */ half: readonly [number, number]; size: number; /** It stands on the open ground: no room of a building. */ open: boolean; /** A room's floor and ceiling, m: the one above it has its own name. */ from: number; to: number };
/** How long the list of named places is used, ms; how near a named place is "near", m; what no picture shows whole is a region, m². */
const PLACES_MS = 30_000, NEAR_M = 12, REGION_M2 = 75 * 75;
/** A name fit to be shown, without the remark some put behind it in brackets: a creator's words, or the page's own name for an import's id; never the id. */
const words = (s: string | null | undefined) => { const t = s?.replace(/\s*\([^()]*\)\s*$/, '').trim(); return !t ? null : knownPlace(t) ?? (/^[a-z0-9]+$/.test(t) || looksLikeId(t) || /[0-9a-f]{8,}|_|^\S+-\S+ /.test(t) ? null : t); };
const under = (kind: string) => /:(ground|floor|world|root|level|room|humanoid|body)$/.test(kind.split('@')[0]!);

/** Reads a scene's facts from the stream's nodes. What is slow to list (bodies by entity, named places) is kept a while. */
export class SceneReader {
  private bodies = new Map<string, string>(); private bodiesAt = -Infinity;
  private areas: Area[] = []; private areasAt = -Infinity;
  private readonly entityOf: (node: string) => string;
  constructor(entityOf: (node: string) => string) { this.entityOf = entityOf; }

  /** The published activities that have begun, with those of `ids` who take part. */
  activities(ids: readonly string[], nodes: Nodes, now: number): { id: string; members: string[] }[] {
    const out = new Map<string, { id: string; members: string[] }>();
    for (const id of ids) {
      const act = this.body(nodes, id, now)?.links?.find(([t]) => t === 'souls:member')?.[1], node = act ? nodes.get(act) : undefined;
      if (!act || !node || Number(node.fields?.[2] ?? 2) === 1) continue;
      const a = out.get(act); if (a) a.members.push(id); else out.set(act, { id: act, members: [id] });
    }
    return [...out.values()];
  }
  private body(nodes: Nodes, id: string, now: number): NodeRec | null {
    const base = id.replace(/_[abc]$/, '');
    // (an entity's id is made of its node's: read back, and checked)
    const m = /^v2_(.+)_([^_]+)$/.exec(base), direct = m && nodes.get(`${m[1]}.${m[2]}`);
    if (direct && this.entityOf(direct.id) === base) return direct;
    const got = () => nodes.get(this.bodies.get(id) ?? this.bodies.get(base) ?? '') ?? null;
    const n = got();
    if (n || now - this.bodiesAt < 2000) return n;
    this.bodiesAt = now; this.bodies.clear();
    for (const x of nodes.values()) if (x.soul || /:(humanoid|body)(@|$)/.test(x.kind)) this.bodies.set(this.entityOf(x.id), x.id);
    return got();
  }
  /** The named place at a point, metres (or the nearest one, `near`); null where the page knows none. */
  placeAt(nodes: Nodes, p: readonly number[], now: number): { place: string; near: boolean } | null {
    if (now - this.areasAt > PLACES_MS) {
      this.areasAt = now; this.areas = [];
      for (const n of nodes.values()) {
        const name = n.soul || (!n.outline?.length && !n.creatorNamed) ? null : words(n.placeName);
        if (!name) continue;
        // (a room hangs on a floor of a building, a place outside on the ground itself: from outside nobody knows a scene by a room)
        const on = n.parent ? nodes.get(n.parent) : undefined, open = !on?.parent || !nodes.get(on.parent)?.parent;
        if (n.outline && n.outline.length >= 3) {
          const placed = placedOf(nodes, n.id), o = placed?.p ?? [0, 0, 0], c = Math.cos(placed?.yaw ?? 0), s = Math.sin(placed?.yaw ?? 0);
          // (a house stands turned, and its rooms with it)
          const outline = n.outline.map(([a, b]) => [(a! * c + b! * s) / 1000 + o[0], (b! * c - a! * s) / 1000 + o[2]]);
          const xs = outline.map((q) => q[0]!), zs = outline.map((q) => q[1]!), w = Math.max(...xs) - Math.min(...xs), d = Math.max(...zs) - Math.min(...zs);
          this.areas.push({ name, at: [(Math.max(...xs) + Math.min(...xs)) / 2, (Math.max(...zs) + Math.min(...zs)) / 2], outline, half: [w / 2, d / 2], size: w * d, open, from: open ? -Infinity : o[1] - .5, to: open ? Infinity : o[1] + Number(n.fields?.[9] ?? 3000) / 1000 });
        } else { const q = placedOf(nodes, n.id)?.p; if (q) this.areas.push({ name, at: [q[0], q[2]], outline: null, half: [0, 0], size: 0, open, from: -Infinity, to: Infinity }); }
      }
      this.areas.sort((a, b) => a.size - b.size);
    }
    const x = p[0]!, y = p[1]!, z = p[2]!, inside = this.areas.find((a) => a.outline && y >= a.from && y < a.to && holds(a.outline, x, z));
    if (inside && inside.size <= REGION_M2) return { place: inside.name, near: false };
    // (a region's name only where nothing smaller is near)
    let best: Area | null = null, least = NEAR_M;
    for (const a of this.areas) {
      if (!a.open || a.size > REGION_M2) continue;
      const d = Math.hypot(Math.max(0, Math.abs(a.at[0] - x) - a.half[0]), Math.max(0, Math.abs(a.at[1] - z) - a.half[1])); if (d < least) { least = d; best = a; }
    }
    return best ? { place: best.name, near: true } : inside ? { place: inside.name, near: false } : null;
  }

  /** The facts of the scene of `members` (its first people first). `now` in ms. */
  facts(members: readonly string[], input: { nodes: Nodes | null; at(id: string): { p: readonly number[]; activity?: string } | undefined; mine(id: string): boolean; talk: boolean; private: boolean; past: boolean; now: number; core?: number; spoke?(id: string): boolean }): SceneFacts {
    const drawn = members.map((id) => doingWords(input.at(id)?.activity)), { nodes, now } = input, bodies = members.map((id) => (nodes ? this.body(nodes, id, now) : null));
    const people = members.map((id, i): Person => ({ id, name: bodies[i]?.name?.trim() || null, ...(input.mine(id) ? { mine: true } : {}), ...(input.core !== undefined && i >= input.core ? { beside: true } : {}), ...(drawn[i]!.idle ? {} : { does: drawn[i]!.doing! }), ...(input.spoke?.(id) ? { spoke: true } : {}) }));
    if (input.private) return { people, private: true };
    const most = Math.max(1, Math.ceil(members.length / 2));
    /** What at least half of them (and two, where there are two) have in common. */
    const common = (of: (n: NodeRec, i: number) => string | null | undefined): string | null => {
      const count = new Map<string, number>();
      bodies.forEach((n, i) => { const v = n && of(n, i); if (v) count.set(v, (count.get(v) ?? 0) + 1); });
      const best = [...count].sort((a, b) => b[1] - a[1])[0];
      return best && best[1] >= Math.max(most, Math.min(2, members.length)) ? best[0] : null;
    };
    // (of several: what the most of them do, the scene's first people first)
    const deeds = drawn.filter((d) => !d.idle), times = (d: { doing: string | null }) => deeds.filter((o) => o.doing === d.doing).length;
    const doing = [...deeds].sort((a, b) => times(b) - times(a))[0] ?? (members.length === 1 ? drawn[0]! : null);
    const out: SceneFacts = { people, talk: input.talk, doing: doing?.doing ?? null, idle: doing?.idle ?? true };
    const p = input.at(members[0]!)?.p;
    if (!nodes || !p) return out;
    Object.assign(out, this.placeAt(nodes, p, now));
    // (the links and the seats are the present's: a moment of the past says what is drawn, and where)
    if (input.past) return out;
    const link = (n: NodeRec, type: string) => n.links?.find(([t]) => t === type)?.[1];
    const act = common((n) => link(n, 'souls:member')), node = act ? nodes.get(act) : undefined, grips = node?.carryGrips;
    if (grips) {
      const load = nodes.get(grips.load), run = node!.partOf ? nodes.get(node!.partOf) : undefined, site = run?.parent ? nodes.get(run.parent) : undefined;
      const called = load && words(load.placeName ?? load.name);
      // (a name written as a common word, "long beam", takes its article)
      if (load) out.load = { what: called ? (/^[a-z]/.test(called) ? thingWords(null, called) : called) : thingWords(null, load.kind), to: site && !under(site.kind) ? words(site.placeName ?? site.name) ?? thingWords(null, site.kind) : null };
    } else if (node && members.length > 1 && Number(node.fields?.[2] ?? 2) !== 1) out.shared = sharedWords(node.kind);
    const seat = common((n) => n.parent && !under(nodes.get(n.parent)?.kind ?? ':ground') ? n.parent : null), on = seat ? nodes.get(seat) : undefined;
    const used = seat ?? common((n) => n.links?.find(([t]) => USES.has(t))?.[1]), thing = used ? nodes.get(used) : undefined;
    const named = thing && words(thing.placeName), called = thing && (named ?? cap(plain(thing.kind).replace(/[-_]+/g, ' ')));
    // (aboard: it goes on a course, or its kind has its own way of being driven)
    if (on && (on.course || on.roam) && called) out.aboard = called; else if (called) Object.assign(out, { thing: called, bare: !named, going: !seat && !out.idle && /^(walk|run)/.test(out.doing ?? '') });
    return out;
  }
}
/** A point inside an outline, m. */
function holds(outline: readonly number[][], x: number, z: number): boolean {
  let hit = false;
  for (let i = 0, j = outline.length - 1; i < outline.length; j = i++) {
    const xi = outline[i]![0]!, zi = outline[i]![1]!, xj = outline[j]![0]!, zj = outline[j]![1]!;
    if (zi > z !== zj > z && x < ((xj - xi) * (z - zi)) / (zj - zi) + xi) hit = !hit;
  }
  return hit;
}
