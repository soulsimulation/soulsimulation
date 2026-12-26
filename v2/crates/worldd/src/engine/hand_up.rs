//! #9142: in a joined build a part whose place its crew can't reach from the ground is handed up. The crew raises it
//! beside its place, and as many as it takes to carry it stand on a floor of the same build and take it over there
//! ([`crate::held_way`]). Here: whether a place is such a one, how far beside it the part is raised, and who stands
//! where. Nothing here moves a body and nothing is admitted: the put judges the whole way as it does any other
//! ([`crate::assembly::fed`]).
use super::steps::lies_above::lies_above;
use super::steps::{Stations, end_contacts};
use super::{Engine, bay_fixed, body_class, body_room, hand_down, stands_on};
use crate::assembly::HOLD_BELOW;
use crate::bodies::Bodies;
use replica::activity::Member;
use replica::ids::Id;
use replica::kinds::sizes::{Build, Size};
use replica::pose::{Quat, Vec3};
use replica::time::Micros;
use replica::tree::Tree;
use replica::world_model::plain;
use sim::activity::carry::{Carry, GRIP_REACH, Load, node_bears, node_way, outline_at, yaw_toward};
use sim::controller::Controller;
use sim::ground::scene::{FLOOR, Surface, Xform, floors_held, slot_point, stood_on, xform_to};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

/// How much nearer than its reach a grip has to be for one who is to take it, µm: the crew and the one above each end a
/// walk a little off their place.
const SPARE: i64 = 75_000;
/// How far the tries lie apart, µm: beside a place, and on a floor, where the finer ones come after the others.
const BESIDE_STEP: i64 = 50_000;
const STAND_STEP: i64 = 100_000;
const STAND_FINE: i64 = 50_000;
/// How far to either side of a straight way into its place a part is tried, µm: the farther ones for a place near where
/// a floor is come onto, beside which nobody may stand.
const ASIDES: [i64; 7] = [
    0, 300_000, 600_000, 900_000, 1_200_000, 1_350_000, 1_500_000,
];
/// The room to every side the crew has where it raises a part, if there is such a place, µm: it comes there turning, and
/// its walk ends a little off.
const ROOM: i64 = 2 * skills::route::AT_SPOT;
/// How large a body is: its class and how high its head is, mm.
pub(super) type Frame = (Size, i64);
/// The most who go up to take one part over.
pub(super) const MOST_ABOVE: usize = 4;

/// A part and the place it goes into, or is in and comes out of.
pub(super) struct Goes<'a> {
    plan: Id,
    ground: Id,
    part: Id,
    kind: String,
    load: &'a Load,
    /// Its node there, on the plan's ground.
    at: (Vec3, Quat),
    /// The height of that ground at the plan, µm.
    level: i64,
    /// Where the part lies now, there.
    pub(super) lies: (Vec3, Quat),
    /// The floors of the build it is taken over on.
    decks: Vec<Deck>,
    /// How high its highest grip is in its place.
    high: i64,
}

/// The part a crew is to hand up, chosen while those who take it over are on their way: what it is and where it lay,
/// who goes, and where to, the carriers first.
pub(super) struct Planned {
    job: (Id, u64),
    lies: (Vec3, Quat),
    who: Vec<Id>,
    places: Stations,
    /// Those with no part in it who were sent down from the build's floors for it.
    pub(super) down: BTreeSet<Id>,
    /// For a part that comes out: those who were sent onto their very place from beside it ([`Planned::steps_on`]).
    stepped: Option<BTreeSet<Id>>,
}

impl Goes<'_> {
    pub(super) fn kind(&self) -> &str {
        &self.kind
    }
}

impl Planned {
    pub(super) fn new(job: (Id, u64), lies: (Vec3, Quat), who: Vec<Id>, places: Stations) -> Self {
        Planned {
            job,
            lies,
            who,
            places,
            down: BTreeSet::new(),
            stepped: None,
        }
    }

    /// The part a crew is to hand down out of its place on `ground`, and who goes where for it.
    pub(super) fn out(
        job: (Id, u64),
        (tree, ground): (&Tree, Id),
        who: Vec<Id>,
        places: &Stations,
    ) -> Option<Self> {
        let lies = lies(tree, job.0, ground)?;
        let planned = Planned::new(job, lies, who, places.clone());
        Some(Planned {
            stepped: Some(BTreeSet::new()),
            ..planned
        })
    }

    /// It is planned anew: `was` before. Who was sent where for the same stays known.
    pub(super) fn follows(&mut self, was: Planned) {
        if (&was.who, &was.places) == (&self.who, &self.places) {
            self.stepped = was.stepped;
        }
        self.down = was.down;
    }

    /// Whether `who`, who stands `off` its place and counts as on it, goes onto its very place before a part comes out.
    /// The way out is judged from where everybody stands then, and the places leave each less room than one that counts
    /// may be off ([`SPARE`]): one who stood nearby for the part before would not reach this one. Each goes once. Where
    /// something keeps it off all the same, the way is judged from where it ended.
    pub(super) fn steps_on(&self, who: Id, off: i64) -> bool {
        let sent = |s: &BTreeSet<Id>| s.contains(&who);
        off > skills::route::AT_SPOT && self.stepped.as_ref().is_some_and(|s| !sent(s))
    }

    /// `who` is sent there.
    pub(super) fn sent(&mut self, who: Id) {
        if let Some(stepped) = &mut self.stepped {
            stepped.insert(who);
        }
    }

    /// The two change places in it: each goes where the other went.
    pub(super) fn trade(&mut self, one: Id, other: Id) {
        for w in &mut self.who {
            *w = match *w {
                w if w == one => other,
                w if w == other => one,
                w => w,
            };
        }
        if let Some(stepped) = &mut self.stepped {
            stepped.retain(|w| ![one, other].contains(w));
        }
    }

    pub(super) fn slot(&self) -> u64 {
        self.job.1
    }

    pub(super) fn is(&self, job: (Id, u64)) -> bool {
        self.job == job
    }

    /// Brings those who go to the front of `free`, in their order. No, and `free` is as it was, with one of them gone.
    pub(super) fn first(&self, free: &mut [&Member]) -> bool {
        let all = self.who.iter().all(|w| free.iter().any(|m| m.body == *w));
        if all {
            let last = self.who.len();
            free.sort_by_key(|m| self.who.iter().position(|w| *w == m.body).unwrap_or(last));
        }
        all
    }

    /// How many go.
    pub(super) fn count(&self) -> usize {
        self.who.len()
    }

    /// The places, for the same work by the same members while the part is where it was, on `ground`.
    pub(super) fn places(
        &self,
        job: (Id, u64),
        (tree, ground): (&Tree, Id),
        who: &[Id],
    ) -> Option<Stations> {
        let same = self.is(job)
            && who.starts_with(&self.who)
            && Some(self.lies) == lies(tree, job.0, ground);
        same.then(|| self.places.clone())
    }
}

/// Where `part` is on `ground`: as it lies there, or in the place it is seated in.
fn lies(tree: &Tree, part: Id, ground: Id) -> Option<(Vec3, Quat)> {
    let h = tree.handle(part)?;
    let n = tree.node(h)?;
    if n.slot().is_none() {
        return n.place().map(|p| (p.position, p.orientation));
    }
    let x = xform_to(tree, h, tree.handle(ground)?).ok()?;
    Some((x.pos, x.rot))
}

/// A floor of a part that stands in the plan: its node, the way from its frame to the ground's, and its surfaces there.
pub(super) struct Deck {
    node: Id,
    to: Xform,
    tops: Vec<Surface>,
}

/// The square of how far apart two points lie on the plan, µm².
fn off(a: Vec3, b: Vec3) -> i128 {
    let (x, z) = (
        i128::from(a.x) - i128::from(b.x),
        i128::from(a.z) - i128::from(b.z),
    );
    x * x + z * z
}

/// The square of how far `p` is from the outline of `load` lying along `axis` with its middle at `at`, on the plan, µm².
fn beside_load(load: &Load, axis: [i64; 2], p: Vec3, at: Vec3) -> i128 {
    let axis = axis.map(i128::from);
    let long = (axis[0].pow(2) + axis[1].pow(2)).isqrt().max(1);
    let [x, z] = [p.x - at.x, p.z - at.z].map(i128::from);
    let along = (x * axis[0] + z * axis[1]).abs() / long;
    let across = (x * axis[1] - z * axis[0]).abs() / long;
    let past = |far: i128, half: i64| (far - i128::from(half)).max(0).pow(2);
    past(along, load.half_length) + past(across, load.half_width)
}

/// Whether two points are on one floor.
fn level(a: Vec3, b: Vec3) -> bool {
    (a.y - b.y).abs() < skills::route::LEVEL
}

/// Where the two on the ground stand who have the part `beside` its place, each its of `ends` along it from its middle.
fn below(goes: &Goes, ends: [i64; 2], beside: Vec3) -> Option<Stations> {
    let axis = goes.load.lies_along(goes.at.1).ok()??;
    let middle = goes.at.0.plus(goes.at.1.rotate(goes.load.middle).ok()?);
    let middle = middle.ok()?.plus(beside).ok()?;
    let at = |along: i64| {
        let [x, z] = Load::stand_at([middle.x, middle.z], axis, [along, 0]);
        let look = yaw_toward([middle.x - x, middle.z - z]).ok()?;
        Some((goes.ground, Vec3::new(x, goes.level, z), look))
    };
    ends.into_iter().map(at).collect()
}

/// The farther of `p` from a grip at `hold`, seated and `beside` that, µm² on the plan.
fn worst(p: Vec3, hold: Vec3, beside: Vec3) -> i128 {
    let there = Vec3::new(hold.x + beside.x, hold.y, hold.z + beside.z);
    off(p, hold).max(off(p, there))
}

/// Whether floor `top` is over any of a part, or nearer to it than [`BESIDE_STEP`], whose middle is at `at` and whose
/// halves along `axis` and across it are `half`: as near to its ends as to its sides, however wide it is.
fn reaches_over(top: &Surface, at: [i64; 2], axis: [i64; 2], [long, wide]: [i64; 2]) -> bool {
    // Most lie well beside each other: seen from how far each goes to either side.
    let corners = [[-long, -wide], [-long, wide], [long, -wide], [long, wide]];
    let corners = corners.map(|c| Load::stand_at(at, axis, c));
    let beside = (0..2).any(|k| {
        let part = corners.map(|c| c[k]);
        let floor = || top.ring.iter().map(|p| p[k]);
        let far = 2 * BESIDE_STEP;
        floor().all(|f| part.iter().all(|p| *p > f + far))
            || floor().all(|f| part.iter().all(|p| *p < f - far))
    });
    if beside {
        return false;
    }
    let tried = |half: i64| [-half, -half / 2, 0, half / 2, half];
    tried(long).into_iter().any(|along| {
        tried(wide).into_iter().any(|across| {
            let [x, z] = Load::stand_at(at, axis, [along, across]);
            let p = Vec3::new(x, top.y, z);
            stood_on(std::slice::from_ref(top), p, BESIDE_STEP)
        })
    })
}

/// Where a part comes level with its place, tried beside it out to `most`, the nearest first: to either side of its
/// length `axis` and beyond either end, straight or some way aside.
fn tries(axis: [i64; 2], most: i64) -> Vec<Vec3> {
    let mut all: Vec<(i128, i64, Vec3)> = (1..=most / BESIDE_STEP)
        .flat_map(|k| ASIDES.into_iter().flat_map(move |a| [(k, a), (k, -a)]))
        .flat_map(|(k, a)| {
            let d = k * BESIDE_STEP;
            [[a, d], [a, -d], [d, a], [-d, a]].map(|place| {
                let [x, z] = Load::stand_at([0, 0], axis, place);
                let at = Vec3::new(x, 0, z);
                (off(at, Vec3::ZERO), a.abs(), at)
            })
        })
        .collect();
    all.sort_unstable_by_key(|(far, aside, at)| (*far, *aside, at.x, at.z));
    all.dedup();
    all.into_iter().map(|(.., at)| at).collect()
}

/// The way of a part into its place once it has the place's height: how far beside the place it sets off, and at which
/// of the points from there to the place it rests on something.
struct Way {
    from: Vec3,
    rests: Vec<bool>,
}

impl Way {
    /// How far beside its place the part is at point `k` of `n`, the last its place.
    fn point(from: Vec3, k: usize, n: usize) -> Vec3 {
        let left = |v: i64| v * (n - k) as i64 / n.max(1) as i64;
        Vec3::new(left(from.x), 0, left(from.z))
    }

    fn at(&self, k: usize) -> Vec3 {
        Way::point(self.from, k, self.rests.len() - 1)
    }

    /// At how many of its points, from the first on, the part is held by those who stand at `feet`: by `crew` of them,
    /// or by one where it rests ([`crate::held_way::enough`]). As the put judges it, each takes the nearest free of its
    /// `grips` as soon as one is within `far`, and keeps it while it is, once. Those who raise it hold `theirs` until it
    /// is out of their reach: as it comes up the others are taken first.
    fn held(
        &self,
        (grips, theirs): (&[Vec3], &[usize]),
        crew: usize,
        feet: &[Vec3],
        far: i64,
    ) -> usize {
        let far = i128::from(far).pow(2);
        let mut has: Vec<(Option<usize>, bool)> = vec![(None, false); feet.len()];
        for (k, rests) in self.rests.iter().enumerate() {
            let d = self.at(k);
            let gap = |f: &Vec3, g: &Vec3| off(*f, Vec3::new(g.x + d.x, g.y, g.z + d.z));
            for (h, f) in has.iter_mut().zip(feet) {
                if h.0
                    .and_then(|g| grips.get(g))
                    .is_some_and(|g| gap(f, g) > far)
                {
                    *h = (None, true);
                }
            }
            for up in [k > 0, true] {
                for (i, f) in feet.iter().enumerate() {
                    if has.get(i) != Some(&(None, false)) {
                        continue;
                    }
                    let free = |g: &usize| {
                        has.iter().all(|h| h.0 != Some(*g)) && (up || !theirs.contains(g))
                    };
                    let near = (grips.iter().enumerate())
                        .filter(|(g, _)| free(g))
                        .map(|(g, at)| (gap(f, at), g))
                        .min();
                    if let Some((_, g)) = near.filter(|n| n.0 <= far)
                        && let Some(h) = has.get_mut(i)
                    {
                        h.0 = Some(g);
                    }
                }
            }
            let n = has.iter().filter(|h| h.0.is_some()).count();
            if !crate::held_way::enough(n, crew, || *rests) {
                return k;
            }
        }
        self.rests.len()
    }
}

/// The square of how near the two smallest of `sizes` stand to each other at the least, µm².
fn room_least(sizes: &[Size]) -> i128 {
    let pairs = sizes
        .iter()
        .flat_map(|a| sizes.iter().map(|b| a.apart_mm(*b)));
    i128::from(pairs.min().unwrap_or(0) * 1000).pow(2)
}

/// Places to stand at, asked for by where they lie.
struct Places {
    at: Vec<Vec3>,
    /// Those at each x, by z.
    rows: BTreeMap<i64, Vec<usize>>,
    /// From which z to which they lie.
    from_to: [i64; 2],
}

impl Places {
    fn new(at: Vec<Vec3>) -> Self {
        let mut rows: BTreeMap<i64, Vec<usize>> = BTreeMap::new();
        for (i, p) in at.iter().enumerate() {
            rows.entry(p.x).or_default().push(i);
        }
        for row in rows.values_mut() {
            row.sort_by_key(|i| at[*i].z);
        }
        let z = || at.iter().map(|p| p.z);
        let from_to = [z().min().unwrap_or(0), z().max().unwrap_or(0)];
        Places { at, rows, from_to }
    }

    /// Whether one of them is within `far` of `p` on the plan.
    fn any_about(&self, p: Vec3, far: i64) -> bool {
        let [from, to] = self.from_to;
        (from - far..=to + far).contains(&p.z) && self.about(p, far).next().is_some()
    }

    /// Those within `far` of `p` on the plan.
    fn about(&self, p: Vec3, far: i64) -> impl Iterator<Item = usize> + '_ {
        let rows = self.rows.range(p.x - far..=p.x + far);
        rows.flat_map(move |(x, row)| {
            let reach = (far * far - (x - p.x) * (x - p.x)).isqrt();
            let first = row.partition_point(|i| self.at[*i].z < p.z - reach);
            let row = row[first..].iter().copied();
            row.take_while(move |i| self.at[*i].z <= p.z + reach)
        })
    }
}

/// A way as it goes past those who stand still beside it, asked who holds the part ([`Way::held`], the same answer) for
/// many sets of them: only the points at which somebody gets or loses a grip are looked at.
struct Passing<'a> {
    grips: &'a [Vec3],
    /// Those of them that the two who raise it hold.
    theirs: &'a [usize],
    far: i64,
    /// Where the part is at each of its points.
    at: Vec<Vec3>,
    /// From each point on, the first at which it rests on nothing.
    bare: Vec<usize>,
}

/// One who stands at a place.
struct One {
    place: usize,
    foot: Vec3,
    /// How near the nearest grip stays, µm² ([`worst`]).
    gap: i128,
    /// From which point of the way to which each grip is within reach: at all between, for the way is straight.
    reach: Vec<Option<(usize, usize)>>,
}

impl<'a> Passing<'a> {
    fn new(way: &Way, (grips, theirs): (&'a [Vec3], &'a [usize]), far: i64) -> Self {
        let end = way.rests.len();
        let mut bare = vec![end; end];
        let mut next = end;
        for (k, rests) in way.rests.iter().enumerate().rev() {
            next = if *rests { next } else { k };
            bare[k] = next;
        }
        Passing {
            grips,
            theirs,
            far,
            at: (0..end).map(|k| way.at(k)).collect(),
            bare,
        }
    }

    /// How far `foot` is from grip `g` at point `k`, µm² on the plan.
    fn gap(&self, foot: Vec3, g: usize, k: usize) -> i64 {
        let (g, d) = (self.grips[g], self.at[k]);
        let (x, z) = (foot.x - g.x - d.x, foot.z - g.z - d.z);
        x * x + z * z
    }

    fn one(&self, place: usize, foot: Vec3) -> One {
        let within = |g: usize| {
            let mut all = (0..self.at.len()).filter(|k| self.gap(foot, g, *k) <= self.far.pow(2));
            let first = all.next()?;
            Some((first, all.next_back().unwrap_or(first)))
        };
        let from = self.at.first().copied().unwrap_or(Vec3::ZERO);
        let gaps = self.grips.iter().map(|g| worst(foot, *g, from));
        One {
            place,
            foot,
            gap: gaps.min().unwrap_or(0),
            reach: (0..self.grips.len()).map(within).collect(),
        }
    }

    /// [`Way::held`] by those of `who`.
    fn held(&self, crew: usize, who: &[&One]) -> usize {
        let end = self.at.len();
        let mut has: Vec<(Option<usize>, bool)> = vec![(None, false); who.len()];
        let mut k = 0;
        while k < end {
            for (h, one) in has.iter_mut().zip(who) {
                let last = h.0.and_then(|g| one.reach[g]).map(|w| w.1);
                if last.is_some_and(|last| last < k) {
                    *h = (None, true);
                }
            }
            for up in [k > 0, true] {
                for (i, one) in who.iter().enumerate() {
                    if has[i] != (None, false) {
                        continue;
                    }
                    let free = |g: &usize| {
                        has.iter().all(|h| h.0 != Some(*g)) && (up || !self.theirs.contains(g))
                    };
                    let there = |g: &usize| one.reach[*g].is_some_and(|w| w.0 <= k && k <= w.1);
                    let near = (0..self.grips.len()).filter(|g| there(g) && free(g));
                    let near = near.min_by_key(|g| (self.gap(one.foot, *g, k), *g));
                    has[i].0 = near;
                }
            }
            let n = has.iter().filter(|h| h.0.is_some()).count();
            // Where somebody loses a grip next, or may get one.
            let next = has.iter().zip(who).filter_map(|(h, one)| match h {
                (Some(g), _) => one.reach[*g].map(|w| w.1 + 1),
                (None, true) => None,
                (None, false) => {
                    let from = one.reach.iter().flatten().map(|w| w.0);
                    from.filter(|from| *from > k).min()
                }
            });
            let next = next.min().unwrap_or(end).min(end);
            // The first point until there at which so many are not enough ([`crate::held_way::enough`]).
            let lost = match n {
                0 => k,
                n if n < crew => self.bare[k],
                _ => end,
            };
            if lost < next {
                return lost;
            }
            k = next;
        }
        end
    }
}

/// Which of `places` those above stand at to hold a part all along `way`, the n-th for the n-th of `sizes`, who has to
/// stand there (`stands`, by place and n). Two who carry it are placed together, where they hold it longest: the best
/// place for one alone may leave the other none beside them. Any more come one by one, each where the others would lose
/// it. Of places as good the nearest to its grips. None where they lose it all the same.
fn held_from(
    way: &Way,
    grips: (&[Vec3], &[usize]),
    crew: usize,
    (places, sizes): (&Places, &[Size]),
    mut stands: impl FnMut(usize, usize) -> bool,
) -> Option<Vec<usize>> {
    let far = GRIP_REACH - SPARE + reach_all(sizes);
    let at = &places.at;
    // The places from which a grip is reached as the part is at point `k` of its way, for the n-th.
    let mut near = |k: usize, n: usize| -> Vec<usize> {
        let d = way.at(k);
        let about = |g: &Vec3| places.about(Vec3::new(g.x + d.x, 0, g.z + d.z), far);
        let mut all: Vec<usize> = grips.0.iter().flat_map(about).collect();
        all.sort_unstable();
        all.dedup();
        all.retain(|i| stands(*i, n));
        all
    };
    let apart = |(i, n): (usize, usize), (j, m): (usize, usize)| {
        let room = sizes[n].apart_mm(sizes[m]) * 1000 + skills::route::AT_SPOT;
        off(at[i], at[j]) >= i128::from(room).pow(2)
    };
    // Nobody reaches it as it sets off or in its place, or not enough of them where it still rests on nothing: no set of
    // places holds it.
    let bare = way.rests.iter().rposition(|rests| !rests);
    let enough = |all: Vec<usize>| {
        crew.min(sizes.len()) < 2
            || (all.iter()).any(|i| all.iter().any(|j| off(at[*i], at[*j]) >= room_least(sizes)))
    };
    let ones = near(0, 0);
    if ones.is_empty()
        || near(way.rests.len() - 1, 0).is_empty()
        || bare.is_some_and(|k| !enough(near(k, 0)))
    {
        return None;
    }
    let passing = Passing::new(way, grips, far);
    let one = |i: usize| passing.one(i, at[i]);
    // Those who hold it longest, and of those the nearest to its grips.
    let (mut held, mut set) = match crew.min(sizes.len()) {
        0 => return None,
        1 => {
            let ones = ones.into_iter().map(one);
            let best = ones.map(|a| (passing.held(1, &[&a]), a));
            let (held, a) =
                best.min_by_key(|(held, a)| (std::cmp::Reverse(*held), a.gap, a.place))?;
            (held, vec![a])
        }
        _ => {
            let ones: Vec<One> = ones.into_iter().map(one).collect();
            let others: Vec<One> = near(0, 1).into_iter().map(one).collect();
            let alike = sizes[0] == sizes[1];
            let pairs = ones
                .iter()
                .flat_map(|a| others.iter().map(move |b| (a, b)))
                .filter(|(a, b)| a.place < b.place || !alike)
                .filter(|(a, b)| apart((a.place, 0), (b.place, 1)));
            let best = pairs.map(|(a, b)| (passing.held(2, &[a, b]), a, b));
            let (held, a, b) = best.min_by_key(|(held, a, b)| {
                (std::cmp::Reverse(*held), a.gap + b.gap, a.place, b.place)
            })?;
            (held, vec![one(a.place), one(b.place)])
        }
    };
    while set.len() < crew || held < way.rests.len() {
        let n = set.len();
        if held == 0 || n >= sizes.len().min(MOST_ABOVE) {
            return None;
        }
        // As many as carry it take it as it comes up.
        let from = if n < crew { 0 } else { held };
        let next = near(from, n)
            .into_iter()
            .filter(|i| (set.iter().enumerate()).all(|(m, a)| apart((*i, n), (a.place, m))));
        let next = next.map(one).map(|a| {
            let held = {
                let all: Vec<&One> = set.iter().chain([&a]).collect();
                passing.held(crew.min(all.len()), &all)
            };
            (held, a)
        });
        let (longer, a) =
            next.min_by_key(|(held, a)| (std::cmp::Reverse(*held), a.gap, a.place))?;
        if n >= crew && longer <= held {
            return None;
        }
        held = longer;
        set.push(a);
    }
    Some(set.into_iter().map(|a| a.place).collect())
}

/// Who of those above gets which place, by how far in from where their floor is come onto each place lies (`depths`) and
/// each of them is (`who`: how far in one stands there already, or how far one has to go until there). Nobody can go past
/// another there: the farthest in is for whoever stands farthest in, the next for the next, and those who are still to
/// come take the rest in the order in which they arrive. The place of each.
fn one_behind_another(who: &[Result<i128, i128>], depths: &[i128]) -> Vec<usize> {
    let mut first: Vec<usize> = (0..who.len()).collect();
    first.sort_by_key(|i| match who[*i] {
        Ok(deep) => (0, -deep),
        Err(far) => (1, far),
    });
    let mut deepest: Vec<usize> = (0..depths.len()).collect();
    deepest.sort_by_key(|k| -depths[*k]);
    let mut out: Vec<(usize, usize)> = first.into_iter().zip(deepest).collect();
    out.sort_unstable();
    out.into_iter().map(|(_, k)| k).collect()
}

/// The orders in which those whose bodies are `of` may be asked to hand a part up, by index, beside the one they stand in:
/// each two of them who differ as the two who raise it, either way round, then the others, the least first. Those alike
/// are asked once, and the two who come first now before the others.
pub(super) fn orders<T: Ord + Copy>(of: &[T]) -> Vec<Vec<usize>> {
    let as_they_are: Vec<usize> = (0..of.len()).collect();
    let alike = |order: &[usize]| order.iter().map(|k| of[*k]).collect::<Vec<T>>();
    let mut asked = BTreeSet::from([alike(&as_they_are)]);
    let pairs = as_they_are.iter();
    let mut pairs: Vec<[usize; 2]> = pairs
        .flat_map(|i| as_they_are.iter().map(|j| [*i, *j]))
        .filter(|[i, j]| i != j)
        .collect();
    pairs.sort_by_key(|pair| pair.iter().filter(|k| **k > 1).count());
    let mut out = Vec::new();
    for pair in pairs {
        let mut rest: Vec<usize> = as_they_are.clone();
        rest.retain(|k| !pair.contains(k));
        rest.sort_by_key(|k| (of[*k], *k));
        let order: Vec<usize> = pair.into_iter().chain(rest).collect();
        if asked.insert(alike(&order)) {
            out.push(order);
        }
    }
    out
}

/// How one who is asked to hand a part up comes in line ([`orders`]): whether it is shorter than most, and how large.
pub(super) type Asks = (bool, Frame);

/// A place of a build that a part is handed up to, whether as if no stranger stood there, and how large those are who
/// would do it.
type Place = (Id, u64, bool, Vec<Frame>);

/// What a plan was made for. The same again gives the same plan.
#[derive(PartialEq, Eq)]
struct Asked {
    /// The part's kind and turn in its place.
    part: (String, Quat),
    /// How many parts stand in the build.
    built: usize,
    /// Where others stand on the floors there: nobody is sent to stand in them.
    others: Vec<Vec3>,
}

/// Where those above stand to hand a part up to a place, if anywhere, and what that was asked for: when, and on which
/// versions of the ground there and of the floors over it.
struct Plan {
    asked: Asked,
    floors: Vec<u64>,
    made: Micros,
    stands: Option<Over>,
}

/// Where a part is handed over: how far beside its place those below raise it or get it back, and where those above
/// stand.
type Over = (Vec3, Stations);

/// Once something else has moved on its ground, a plan is made anew this long after it was made: what is moved elsewhere
/// voids none, and what is in the way of the part is seen as it is raised.
const MADE_AGAIN: Micros = 10_000_000;

/// How long after every order of a build's members was asked for, and none was better, they are asked for again.
const ASKED_AGAIN: Micros = 2_000_000;

/// The [`Plan`] for each [`Place`]. At most one look round a place is made in a pass, in the whole world: it takes long.
#[derive(Default)]
pub(super) struct Plans(std::sync::Mutex<Kept>);

#[derive(Default)]
struct Kept {
    plans: BTreeMap<Place, Plan>,
    /// One look round was made in this pass.
    looked: bool,
    /// The build whose turn it is next: it had to wait for one.
    next: Option<Id>,
    /// A plan that was asked for is still to be made.
    put_off: bool,
    /// One was asked for that finds those who were to do it no place, or takes more than they are.
    none: bool,
    /// Others are to be asked for a place that some had no way to.
    others: bool,
    /// When all of a build's members were last asked for in every order ([`orders`]) and none was better, and who they
    /// were.
    asked: BTreeMap<Id, (Micros, Vec<Asks>)>,
}

impl Kept {
    fn turn(&mut self, build: Id) -> bool {
        let turn = !self.looked && self.next.is_none_or(|n| n == build);
        if turn {
            (self.looked, self.next) = (true, None);
        } else {
            self.next.get_or_insert(build);
        }
        turn
    }
}

impl Plans {
    /// A new pass begins, with one more look round. A build whose turn it was and that asked for none has had it.
    pub(super) fn next_pass(&mut self) {
        if let Ok(kept) = self.0.get_mut() {
            if !kept.looked {
                kept.next = None;
            }
            kept.looked = false;
        }
    }

    /// Whether `build` has this pass's look round, which is taken then. Else it has the next one, or whoever waited first.
    pub(super) fn turn(&self, build: Id) -> bool {
        self.0.lock().map_or(true, |mut kept| kept.turn(build))
    }

    /// Whether a plan that was asked for since this was last read is still to be made: what was chosen without it is
    /// not to be gone by.
    pub(super) fn put_off(&self) -> bool {
        (self.0.lock()).is_ok_and(|mut kept| std::mem::take(&mut kept.put_off))
    }

    /// [`Plans::put_off`], which is still to be read.
    pub(super) fn waits(&self) -> bool {
        self.0.lock().is_ok_and(|kept| kept.put_off)
    }

    /// Notes that what was chosen in this pass is not to be gone by ([`Plans::put_off`]).
    pub(super) fn puts_off(&self) {
        if let Ok(mut kept) = self.0.lock() {
            kept.put_off = true;
        }
    }

    /// The plan that was asked for takes more than the build has.
    pub(super) fn takes_more(&self) {
        if let Ok(mut kept) = self.0.lock() {
            kept.none = true;
        }
    }

    /// Notes that others of the build are to be asked, in every order ([`orders`]).
    pub(super) fn asks_for_others(&self) {
        if let Ok(mut kept) = self.0.lock() {
            (kept.none, kept.others) = (true, true);
        }
    }

    /// Whether others were to be asked since this was last read for a place that some had no way to.
    pub(super) fn for_others(&self) -> bool {
        (self.0.lock()).is_ok_and(|mut kept| std::mem::take(&mut kept.others))
    }

    /// Whether since this was last read a plan was asked for that finds those who were to do it no place, or takes more
    /// than they are.
    pub(super) fn found_none(&self) -> bool {
        (self.0.lock()).is_ok_and(|mut kept| std::mem::take(&mut kept.none))
    }

    /// Whether the members of `plan`, `all` of them, are to be asked for in every order: not again so soon after none was
    /// better for the same.
    pub(super) fn asks_others(&self, plan: Id, all: &[Asks], now: Micros) -> bool {
        let again = |(at, who): &(Micros, Vec<Asks>)| now - at >= ASKED_AGAIN || who != all;
        (self.0.lock()).is_ok_and(|kept| kept.asked.get(&plan).is_none_or(again))
    }

    /// Notes that no other order of them is better.
    pub(super) fn no_other(&self, plan: Id, all: Vec<Asks>, now: Micros) {
        if let Ok(mut kept) = self.0.lock() {
            kept.asked.insert(plan, (now, all));
        }
    }

    /// Whether place `slot` of `plan` is one that parts are handed up to.
    pub(super) fn handed(&self, plan: Id, slot: u64) -> bool {
        let there = |k: &Place| (k.0, k.1) == (plan, slot);
        (self.0.lock()).is_ok_and(|kept| kept.plans.keys().any(there))
    }

    /// The plan for `at`, made by `make` when none is kept for `asked`, or when that one is old ([`MADE_AGAIN`]) and one
    /// of its `floors` is not in the version it was then. None as well while it is still to be made
    /// ([`Plans::put_off`]).
    fn of(
        &self,
        at: Place,
        asked: Asked,
        (floors, now): (Vec<u64>, Micros),
        make: impl FnOnce() -> Option<Over>,
    ) -> Option<Over> {
        let Ok(mut kept) = self.0.lock() else {
            return make();
        };
        let old = kept.plans.get(&at).filter(|p| p.asked == asked);
        let holds = old.is_some_and(|p| p.floors == floors || now - p.made < MADE_AGAIN);
        let old = old.map(|p| p.stands.clone());
        if holds || !kept.turn(at.0) {
            kept.put_off |= old.is_none();
            kept.none |= old == Some(None);
            return old.flatten();
        }
        let stands = make();
        kept.none |= stands.is_none();
        let plan = Plan {
            asked,
            floors,
            made: now,
            stands: stands.clone(),
        };
        kept.plans.insert(at, plan);
        stands
    }

    pub(super) fn retain(&mut self, keep: impl Fn(&Id) -> bool) {
        if let Ok(kept) = self.0.get_mut() {
            kept.plans.retain(|(plan, ..), _| keep(plan));
            kept.asked.retain(|plan, _| keep(plan));
        }
    }

    /// Asks for a plan for place `slot` of `plan`, which finds nobody a place. Whether it was made.
    #[cfg(test)]
    pub(super) fn made(&self, (plan, slot): (Id, u64), when: (&[u64], Micros)) -> bool {
        let asked = Asked {
            part: (String::new(), Quat::IDENTITY),
            built: 0,
            others: Vec::new(),
        };
        let made = std::cell::Cell::new(false);
        let when = (when.0.to_vec(), when.1);
        self.of((plan, slot, false, Vec::new()), asked, when, || {
            made.set(true);
            None
        });
        made.get()
    }
}

/// One look round a pass in the whole world, each build in its turn. What is kept is not made again for what moves
/// elsewhere, until it is old.
#[test]
fn i9142_one_plan_is_made_in_a_pass_and_no_build_shuts_another_out() {
    let id = |n| Id::new(replica::ids::Scope([7; 16]), n).unwrap();
    let (a, b) = (id(1), id(2));
    let mut plans = Plans::default();
    assert!(plans.made((a, 1), (&[1], 0)) && !plans.put_off());
    assert!(!plans.made((a, 2), (&[1], 0)), "one was made");
    assert!(!plans.made((b, 1), (&[1], 0)), "in the whole world");
    assert!(!plans.turn(b), "nor a crew's own");
    assert!(plans.put_off() && !plans.put_off(), "said once");
    assert!(plans.handed(a, 1) && !plans.handed(b, 1));
    // The one that waited first has the next turn, then the other.
    plans.next_pass();
    assert!(!plans.turn(b));
    assert!(plans.made((a, 2), (&[1], 0)), "it waited first");
    assert!(!plans.turn(b));
    plans.next_pass();
    assert!(!plans.made((a, 3), (&[1], 0)), "the other's turn");
    assert!(plans.turn(b) && !plans.made((b, 1), (&[1], 0)));
    // Other orders of its members are asked for again after a while only.
    let usual = (false, (Size::Standard, 1_750));
    let (four, five) = ([usual; 4], [usual; 5]);
    assert!(plans.asks_others(a, &four, 0));
    plans.no_other(a, four.to_vec(), 0);
    let soon = ASKED_AGAIN - 1;
    assert!(!plans.asks_others(a, &four, soon) && plans.asks_others(b, &four, 0));
    // One more has joined: that is another crew.
    assert!(plans.asks_others(a, &five, soon) && plans.asks_others(a, &four, ASKED_AGAIN));
    // A turn that is not taken is over with its pass.
    plans.next_pass();
    plans.next_pass();
    assert!(plans.put_off() && plans.made((a, 3), (&[1], 0)));
    // The ground has changed: a plan stands until it is old, and then until there is a turn for it.
    plans.next_pass();
    assert!(!plans.made((a, 1), (&[2], MADE_AGAIN - 1)));
    assert!(plans.made((a, 1), (&[2], MADE_AGAIN)));
    assert!(!plans.made((a, 2), (&[2], MADE_AGAIN)));
    assert!(!plans.put_off(), "the old one serves");
    plans.next_pass();
    assert!(plans.made((a, 2), (&[2], MADE_AGAIN)));
    // So too when the ground is as it was and a floor over it has changed.
    let later = 2 * MADE_AGAIN;
    plans.next_pass();
    assert!(plans.made((b, 1), (&[2, 7], later)));
    plans.next_pass();
    assert!(!plans.made((b, 1), (&[2, 7], 2 * later)), "nothing moved");
    assert!(plans.made((b, 1), (&[2, 8], 2 * later)), "a floor did");
}

impl Engine {
    /// Loose part `part` as it goes into place `slot` of `plan`, when it is handed up to that: the first `carry` of `who`,
    /// who carry it, do not reach it there from the ground, and a floor of the build is there for others to take it over on.
    pub(super) fn handed_up<'a>(
        &'a self,
        tree: &Tree,
        b: &Bodies,
        (plan, slot): (Id, u64),
        part: Id,
        (carry, who): (usize, &[Id]),
    ) -> Option<Goes<'a>> {
        let ground = tree.node(tree.handle(plan)?)?.parent()?;
        // What lies on one of its floors is fetched down first.
        if lies_above(tree, part, (plan, ground)) {
            return None;
        }
        self.handed_over(tree, b, (plan, slot), part, (carry, who))
    }

    /// Part `part`, seated in place `slot` of `plan`, as it comes out of it, when it is handed down from there: the way
    /// it was handed up, run backwards. None where the first `carry` of `who` reach it from the ground, or no other floor
    /// of the build is there to stand on.
    pub(super) fn handed_down<'a>(
        &'a self,
        tree: &Tree,
        b: &Bodies,
        (plan, slot): (Id, u64),
        part: Id,
        (carry, who): (usize, &[Id]),
    ) -> Option<Goes<'a>> {
        tree.node(tree.handle(part)?)?.slot()?;
        self.handed_over(tree, b, (plan, slot), part, (carry, who))
    }

    fn handed_over<'a>(
        &'a self,
        tree: &Tree,
        b: &Bodies,
        (plan, slot): (Id, u64),
        part: Id,
        (carry, who): (usize, &[Id]),
    ) -> Option<Goes<'a>> {
        let ground = tree.node(tree.handle(plan)?)?.parent()?;
        let turned = lies(tree, part, ground)?.1;
        let mut goes = self.goes_in(tree, (plan, slot), (part, turned))?;
        let (hands, above) = who.split_at_checked(carry)?;
        goes.decks = self.decks(tree, b, &goes, (hands, above));
        (!goes.decks.is_empty()).then_some(goes)
    }

    /// Part `part`, turned as `turned` on the plan's ground now, as it goes into place `slot` of `plan`.
    fn goes_in<'a>(
        &'a self,
        tree: &Tree,
        (plan, slot): (Id, u64),
        (part, turned): (Id, Quat),
    ) -> Option<Goes<'a>> {
        let ph = tree.handle(plan)?;
        let (node, parent) = (tree.node(tree.handle(part)?)?, tree.node(ph)?);
        let ground = parent.parent()?;
        let stands = parent.place()?;
        let world = xform_to(tree, ph, tree.handle(ground)?).ok()?;
        let kind = node.kind().as_str().to_owned();
        let lies = lies(tree, part, ground)?;
        let turn = self.asm.as_ref()?.seating_turn(
            &kind,
            parent.kind().as_str(),
            Some(slot),
            turned,
            stands.orientation,
        );
        let at = world.point(slot_point(tree, ph, slot)?).ok()?;
        let mut goes = Goes {
            plan,
            ground,
            part,
            load: self.loads.get(plain(&kind))?,
            kind,
            at: (at, world.rot.then(turn.ok()?).ok()?),
            level: stands.position.y,
            lies,
            decks: Vec::new(),
            high: i64::MIN,
        };
        let holds = self.grips_there(&goes, true).into_iter().map(|h| h.y);
        goes.high = holds.max().unwrap_or(goes.high);
        Some(goes)
    }

    /// Where the part's grips are in its place, on the ground's frame: its crew's own, and with `over` the points only
    /// one apart from the crew takes it at.
    fn grips_there(&self, goes: &Goes, over: bool) -> Vec<Vec3> {
        let kind = plain(&goes.kind);
        let own = self.grips.get(kind).into_iter().flatten();
        let more = self.hand_overs.get(kind).filter(|_| over);
        own.chain(more.into_iter().flatten())
            .filter_map(|g| goes.at.0.plus(goes.at.1.rotate(g.at).ok()?).ok())
            .collect()
    }

    /// The floors of the build from which the part is taken into its place, when `hands`, who carry it, do not reach it
    /// there from the ground: none where they do. A floor is one of them if any of those `above` reaches it from there, or
    /// one as tall as most would: who of them does is asked for each place on it ([`Stands::fits`]).
    fn decks(
        &self,
        tree: &Tree,
        b: &Bodies,
        goes: &Goes,
        (hands, above): (&[Id], &[Id]),
    ) -> Vec<Deck> {
        let usual = sim::slots::standing_reach(Build::STANDARD);
        let least = b.slots.shared_reach(hands);
        let own = self.grips_there(goes, false);
        if !hand_down::beyond(&own, goes.level.saturating_add(least)) {
            return Vec::new();
        }
        let most = above
            .iter()
            .map(|m| b.slots.reach_of(*m))
            .fold(usual, i64::max);
        let holds = self.grips_there(goes, true);
        // From there one reaches it seated, and takes it while those below still hold it.
        let serves = |y: i64| {
            holds
                .iter()
                .all(|h| h.y - y <= most && h.y - y > -HOLD_BELOW)
                && y - HOLD_BELOW + SPARE < goes.level.saturating_add(least.max(usual))
        };
        let (Some(ph), Some(gh)) = (tree.handle(goes.plan), tree.handle(goes.ground)) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for part in tree.children(ph).unwrap_or(&[]) {
            // A part that comes out of its place is no floor to stand on for that.
            let thing = tree.node(*part);
            let Some(thing) = thing.filter(|n| n.slot().is_some() && n.id() != goes.part) else {
                continue;
            };
            let mut tops = floors_held(tree, thing.id(), goes.ground);
            tops.retain(|s| serves(s.y));
            if tops.is_empty() {
                continue;
            }
            for floor in tree.children(*part).unwrap_or(&[]) {
                if let Some(n) = tree.node(*floor)
                    && plain(n.kind().as_str()) == FLOOR
                    && let Ok(to) = xform_to(tree, *floor, gh)
                {
                    out.push(Deck {
                        node: n.id(),
                        to,
                        tops: tops.clone(),
                    });
                }
            }
        }
        out
    }

    /// Whether no floor of the build is over the part `beside` its place, where it is on its way up.
    fn no_floor_over(goes: &Goes, axis: [i64; 2], middle: Vec3, beside: Vec3) -> bool {
        let at = [middle.x + beside.x, middle.z + beside.z];
        let half = [goes.load.half_length, goes.load.half_width];
        let mut tops = goes.decks.iter().flat_map(|d| &d.tops);
        !tops.any(|s| reaches_over(s, at, axis, half))
    }

    /// How far beside its place the crew `hands` raises the part, each at its of `feet` from the part's middle, and what
    /// `serves` says of the way in from there: the first way that serves, the nearest first, one with [`ROOM`] about the
    /// crew before one without. Only those are asked at all from which somebody above reaches the part as it sets off
    /// (`near`, by how far beside its place it is). Straight up beside the place before a way in steps
    /// ([`crate::assembly`]'s `over`), where the crew stands farther out and steps the part in over its heads as far as it
    /// reaches.
    fn ways_in<T: Clone>(
        &self,
        (tree, b): (&Tree, &Bodies),
        goes: &Goes,
        (hands, feet, others): (&[Id], [Vec3; 2], &[Vec3]),
        near: impl Fn(Vec3) -> bool,
        serves: impl Fn(&Way) -> Option<T>,
    ) -> Option<(Vec3, T)> {
        let load = goes.load;
        let axis = load.lies_along(goes.at.1).ok()??;
        let middle = goes.at.0.plus(goes.at.1.rotate(load.middle).ok()?).ok()?;
        let node = load.lying(goes.at).ok()?;
        let fixed = bay_fixed(
            tree,
            &self.loads,
            goes.ground,
            goes.plan,
            goes.part,
            goes.level,
        )?;
        let beside = |d: Vec3, y: i64| (Vec3::new(node.0.x + d.x, y, node.0.z + d.z), node.1);
        // Whether each of them can stand at a point: the places tried lie on one grid, so the same are asked for again.
        let known: RefCell<BTreeMap<(Id, i64, i64), bool>> = RefCell::default();
        // #11082: nor where one of the `others` stands on the ground, or over them. Where no way keeps the part that far
        // off, one that passes by their shoulder serves (`close`): how the lift goes past them is judged as it goes.
        let low = Vec3::new(0, goes.level, 0);
        let others: Vec<Vec3> = others.iter().copied().filter(|o| level(*o, low)).collect();
        let apart = i128::from(Size::Standard.apart_mm(Size::Standard) * 1000).pow(2);
        let clear_of = |d: Vec3, close: bool| {
            let radius = Size::Standard.radius_mm() * 1000;
            let under = i128::from(if close {
                radius - SPARE
            } else {
                radius + SPARE
            })
            .pow(2);
            let at = Vec3::new(middle.x + d.x, 0, middle.z + d.z);
            let mut feet = feet.iter().map(|f| Vec3::new(at.x + f.x, 0, at.z + f.z));
            others
                .iter()
                .all(|o| beside_load(load, axis, *o, at) >= under)
                && feet.all(|f| others.iter().all(|o| off(*o, f) >= apart))
        };
        let stands = |d: Vec3, room: i64, close: bool| {
            clear_of(d, close)
                && hands.iter().zip(feet).all(|(who, foot)| {
                    let p = Vec3::new(middle.x + d.x + foot.x, goes.level, middle.z + d.z + foot.z);
                    let body = b.runner.controller.body(*who);
                    let at = |p: Vec3| {
                        *known
                            .borrow_mut()
                            .entry((*who, p.x, p.z))
                            .or_insert_with(|| {
                                let spot = body.and_then(|m| b.town.walk_spot(m, goes.ground, p));
                                spot.is_some_and(|q| {
                                    off(p, q) <= i128::from(skills::route::AT_SPOT).pow(2)
                                })
                            })
                    };
                    let round = [(room, 0), (-room, 0), (0, room), (0, -room)];
                    at(p)
                        && (room == 0
                            || (round.iter()).all(|(x, z)| at(Vec3::new(p.x + x, p.y, p.z + z))))
                })
        };
        // Where each of them holds it, from its middle.
        let holds = end_contacts(load)?.map(|along| {
            let [x, z] = Load::stand_at([0, 0], axis, [along, 0]);
            Vec3::new(x, 0, z)
        });
        let far = i128::from(GRIP_REACH - SPARE).pow(2);
        // Whether they reach it over the heads of both, where it goes in level: one much taller than the other, or one
        // shorter than the room every body has to its head, can't step it in.
        let head = |m: &Id| body_room(&b.runner.controller, *m).high * 1000;
        let (_, band) = outline_at(load, (Vec3::ZERO, node.1), 0).ok()?;
        let grips = self.grips_there(goes, false).into_iter();
        let hold = grips.map(|g| g.y - node.0.y).max()?;
        let over = hands.iter().map(head).max()? - band[0] + hold;
        let steps_in = over <= b.slots.shared_reach(hands);
        // The place farther out than `from` from which they step it in to there.
        let farther = |from: Vec3, room: i64, close: bool| {
            let out = i64::try_from(off(from, Vec3::ZERO).isqrt()).ok()?;
            let step = |t: i64| Vec3::new(from.x * t / out, 0, from.z * t / out);
            let reached = |t: i64| {
                feet.iter().all(|f| {
                    let gap = holds.iter().map(|h| {
                        let d = step(t);
                        off(*f, Vec3::new(h.x - d.x, 0, h.z - d.z))
                    });
                    gap.min().is_some_and(|g| g <= far)
                })
            };
            let there = (1..=GRIP_REACH / STAND_STEP).map(|k| k * STAND_STEP);
            (there.take_while(|t| reached(*t)))
                .filter_map(|t| from.plus(step(t)).ok())
                .find(|d| stands(*d, room, close))
        };
        let ways: Vec<Vec3> = tries(axis, load.half_length + 2 * GRIP_REACH)
            .into_iter()
            .filter(|d| near(*d) && Engine::no_floor_over(goes, axis, middle, *d))
            .collect();
        let mut served: Vec<Option<Option<T>>> = vec![None; ways.len()];
        let kinds = [(false, ROOM), (false, 0), (true, ROOM), (true, 0)];
        let closer = kinds.map(|(in_steps, room)| (in_steps, room, true));
        let clear = kinds.map(|(in_steps, room)| (in_steps, room, false));
        let closer = closer.into_iter().filter(|_| !others.is_empty());
        for (in_steps, room, close) in clear.into_iter().chain(closer) {
            if in_steps && !steps_in {
                continue;
            }
            for (&from, served) in ways.iter().zip(&mut served) {
                if matches!(served, Some(None)) {
                    continue;
                }
                let raised = match in_steps {
                    false => Some(from).filter(|d| stands(*d, room, close)),
                    true => farther(from, room, close),
                };
                let Some(raised) = raised else { continue };
                let got = served.get_or_insert_with(|| {
                    let n = (off(from, Vec3::ZERO).isqrt() / BESIDE_STEP as i128) as usize + 1;
                    let rests = |k| {
                        let at = beside(Way::point(from, k, n), node.0.y);
                        node_bears(&fixed, load, goes.level, at).unwrap_or(false)
                    };
                    serves(&Way {
                        from,
                        rests: (0..=n).map(rests).collect(),
                    })
                });
                let Some(got) = got else { continue };
                let (low, high) = (goes.level + load.carried, beside(raised, node.0.y));
                let clear = |a, b| node_way(&fixed, load, goes.level, a, b).is_ok();
                if clear(beside(raised, low), high) && clear(high, node) {
                    return Some((raised, got.clone()));
                }
            }
        }
        if !others.is_empty() {
            let m = |d: Vec3| (d.x / 1000, d.z / 1000);
            let mut why: BTreeMap<&str, Vec<(i64, i64)>> = BTreeMap::new();
            for (&d, served) in ways.iter().zip(&served) {
                let raised = Some(d).filter(|d| stands(*d, 0, true)).or_else(|| farther(d, 0, true));
                let w = match (raised, served) {
                    (None, _) if !clear_of(d, true) => "stranger",
                    (None, _) => "crew stands nowhere",
                    (_, Some(None)) => "none above hold it",
                    (_, None) => "not asked",
                    _ => "meets something",
                };
                why.entry(w).or_default().push(m(d));
            }
            let all = tries(axis, load.half_length + 2 * GRIP_REACH);
            let floor = all.iter().filter(|d| !Engine::no_floor_over(goes, axis, middle, **d)).count();
            println!("WAYSIN {} at {:?} others {:?}: {} tried, {floor} over a floor, {} reached; {:?}", replica::world_model::show(goes.part), m(middle), others.iter().map(|o| m(*o)).collect::<Vec<_>>(), all.len(), ways.len(), why.iter().map(|(k, v)| (k, v.len(), v.iter().filter(|p| p.0.abs() >= 1800 && p.0 % 100 == 0).collect::<Vec<_>>())).collect::<Vec<_>>());
            for side in [-1i64, 1] {
                for aside in [0i64, 300, 600, 900, 1200, 1500] {
                    let d = Vec3::new(side * 2_000_000, 0, aside * 1000);
                    let at: Vec<_> = hands.iter().zip(feet).map(|(who, f)| {
                        let p = Vec3::new(middle.x + d.x + f.x, goes.level, middle.z + d.z + f.z);
                        let spot = b.runner.controller.body(*who).and_then(|m| b.town.walk_spot(m, goes.ground, p));
                        (m(p), spot.map(m))
                    }).collect();
                    println!("  SIDE {:?} near {} floor {} stands {:?} {at:?}", m(d), near(d), !Engine::no_floor_over(goes, axis, middle, d), (stands(d, 0, false), stands(d, 0, true), farther(d, 0, true).map(m)));
                }
            }
        }
        None
    }

    /// The grips a part is taken over at, in its place, and which of them the two who raise it hold.
    fn taken_at(&self, goes: &Goes) -> Option<(Vec<Vec3>, Vec<usize>)> {
        let axis = goes.load.lies_along(goes.at.1).ok()??;
        let middle = goes
            .at
            .0
            .plus(goes.at.1.rotate(goes.load.middle).ok()?)
            .ok()?;
        let grips = self.grips_there(goes, true);
        let own = self.grips_there(goes, false).len();
        let theirs = end_contacts(goes.load)?.map(|along| {
            let [x, z] = Load::stand_at([middle.x, middle.z], axis, [along, 0]);
            let gap = |g: &Vec3| off(*g, Vec3::new(x, 0, z));
            let near = grips.iter().take(own).enumerate();
            near.min_by_key(|(k, g)| (gap(g), *k)).map(|(k, _)| k)
        });
        Some((grips, theirs.into_iter().flatten().collect()))
    }

    /// Where members go to take the part over on the floors of the build: as many as it takes to hold it from where it
    /// comes level with its place to the place itself. `crew` carry it, the first two of `who` its front and back, who
    /// stand `ends` along it from its middle; the rest of `who` go up. Nobody is sent to where one who is none of the
    /// build's `members` stands. Where no such place is, whoever of those stands where one would be otherwise. Not to be
    /// gone by while a plan is still to be made ([`Plans::put_off`]).
    pub(super) fn hand_up(
        &self,
        (tree, b): (&Tree, &Bodies),
        (plan, slot): (Id, u64),
        goes: &Goes,
        (crew, ends): (usize, [i64; 2]),
        (who, members): (&[Id], &[Member]),
        now: Micros,
    ) -> Result<Stations, Option<Id>> {
        self.pass_on(
            (tree, b),
            (plan, slot),
            goes,
            (crew, ends),
            (who, members),
            now,
        )
        .map(|(_, above)| above)
    }

    /// Where the crew and those above stand to hand a part down out of its place, the crew first: the places it was, or
    /// would have been, handed up from ([`Engine::hand_up`]). The part is in the hands of those above from its place to
    /// where it is over those of the crew.
    pub(super) fn hand_down(
        &self,
        (tree, b): (&Tree, &Bodies),
        (plan, slot): (Id, u64),
        goes: &Goes,
        (crew, ends): (usize, [i64; 2]),
        (who, members): (&[Id], &[Member]),
        now: Micros,
    ) -> Result<Stations, Option<Id>> {
        let (beside, above) = self.pass_on(
            (tree, b),
            (plan, slot),
            goes,
            (crew, ends),
            (who, members),
            now,
        )?;
        let mut places = below(goes, ends, beside).ok_or(None::<Id>)?;
        places.extend(above);
        Ok(places)
    }

    fn pass_on(
        &self,
        (tree, b): (&Tree, &Bodies),
        (plan, slot): (Id, u64),
        goes: &Goes,
        (crew, ends): (usize, [i64; 2]),
        (who, members): (&[Id], &[Member]),
        now: Micros,
    ) -> Result<Over, Option<Id>> {
        let c = &b.runner.controller;
        let parts = (tree.handle(plan)).and_then(|h| tree.children(h));
        let parts = parts.unwrap_or(&[]).iter();
        let parts = parts.filter(|p| tree.node(**p).is_some_and(|n| n.slot().is_some()));
        let built = parts.count();
        // What is laid on a floor of the build or taken off it opens and shuts places too, not the ground's alone.
        let floors: Vec<u64> = std::iter::once(goes.ground)
            .chain(goes.decks.iter().map(|d| d.node))
            .map(|n| b.town.versions.of(n))
            .collect();
        let others: Vec<(Id, Vec3)> = c
            .bodies()
            .filter(|m| m.linear == Vec3::ZERO && !members.iter().any(|k| k.body == m.id))
            .filter(|m| {
                let on = sim::index::place_of(m).0;
                on == goes.ground || goes.decks.iter().any(|d| d.node == on)
            })
            .filter_map(|m| Some((m.id, stands_on(tree, c, goes.ground, m.id).ok()?)))
            // #11082: on the ground too, as far off as its crew and the part come to be there.
            .filter(|(_, at)| {
                let far = 2 * goes.load.half_length + 3 * GRIP_REACH;
                off(*at, goes.at.0) <= i128::from(far).pow(2)
            })
            .collect();
        let near: Vec<Vec3> = others.iter().map(|o| o.1).collect();
        let ways = (crew, ends);
        let plan = |near: &[Vec3], alone| {
            let asked = Asked {
                part: (goes.kind.clone(), goes.at.1),
                built,
                others: near.to_vec(),
            };
            let sizes = who.iter().map(|m| frame_of(c, *m)).collect();
            let make = || self.taken_over((tree, b), goes, ways, who, near);
            (self.hand_up_plans).of(
                (plan, slot, alone, sizes),
                asked,
                (floors.clone(), now),
                make,
            )
        };
        let Some((beside, places)) = plan(&near, false) else {
            let places = (!others.is_empty()).then(|| plan(&[], true)).flatten();
            let places = places.map(|(beside, mut above)| {
                above.extend(below(goes, ends, beside).into_iter().flatten());
                above
            });
            let there = |(floor, p, _): &(Id, Vec3, Quat)| {
                let to = xform_to(tree, tree.handle(*floor)?, tree.handle(goes.ground)?).ok()?;
                to.point(*p).ok()
            };
            let places: Vec<Vec3> = places.iter().flatten().filter_map(there).collect();
            let gap = |at: Vec3| {
                let there = places.iter().filter(|p| level(**p, at));
                there.map(|p| off(*p, at)).min()
            };
            let in_way = others
                .iter()
                .filter_map(|(who, at)| Some((gap(*at)?, *who)));
            return Err(in_way.min().map(|(_, who)| who));
        };
        let above = who.get(crew..).unwrap_or(&[]);
        let turns = self.in_turn_above(tree, b, goes, above, &places);
        Ok((beside, turns.unwrap_or(places)))
    }

    /// [`Engine::hand_over`] thought out: with `near`, where others stand.
    fn taken_over(
        &self,
        (tree, b): (&Tree, &Bodies),
        goes: &Goes,
        (crew, ends): (usize, [i64; 2]),
        who: &[Id],
        near: &[Vec3],
    ) -> Option<Over> {
        let axis = goes.load.lies_along(goes.at.1).ok()??;
        let under = ends.map(|along| {
            let [x, z] = Load::stand_at([0, 0], axis, [along, 0]);
            Vec3::new(x, 0, z)
        });
        let (hands, above) = who.split_at_checked(crew)?;
        let (grips, theirs) = self.taken_at(goes)?;
        let stands =
            [STAND_STEP, STAND_FINE].map(|step| Stands::on(b, goes, near, step).with(hands));
        // The finer places are the others too.
        let [_, fine] = &stands;
        let open = fine.open_to(*above.first()?);
        let c = &b.runner.controller;
        let sizes: Vec<Size> = above.iter().map(|m| body_class(c, *m)).collect();
        let far = GRIP_REACH - SPARE + reach_all(&sizes);
        let reached = |from: Vec3| {
            let there = |g: &Vec3| Vec3::new(g.x + from.x, 0, g.z + from.z);
            let mut grips = grips.iter().map(there);
            grips.any(|g| open.any_about(g, far))
        };
        self.ways_in((tree, b), goes, (hands, under, near), reached, |way| {
            let mut all = stands.iter();
            all.find_map(|s| s.over(way, (&grips, &theirs), crew, above))
        })
    }

    /// `places` for those of `above` who go there, each its own ([`one_behind_another`]). None, and they stay as they are,
    /// for people of more than one size or height, each of whose places is for them, and where no way onto that floor is known.
    fn in_turn_above(
        &self,
        tree: &Tree,
        b: &Bodies,
        goes: &Goes,
        above: &[Id],
        places: &Stations,
    ) -> Option<Stations> {
        let c = &b.runner.controller;
        let who = above.get(..places.len())?;
        let first = *who.first()?;
        let size = body_class(c, first);
        if who.iter().any(|m| frame_of(c, *m) != frame_of(c, first)) {
            return None;
        }
        let gh = tree.handle(goes.ground)?;
        let there = |(floor, p): (Id, Vec3)| {
            let to = xform_to(tree, tree.handle(floor)?, gh).ok()?;
            to.point(p).ok()
        };
        // The floors walked on to from `floor`, and where they are come onto, on the plan's ground.
        let landing = |floor: Id| {
            let (floors, ways) = b.town.ways_onto(size, floor);
            let ways: Vec<Vec3> = ways.into_iter().filter_map(there).collect();
            (floors, ways)
        };
        let gap = |a: Vec3, b: &Vec3| off(a, *b).isqrt();
        let (floors, ways) = landing(places.first()?.0);
        let far = |p: Vec3| ways.iter().map(|w| gap(p, w)).min();
        let depths: Option<Vec<i128>> = (places.iter())
            .map(|(floor, p, _)| far(there((*floor, *p)).filter(|_| floors.contains(floor))?))
            .collect();
        let known: Option<Vec<Result<i128, i128>>> = (who.iter())
            .map(|m| {
                let on = sim::index::place_of(c.body(*m)?).0;
                let at = stands_on(tree, c, goes.ground, *m).ok()?;
                if floors.contains(&on) {
                    return far(at).map(Ok);
                }
                // From another floor one goes down first.
                let down = Some(on).filter(|on| *on != goes.ground);
                let down = down.map_or(Vec::new(), |on| landing(on).1).into_iter();
                let round = down.filter_map(|w| Some(gap(at, &w) + far(w)?)).min();
                round.or_else(|| far(at)).map(Err)
            })
            .collect();
        let turns = one_behind_another(&known?, &depths?);
        turns.into_iter().map(|k| places.get(k).copied()).collect()
    }

    /// Where crew `crew` raises `part`, which it holds by `carry` turned as `turned`, for those of it who stand on a floor
    /// above to take it over into place `slot` of `plan`: the pose of the carry there. The part may be held at an angle to
    /// the line its carriers stand on, as it lay when they took it. None for a crew with nobody above.
    pub(super) fn raises_beside(
        &self,
        tree: &Tree,
        b: &Bodies,
        crew: Id,
        (plan, slot): (Id, u64),
        (part, carry, turned): (Id, &Carry, Quat),
    ) -> Option<(Vec3, Quat)> {
        let c = &b.runner.controller;
        let all = self.activities.everyone(crew)?;
        let hands: Vec<Id> = self
            .activities
            .members(crew)?
            .iter()
            .map(|m| m.body)
            .collect();
        if hands.len() == all.len() {
            return None;
        }
        let mut goes = self.goes_in(tree, (plan, slot), (part, turned))?;
        let above = all.iter().map(|m| m.body).filter(|m| !hands.contains(m));
        let above: Vec<Id> = above.collect();
        let (feet, sizes): (Vec<Vec3>, Vec<Size>) = (above.iter())
            .filter_map(|m| {
                let at = stands_on(tree, c, goes.ground, *m).ok()?;
                Some((at, body_class(c, *m)))
            })
            .unzip();
        goes.decks = self.decks(tree, b, &goes, (&hands, &above));
        if feet.is_empty() || goes.decks.is_empty() {
            return None;
        }
        let (grips, theirs) = self.taken_at(&goes)?;
        // Each ended its walk a little off its place.
        let far = GRIP_REACH - SPARE / 3 + reach_all(&sizes);
        let (at, turn) = carry.load.lying(goes.at).ok()?;
        let from = |d: i64| turn.rotate(carry.place_from_node([d, 0]).ok()?).ok();
        let under = [from(carry.span / 2)?, from(-carry.span / 2)?];
        let near = |from: Vec3| {
            let there = |g: &Vec3| Vec3::new(g.x + from.x, 0, g.z + from.z);
            let gap = |g: &Vec3| feet.iter().map(|f| off(*f, there(g))).min();
            (grips.iter().filter_map(gap)).any(|gap| gap <= i128::from(far).pow(2))
        };
        let (d, ()) = self.ways_in((tree, b), &goes, (&hands, under, &[]), near, |way| {
            let held = way.held((&grips, &theirs), hands.len(), &feet, far);
            (held == way.rests.len()).then_some(())
        })?;
        Some((Vec3::new(at.x + d.x, at.y, at.z + d.z), turn))
    }
}

/// How much farther than most everyone of `sizes` reaches (#6521), µm: as the least wide of them does.
fn reach_all(sizes: &[Size]) -> i64 {
    sizes.iter().map(|s| s.reach_more_mm()).min().unwrap_or(0) * 1000
}

/// How large `body` is.
pub(super) fn frame_of(c: &Controller, body: Id) -> Frame {
    let build = c.build(body).unwrap_or(Build::STANDARD);
    (build.size, build.height_mm)
}

/// Whether `body` reaches less high than most.
pub(super) fn is_short(b: &Bodies, body: Id) -> bool {
    b.slots.reach_of(body) < sim::slots::standing_reach(Build::STANDARD)
}

/// Whether one `of` that size is wider or taller than most.
pub(super) fn is_large(of: Frame) -> bool {
    of.0 > Build::STANDARD.size || of.1 > Build::STANDARD.height_mm
}

/// The places on the floors of a build, and which of them a body of a size can stand on, read as they are asked for.
struct Stands<'a> {
    b: &'a Bodies,
    goes: &'a Goes<'a>,
    /// The places, in the ground's frame.
    places: Places,
    /// The floor each is on.
    on: Vec<usize>,
    /// How high those who raise the part reach over the ground, both of them.
    raised: i64,
    /// Where a body of a size and height stands for each, once it was asked for.
    known: RefCell<BTreeMap<Frame, Vec<Option<Option<Vec3>>>>>,
}

impl<'a> Stands<'a> {
    /// The places `step` apart that are clear of `others`, who stand there.
    fn on(b: &'a Bodies, goes: &'a Goes<'a>, others: &[Vec3], step: i64) -> Self {
        let room = i128::from(Size::Standard.apart_mm(Size::Standard) * 1000).pow(2);
        let (mut places, mut on) = (Vec::new(), Vec::new());
        for (deck, d) in goes.decks.iter().enumerate() {
            for top in &d.tops {
                // In whole steps from the part's place.
                let steps = |k: usize, from: i64| {
                    let all = || top.ring.iter().map(move |p| p[k] - from);
                    let (low, high) = (all().min().unwrap_or(0), all().max().unwrap_or(-1));
                    low.div_euclid(step)..=high.div_euclid(step)
                };
                let (x, z) = (goes.at.0.x, goes.at.0.z);
                for i in steps(0, x) {
                    for k in steps(1, z) {
                        let at = Vec3::new(x + i * step, top.y, z + k * step);
                        if stood_on(std::slice::from_ref(top), at, 0)
                            && others.iter().all(|o| !level(*o, at) || off(*o, at) >= room)
                        {
                            places.push(at);
                            on.push(deck);
                        }
                    }
                }
            }
        }
        Stands {
            b,
            goes,
            places: Places::new(places),
            on,
            raised: 0,
            known: RefCell::default(),
        }
    }

    /// The same for a part that `hands` raise.
    fn with(mut self, hands: &[Id]) -> Self {
        self.raised = self.b.slots.shared_reach(hands);
        self
    }

    /// Whether `body` at `cell` reaches the part in its place, and those who raise it bring it there: they hold it until
    /// it is taken over.
    fn fits(&self, cell: usize, body: Id) -> bool {
        self.places.at.get(cell).is_some_and(|at| {
            self.goes.high - at.y <= self.b.slots.reach_of(body)
                && at.y - self.goes.level - HOLD_BELOW + SPARE < self.raised
        })
    }

    /// The place `cell` in its floor's frame, for `body` to stand on; None where it cannot.
    fn spot(&self, cell: usize, body: Id) -> Option<Vec3> {
        let mut known = self.known.borrow_mut();
        let frame = frame_of(&self.b.runner.controller, body);
        let known = known.entry(frame).or_default();
        known.resize(self.on.len(), None);
        let known = known.get_mut(cell)?;
        let read = || {
            let d = self.goes.decks.get(*self.on.get(cell)?)?;
            let at = d.to.back(*self.places.at.get(cell)?).ok()?;
            let m = self.b.runner.controller.body(body)?;
            let spot = self.b.town.walk_spot(m, d.node, at)?;
            (off(spot, at) <= i128::from(skills::route::ON_SPOT).pow(2)).then_some(spot)
        };
        *known.get_or_insert_with(read)
    }

    /// Those of the places where `body` can stand and take the part over.
    fn open_to(&self, body: Id) -> Places {
        let open = |cell: &usize| self.fits(*cell, body) && self.spot(*cell, body).is_some();
        let cells = (0..self.places.at.len()).filter(open);
        Places::new(cells.map(|cell| self.places.at[cell]).collect())
    }

    /// Whether the part on its `way` runs into the head of `body` at `cell`: one so tall stands beside its way only.
    fn meets(&self, way: &Way, cell: usize, body: Id) -> Option<bool> {
        let (goes, at) = (self.goes, *self.places.at.get(cell)?);
        let (size, high) = frame_of(&self.b.runner.controller, body);
        if at.y + high * 1000 < goes.at.0.y {
            return Some(false);
        }
        let axis = goes.load.lies_along(goes.at.1).ok()??;
        let middle = goes.at.1.rotate(goes.load.middle).ok()?;
        let middle = goes.at.0.plus(middle).ok()?;
        let room = i128::from(size.radius_mm() * 1000 + SPARE).pow(2);
        Some((0..way.rests.len()).any(|k| {
            let d = way.at(k);
            let there = Vec3::new(middle.x + d.x, 0, middle.z + d.z);
            beside_load(goes.load, axis, at, there) < room
        }))
    }

    /// Where the first of `who` stand to hold the part all along `way` ([`held_from`]).
    fn over(
        &self,
        way: &Way,
        grips: (&[Vec3], &[usize]),
        crew: usize,
        who: &[Id],
    ) -> Option<Stations> {
        let c = &self.b.runner.controller;
        let sizes: Vec<Size> = who.iter().map(|m| body_class(c, *m)).collect();
        let set = held_from(way, grips, crew, (&self.places, &sizes), |cell, n| {
            who.get(n).is_some_and(|m| {
                self.fits(cell, *m)
                    && self.spot(cell, *m).is_some()
                    && self.meets(way, cell, *m) == Some(false)
            })
        })?;
        (set.into_iter().enumerate())
            .map(|(n, cell)| self.station(way, cell, *who.get(n)?))
            .collect()
    }

    /// Cell `cell` as a place to stand and look out to where the part comes from.
    fn station(&self, way: &Way, cell: usize, who: Id) -> Option<(Id, Vec3, Quat)> {
        let spot = self.spot(cell, who)?;
        let at = *self.places.at.get(cell)?;
        let d = self.goes.decks.get(*self.on.get(cell)?)?;
        let out = Vec3::new(at.x + way.from.x, at.y, at.z + way.from.z);
        let look = d.to.back(out).ok()?.minus(d.to.back(at).ok()?).ok()?;
        Some((d.node, spot, yaw_toward([look.x, look.z]).ok()?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MM: i64 = 1_000;

    fn way(out: i64, rests: impl Fn(i64) -> bool) -> Way {
        let from = Vec3::new(out * MM, 0, 0);
        let n = (out * MM / BESIDE_STEP) as usize + 1;
        let rests = (0..=n)
            .map(|k| rests(Way::point(from, k, n).x / MM))
            .collect();
        Way { from, rests }
    }

    fn at(x: i64, z: i64) -> Vec3 {
        Vec3::new(x * MM, 0, z * MM)
    }

    /// Two of a crew stand beside their new places after the part before, as near as counts as on them. For a part that
    /// comes out each is sent onto its very place, once for one plan and again for another. For one handed up nobody is:
    /// its crew raises it for them where they stand ([`Engine::raises_beside`]).
    #[test]
    fn i9142_one_beside_its_place_steps_onto_it_before_a_part_comes_out() {
        let id = |n| Id::new(replica::ids::Scope([7; 16]), n).unwrap();
        let place = |x: i64| (id(9), at(x, 0), Quat::IDENTITY);
        let plan = |x: i64, out: bool| {
            let lies = (at(0, 0), Quat::IDENTITY);
            let (who, places) = (vec![id(2), id(3)], vec![place(x), place(0)]);
            let planned = Planned::new((id(1), 3), lies, who, places);
            Planned {
                stepped: out.then(BTreeSet::new),
                ..planned
            }
        };
        let near = crate::bodies::ON_PLACE;
        let mut out = plan(500, true);
        assert!(out.steps_on(id(2), near) && out.steps_on(id(3), near));
        assert!(!out.steps_on(id(2), skills::route::AT_SPOT), "it is there");
        out.sent(id(2));
        assert!(!out.steps_on(id(2), near) && out.steps_on(id(3), near));
        let mut again = plan(500, true);
        again.follows(out);
        assert!(!again.steps_on(id(2), near), "the same places: once");
        let mut other = plan(700, true);
        other.follows(again);
        assert!(other.steps_on(id(2), near), "another place");
        assert!(!plan(500, false).steps_on(id(2), near), "handed up");
    }

    /// Two who go change places: each has the other's, is sent onto it anew, and nobody else's changes.
    #[test]
    fn i9142_two_who_hand_a_part_down_change_places() {
        let id = |n| Id::new(replica::ids::Scope([7; 16]), n).unwrap();
        let places = [0, 1, 2].map(|x| (id(9), at(500 * x, 0), Quat::IDENTITY));
        let who = vec![id(2), id(3), id(4)];
        let lies = (at(0, 0), Quat::IDENTITY);
        let mut planned = Planned::new((id(1), 3), lies, who.clone(), places.to_vec());
        planned.stepped = Some(who.into_iter().collect());
        planned.trade(id(2), id(4));
        assert_eq!(planned.who, [id(4), id(3), id(2)]);
        assert_eq!(planned.places, places);
        let near = crate::bodies::ON_PLACE;
        let on = [2, 3, 4].map(|n| planned.steps_on(id(n), near));
        assert_eq!(on, [true, false, true]);
    }

    /// Each two who differ raise it once either way round, with one of the two who come first before others, and those
    /// alike are asked once. The others follow, the narrowest first.
    #[test]
    fn i9142_every_two_who_differ_are_asked_to_raise_it_once() {
        assert!(orders(&[1, 1, 1, 1]).is_empty());
        assert!(orders::<i32>(&[]).is_empty() && orders(&[1]).is_empty());
        // Two large ones first: one of them beside a small one, then the small ones.
        let of = [2, 2, 1, 1, 1];
        let got = orders(&of);
        let two = |o: &Vec<usize>| (of[o[0]], of[o[1]]);
        assert_eq!(
            got.iter().map(two).collect::<Vec<_>>(),
            [(2, 1), (1, 2), (1, 1)]
        );
        assert_eq!(got[0], [0, 2, 3, 4, 1], "the large one last");
        let of = [1, 2, 3];
        assert_eq!(orders(&of).len(), 5, "all but the one they stand in");
    }

    /// A long part goes in 1.85 m along its length over an edge 0.6 m from its place's middle and rests on that from
    /// then on. Two at the edge hold its near end until it is out of their reach, and nobody takes it a second time.
    /// With a third beyond the middle it is held all the way.
    #[test]
    fn a_part_that_slides_far_is_held_by_one_beyond_too() {
        let grips = [(-890, -20), (-890, 20), (890, -20), (890, 20)].map(|(x, z)| at(x, z));
        let all = (&grips[..], &[][..]);
        let w = way(1_850, |x| x - 1_200 < 600);
        let edge = [at(570, -280), at(570, 280)];
        let two = w.held(all, 2, &edge, GRIP_REACH);
        // They let go of its near end 0.65 m past them, where its middle is 0.81 m from its place.
        let left = w.at(two).x / MM;
        assert!((750..=810).contains(&left), "{left} mm before its place");
        let three = [edge[0], edge[1], at(-300, -150)];
        assert_eq!(w.held(all, 2, &three, GRIP_REACH), w.rests.len());
        // Resting on nothing it takes two to its place.
        let bare = way(1_850, |_| false);
        assert!(bare.held(all, 2, &three, GRIP_REACH) < bare.rests.len());
    }

    /// As a part comes up, one above takes a grip nobody has, not a nearer one of those who raise it; where there is no
    /// other, theirs as they let go.
    #[test]
    fn a_grip_of_those_below_is_taken_last() {
        let (grips, foot) = ([at(-1_000, 0), at(50, 0)], [at(0, 0)]);
        let w = way(450, |_| false);
        let held = |theirs: &[usize]| w.held((&grips, theirs), 1, &foot, GRIP_REACH);
        assert_eq!(held(&[]), w.rests.len(), "the nearer one, all the way");
        assert!(held(&[1]) < w.rests.len(), "the other, until it is too far");
        assert_eq!(held(&[0, 1]), w.rests.len(), "the nearer one of theirs");
    }

    /// The two who take a part as it comes up are placed together. The best place for one alone is on the part's own
    /// line, where the other finds no room beside them; so are the places of a third beyond, who gets it as they lose
    /// it. A floor that ends too far from where it comes up has no such places.
    #[test]
    fn those_who_take_a_part_first_are_placed_together() {
        let own = [at(-732, 0), at(732, 0)];
        let over = [(-890, -19), (-890, 19), (890, -19), (890, 19)].map(|(x, z)| at(x, z));
        let grips = [&own[..], &over[..]].concat();
        let cells = |edge: i64| -> Vec<Vec3> {
            let along = move |x: i64| (-22..=22).map(move |z| at(x * 50, z * 50));
            (-edge / 50..=edge / 50).flat_map(along).collect()
        };
        let sizes = [Size::Standard; MOST_ABOVE];
        let w = way(1_900, |x| x - 914 < 600);
        let on = |cells: &[Vec3], few: &[Size]| {
            let places = Places::new(cells.to_vec());
            let set = held_from(&w, (&grips, &[0, 1]), 2, (&places, few), |_, _| true);
            let plainly = plainly_from(&w, (&grips, &[0, 1]), 2, (cells, few), |_, _| true);
            assert_eq!(set, plainly);
            set
        };
        let floor = cells(570);
        let set = on(&floor, &sizes).expect("places for a part that slides 1.9 m");
        assert_eq!(set.len(), 3);
        let feet: Vec<Vec3> = set.iter().map(|k| floor[*k]).collect();
        assert_eq!(
            w.held((&grips, &[0, 1]), 2, &feet, GRIP_REACH - SPARE),
            w.rests.len()
        );
        for (i, a) in feet.iter().enumerate() {
            assert!(
                feet[..i]
                    .iter()
                    .all(|b| off(*a, *b) >= i128::from(610 * MM).pow(2))
            );
        }
        assert_eq!(on(&floor, &sizes[..2]), None, "two lose it on the way");
        assert_eq!(
            on(&cells(300), &sizes),
            None,
            "a floor that ends too far away"
        );
    }

    /// [`held_from`] thought out plainly: every point of the way for every set of the places `at`.
    fn plainly_from(
        way: &Way,
        grips: (&[Vec3], &[usize]),
        crew: usize,
        (at, sizes): (&[Vec3], &[Size]),
        mut stands: impl FnMut(usize, usize) -> bool,
    ) -> Option<Vec<usize>> {
        let far = GRIP_REACH - SPARE;
        let feet = |set: &[usize]| -> Vec<Vec3> { set.iter().map(|k| at[*k]).collect() };
        // The places from which a grip is reached as the part is at point `k` of its way, for the n-th.
        let mut near = |k: usize, n: usize| -> Vec<usize> {
            let d = way.at(k);
            let there = |p: &Vec3| {
                let gap = |g: &Vec3| off(*p, Vec3::new(g.x + d.x, 0, g.z + d.z));
                grips.0.iter().any(|g| gap(g) <= i128::from(far).pow(2))
            };
            let all = (0..at.len()).filter(|i| there(&at[*i]));
            all.filter(|i| stands(*i, n)).collect()
        };
        let apart = |(i, n): (usize, usize), (j, m): (usize, usize)| {
            let room = sizes[n].apart_mm(sizes[m]) * 1000 + skills::route::AT_SPOT;
            off(at[i], at[j]) >= i128::from(room).pow(2)
        };
        // How long a set of places holds it, the longest first, and how near they are to its grips.
        let weigh = |set: Vec<usize>| {
            let held = way.held(grips, crew.min(set.len()), &feet(&set), far);
            let gap = |i: &usize| grips.0.iter().map(|g| worst(at[*i], *g, way.from)).min();
            let gaps: i128 = set.iter().filter_map(gap).sum();
            (std::cmp::Reverse(held), gaps, set)
        };
        // Nobody reaches it in its place, or not enough of them where it still rests on nothing: no set of places holds it.
        let bare = way.rests.iter().rposition(|rests| !rests);
        let enough = |all: Vec<usize>| {
            crew.min(sizes.len()) < 2
                || (all.iter())
                    .any(|i| all.iter().any(|j| off(at[*i], at[*j]) >= room_least(sizes)))
        };
        if near(way.rests.len() - 1, 0).is_empty() || bare.is_some_and(|k| !enough(near(k, 0))) {
            return None;
        }
        let ones = near(0, 0);
        let best = match crew.min(sizes.len()) {
            0 => return None,
            1 => ones.into_iter().map(|i| weigh(vec![i])).min()?,
            _ => {
                let others = near(0, 1);
                let alike = sizes[0] == sizes[1];
                let pairs = ones
                    .iter()
                    .flat_map(|i| others.iter().map(move |j| (*i, *j)));
                (pairs.filter(|(i, j)| (i < j || !alike) && apart((*i, 0), (*j, 1))))
                    .map(|(i, j)| weigh(vec![i, j]))
                    .min()?
            }
        };
        let (std::cmp::Reverse(mut held), _, mut set) = best;
        while set.len() < crew || held < way.rests.len() {
            let n = set.len();
            if held == 0 || n >= sizes.len().min(MOST_ABOVE) {
                return None;
            }
            // As many as carry it take it as it comes up.
            let from = if n < crew { 0 } else { held };
            let next = near(from, n)
                .into_iter()
                .filter(|i| set.iter().enumerate().all(|(m, j)| apart((*i, n), (*j, m))));
            let next = next.map(|i| weigh([&set[..], &[i]].concat())).min()?;
            if n >= crew && next.0.0 <= held {
                return None;
            }
            (held, set) = (next.0.0, next.2);
        }
        Some(set)
    }

    /// Numbers that jump about, the same each time.
    fn jump(seed: &mut u64) -> impl FnMut(i64, i64) -> i64 + '_ {
        move |from, to| {
            *seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            from + ((*seed >> 33) as i64) % (to - from + 1)
        }
    }

    /// Who holds a part along its way, and who is sent where for it, come out the same whether each point is looked at or
    /// only those where somebody gets or loses a grip: for 3,000 sets of people and 300 floors, of parts long and wide.
    #[test]
    fn a_way_past_many_is_judged_as_point_by_point() {
        let mut seed = 9_142;
        let mut any = jump(&mut seed);
        let mut held_all = 0;
        for _ in 0..3_000 {
            let (long, wide) = (any(300, 1_500), any(10, 700));
            let grips: Vec<Vec3> = (0..any(2, 10))
                .map(|_| at(any(-long, long), any(-wide, wide)))
                .collect();
            let edge = any(-400, 1_600);
            let mut w = way(any(300, 2_400), |x| x < edge);
            w.from.z = any(-900, 900) * MM;
            let theirs = [0, 1];
            let feet: Vec<Vec3> = (0..any(1, 4))
                .map(|_| at(any(-600, 600), any(-900, 900)))
                .collect();
            let passing = Passing::new(&w, (&grips, &theirs), GRIP_REACH);
            let who: Vec<One> = (feet.iter().enumerate())
                .map(|(i, f)| passing.one(i, *f))
                .collect();
            let who: Vec<&One> = who.iter().collect();
            for crew in 1..=3 {
                let plainly = w.held((&grips, &theirs), crew, &feet, GRIP_REACH);
                assert_eq!(passing.held(crew, &who), plainly, "{grips:?} {feet:?}");
                held_all += usize::from(plainly == w.rests.len());
            }
        }
        assert!(held_all > 100, "{held_all} were held all the way");
        let mut found = 0;
        for _ in 0..300 {
            let (long, wide) = (any(700, 1_200), any(20, 610));
            let ends = [at(-long, 0), at(long, 0)];
            let over = [(-long, -wide), (-long, wide), (long, -wide), (long, wide)];
            let sides = [(-long / 2, -wide), (long / 2, wide)];
            let more = over.iter().chain(&sides).map(|(x, z)| at(*x, *z));
            let grips: Vec<Vec3> = ends.into_iter().chain(more).collect();
            let edge = any(400, 700);
            let mut w = way(any(1_000, 2_300), |x| x - long < edge);
            w.from.z = any(-300, 300) * MM;
            let floor: Vec<Vec3> = (-edge / 100..=edge / 100)
                .flat_map(|x| (-12..=12).map(move |z| at(x * 100, z * 100)))
                .collect();
            let sizes = [Size::Standard; MOST_ABOVE];
            let sizes = &sizes[..any(1, 4) as usize];
            let shut = any(2, 9) as usize;
            let stands = |i: usize, _: usize| !i.is_multiple_of(shut);
            let crew = any(1, 3) as usize;
            let grips = (&grips[..], &[0, 1][..]);
            let set = held_from(
                &w,
                grips,
                crew,
                (&Places::new(floor.clone()), sizes),
                stands,
            );
            assert_eq!(set, plainly_from(&w, grips, crew, (&floor, sizes), stands));
            found += usize::from(set.is_some());
        }
        assert!(found > 20, "{found} floors had places");
    }

    /// On a floor where nobody goes past another, whoever stands farthest in gets the farthest place, and those who are
    /// still to come take the rest, the first to arrive the farthest of them.
    #[test]
    fn those_above_go_in_one_behind_another() {
        assert_eq!(one_behind_another(&[Ok(10), Ok(20)], &[15, 5]), [1, 0]);
        assert_eq!(one_behind_another(&[Ok(20), Ok(10)], &[15, 5]), [0, 1]);
        // One stands there, two come up: the second of them is the nearer.
        let who = [Err(900), Ok(3), Err(400)];
        assert_eq!(one_behind_another(&who, &[10, 30, 20]), [0, 1, 2]);
        assert_eq!(one_behind_another(&[], &[]), [0; 0]);
    }

    /// A wide part comes up as near to a floor beyond its end as beside its length: what counts is where its edge is,
    /// not how wide it is.
    #[test]
    fn a_wide_part_comes_up_beyond_its_end_as_near_as_beside_it() {
        let [x, z] = [914_500, 1_219_000];
        let top = Surface {
            y: 2_010 * MM,
            ring: vec![[-x, -z], [x, -z], [x, z], [-x, z]],
        };
        let over = |[x, z]: [i64; 2], half| reaches_over(&top, [x * MM, z * MM], [1, 0], half);
        let sheet = [914_500, 609_500];
        assert!(over([1_870, 0], sheet) && !over([1_880, 0], sheet));
        assert!(over([0, 1_870], sheet) && !over([0, 1_880], sheet));
        let joist = [914_500, 19_000];
        assert!(over([1_870, 0], joist) && !over([1_880, 0], joist));
        assert!(over([0, 1_280], joist) && !over([0, 1_290], joist));
    }

    /// The nearest place beside comes first: to a side of the part's length before one as far beyond its end.
    #[test]
    fn a_part_is_tried_beside_its_place_the_nearest_first() {
        let all = tries([0, 1], 500 * MM);
        let far = |v: &Vec3| off(*v, Vec3::ZERO);
        assert_eq!(all.first().map(far), Some(i128::from(BESIDE_STEP).pow(2)));
        assert!(all.windows(2).all(|p| far(&p[0]) <= far(&p[1])));
        assert!(all.contains(&at(500, 300)) && all.contains(&at(300, -500)));
    }
}
