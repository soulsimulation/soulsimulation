//! Steps that clear the way of a part, and the choice of a place to lay it.

use super::*;

/// A stretch on the ground and how far a body stands clear of it, µm (#9201).
pub(in crate::engine) type Way = ([Vec3; 2], i64);

/// #9201: a Soul that left a joined build's crew steps clear of the part it carried, as the last part of its leave:
/// off the part where it is and its way to its place, off the build's places and off the loose parts a crew of the
/// build may take next, by the shortest clear walk, under its join, its leave's answer saying where to and how far. The leave is answered before it and never waits
/// for it: with no clear point, or once its Soul asks its body anything else, the step is dropped. A rise steps clear
/// of its seat's stand point the same way (#8853).
pub(in crate::engine) struct StepClear {
    /// The build it left: its walk is one of that build's place walks while it lasts.
    pub(super) build: Id,
    pub(super) soul: Id,
    /// Its join: the cause of the walk, as of every move the world gives a member.
    pub(super) join: Id,
    pub(super) why: Steps,
    pub(in crate::engine) ground: Id,
    /// It comes down to that from a floor of the build (#9142).
    pub(super) down: bool,
    /// Where it steps to, chosen as the leave is carried out.
    pub(in crate::engine) to: (Vec3, Quat),
    /// The walk is given, and said under its join.
    pub(super) said: bool,
    /// When the leave was carried out: the step starts on a later pass, the leave's answer written.
    pub(super) since: Micros,
}

/// Why one steps clear ([`StepClear`]).
#[derive(Clone, Copy)]
pub(super) enum Steps {
    /// Its leave: its answer says the walk ([`sim::activity::Engine::stepping_clear`]).
    Left(Id),
    /// It has no more to do on the build for now ([`Engine::stand_back`]), whose middle is here: it turns to it there.
    Back(Vec3),
}

impl StepClear {
    pub(in crate::engine) fn new(
        build: Id,
        (soul, join, leave): (Id, Id, Id),
        ground: Id,
        to: (Vec3, Quat),
        since: Micros,
    ) -> Self {
        Self {
            build,
            soul,
            join,
            why: Steps::Left(leave),
            ground,
            down: false,
            to,
            said: false,
            since,
        }
    }

    /// Member `m` of build `build` stands back to `at` and turns to its `middle`: a walk under its join, said
    /// as its others were.
    pub(super) fn back(
        build: Id,
        m: &Member,
        (ground, at): (Id, Vec3),
        middle: Vec3,
        since: Micros,
    ) -> Self {
        Self {
            build,
            soul: m.soul,
            join: m.intent,
            why: Steps::Back(middle),
            ground,
            down: false,
            to: (at, turned_to(at, middle)),
            said: true,
            since,
        }
    }

    /// Whether act `q` of its Soul's is a leave this step goes on through.
    pub(super) fn goes_on_through(&self, q: &Act) -> bool {
        match self.why {
            Steps::Left(leave) => q.id == leave,
            Steps::Back(_) => q.verb == Verb::Leave,
        }
    }

    /// What is left of it once its walk ended off its point, the body `at`: a member that stands back turns there.
    pub(super) fn short_of_it(self, at: Vec3) -> Option<Self> {
        match self.why {
            Steps::Back(middle) if at != self.to.0 => Some(Self {
                to: (at, turned_to(at, middle)),
                ..self
            }),
            _ => None,
        }
    }
}

/// Turned at `at` to face `to`.
fn turned_to(at: Vec3, to: Vec3) -> Quat {
    sim::controller::facing_toward(at, to).unwrap_or(Quat::IDENTITY)
}

/// #9201: where `id`, standing on `ground`, steps to clear of `ways`: the nearest point clear of them and of every
/// other body that it may walk to, straight away from the first way first, then to its other side, then along it
/// either way, within [`STEP_CLEAR_MOST`]. None when it stands clear already, or there is no such point.
pub(in crate::engine) fn step_clear_to(
    c: &Controller,
    town: &sim::walk::town::Town,
    id: Id,
    ground: Id,
    ways: &[Way],
) -> Option<(Vec3, Quat)> {
    let body = c.body(id)?;
    if body.pose.frame.node != ground || body.pose.frame.slot.is_some() {
        return None;
    }
    step_clear_from(c, town, (id, body.pose.position), ground, ways)
}

/// [`step_clear_to`], `most` µm off at most and only where `may` says that `id` may go.
pub(in crate::engine) fn step_clear_where(
    c: &Controller,
    town: &sim::walk::town::Town,
    id: Id,
    ground: Id,
    ways: &[Way],
    (most, may): (i64, &dyn Fn(Vec3) -> bool),
) -> Option<Vec3> {
    let body = c.body(id)?;
    if body.pose.frame.node != ground || body.pose.frame.slot.is_some() {
        return None;
    }
    let at = (id, body.pose.position);
    step_clear_by(c, town, at, ground, ways, (most, may)).map(|(to, _)| to)
}

/// [`step_clear_to`] for `id` as if it stood at `at` on `ground`: right under it for one up on a floor of what is built.
fn step_clear_from(
    c: &Controller,
    town: &sim::walk::town::Town,
    (id, at): (Id, Vec3),
    ground: Id,
    ways: &[Way],
) -> Option<(Vec3, Quat)> {
    let any = |_: Vec3| true;
    step_clear_by(c, town, (id, at), ground, ways, (STEP_CLEAR_MOST, &any))
}

/// The search of [`step_clear_from`], among the points `most` µm off at most that `may` allows.
fn step_clear_by(
    c: &Controller,
    town: &sim::walk::town::Town,
    (id, at): (Id, Vec3),
    ground: Id,
    ways: &[Way],
    (most, may): (i64, &dyn Fn(Vec3) -> bool),
) -> Option<(Vec3, Quat)> {
    let body = c.body(id)?;
    let leads = |p: Vec3| match body.pose.frame.node == ground {
        true => town.may_walk_to(body, p),
        false => (town.walk_spot(body, ground, p))
            .is_some_and(|q| apart(p, q) <= crate::bodies::ON_PLACE),
    };
    let radius = class_radius(c, id);
    let more = radius * 1000 + STEP_CLEAR_MORE;
    let clear = |p: Vec3| ways.iter().all(|(way, by)| off_way(p, *way) >= by + more);
    if clear(at) {
        return None;
    }
    let &([a, z], _) = ways.first()?;
    let (dx, dz) = (z.x - a.x, z.z - a.z);
    let len = (((dx as i128).pow(2) + (dz as i128).pow(2)) as u128).isqrt() as i64;
    let along = if len == 0 {
        (1_000, 0)
    } else {
        (dx * 1_000 / len, dz * 1_000 / len)
    };
    let across = (-along.1, along.0);
    let side = (at.x - a.x) as i128 * across.0 as i128 + (at.z - a.z) as i128 * across.1 as i128;
    let own = if side < 0 {
        (-across.0, -across.1)
    } else {
        across
    };
    let back = (-own.0, -own.1);
    let mix = |p: (i64, i64), q: (i64, i64)| ((p.0 + q.0) * 707 / 1_000, (p.1 + q.1) * 707 / 1_000);
    let fore = (-along.0, -along.1);
    let dirs = [
        own,
        mix(own, fore),
        mix(own, along),
        fore,
        along,
        mix(back, fore),
        mix(back, along),
        back,
    ];
    let vacant = |p: Vec3| {
        c.bodies().all(|other| {
            other.id == id
                || other.pose.frame.node != ground
                || apart(other.pose.position, p) > (radius + class_radius(c, other.id)) * 1000
        })
    };
    (1..=most / STEP_CLEAR_PITCH)
        .flat_map(|k| dirs.map(|(wx, wz)| (k * STEP_CLEAR_PITCH, wx, wz)))
        .find_map(|(d, wx, wz)| {
            let p = Vec3::new(at.x + wx * d / 1_000, at.y, at.z + wz * d / 1_000);
            (clear(p) && vacant(p) && leads(p) && may(p)).then(|| {
                (
                    p,
                    sim::controller::facing_toward(at, p).unwrap_or(Quat::IDENTITY),
                )
            })
        })
}

/// Where each of `who`, standing on `ground` or, up on what is built, over it, stands clear of `ways` and [`STAND_APART`]
/// from the others: where it is when that is so already, or when it has no such point to step to ([`step_clear_from`]).
/// One up there with no such point is left out.
pub(super) fn stand_apart(
    c: &Controller,
    town: &sim::walk::town::Town,
    ground: Id,
    mut ways: Vec<Way>,
    who: &[(Id, Vec3)],
) -> BTreeMap<Id, Vec3> {
    let more = |id: Id| class_radius(c, id) * 1000 + STEP_CLEAR_MORE;
    let mut who = who.to_vec();
    // Those who stand clear already keep where they stand; the others find their places round them.
    who.sort_by_key(|&(id, at)| ways.iter().any(|(w, by)| off_way(at, *w) < by + more(id)));
    let mut out = BTreeMap::new();
    for (id, at) in who {
        // Away from what it stands nearest to.
        ways.sort_by_key(|(w, by)| off_way(at, *w) - by);
        let on_it = (c.body(id)).is_some_and(|m| m.pose.frame.node == ground);
        let to = step_clear_from(c, town, (id, at), ground, &ways).map(|t| t.0);
        let Some(to) = to.or(on_it.then_some(at)) else {
            continue;
        };
        ways.push(([to, to], STAND_APART - more(id)));
        out.insert(id, to);
    }
    out
}

/// The loose parts on `ground` that a place of `plan` takes, each along its length by [`STEP_CLEAR_WORK`]: added to
/// `ways`, the one named `first` before all others. None when that one is not among them.
pub(in crate::engine) fn loose_ways(
    (rules, loads): (&Rules, &BTreeMap<String, Load>),
    tree: &Tree,
    plan: Id,
    ground: Id,
    first: Option<Id>,
    ways: &mut Vec<Way>,
) -> Option<()> {
    let gh = tree.handle(ground)?;
    let site = tree.node(tree.handle(plan)?)?;
    let takes = rules.kinds.get(site.kind().as_str())?;
    let mut found = first.is_none();
    for h in tree.children(gh).unwrap_or(&[]) {
        let Some(n) = tree.node(*h).filter(|n| n.slot().is_none()) else {
            continue;
        };
        let kind = plain(n.kind().as_str());
        if !takes.slots.values().any(|allowed| allowed.contains(kind)) {
            continue;
        }
        let (Some(load), Some(place)) = (loads.get(kind), n.place()) else {
            continue;
        };
        let end = |sign: i64| {
            let off = Vec3::new(
                load.middle.x + sign * load.long.x,
                load.middle.y + sign * load.long.y,
                load.middle.z + sign * load.long.z,
            );
            place
                .orientation
                .rotate(off)
                .ok()?
                .plus(place.position)
                .ok()
        };
        if let (Some(a), Some(z)) = (end(-1), end(1)) {
            let way = ([a, z], STEP_CLEAR_WORK);
            if first == Some(n.id()) {
                found = true;
                ways.insert(0, way);
            } else {
                ways.push(way);
            }
        }
    }
    found.then_some(())
}

/// How long `v` is on the ground plane, µm.
pub(super) fn level_len(v: Vec3) -> i64 {
    (i128::from(v.x).pow(2) + i128::from(v.z).pow(2)).isqrt() as i64
}

/// Half of each side of `load` turned by `rot`, from its middle: the two that lie level, the shorter first, and the one
/// that stands upright. None when it leans.
pub(super) fn upright_sides(load: &Load, rot: Quat) -> Option<[Vec3; 3]> {
    let h = load.half;
    let own = [
        Vec3::new(h.x, 0, 0),
        Vec3::new(0, h.y, 0),
        Vec3::new(0, 0, h.z),
    ];
    let [a, b, c] = own.map(|v| rot.rotate(v).ok());
    let turned = [a?, b?, c?];
    let up = turned
        .iter()
        .position(|v| (v.x.abs() + v.z.abs()) * 50 <= v.y.abs())?;
    let (p, q) = (turned[(up + 1) % 3], turned[(up + 2) % 3]);
    let level = |v: Vec3| v.y.abs() * 50 <= level_len(v);
    if !level(p) || !level(q) {
        return None;
    }
    let [thin, wide] = match level_len(p) <= level_len(q) {
        true => [p, q],
        false => [q, p],
    };
    Some([thin, wide, turned[up]])
}

/// What the put `s` of crew `key`'s `load` needs clear (#9242): the part's middle on each leg of its track by half its
/// length, as it may turn on it, and each walk beside it. None where the part isn't in that crew's hands.
pub(in crate::engine) fn put_ways(
    tree: &Tree,
    c: &Controller,
    (key, s): (Id, &crate::assembly::Setting),
    load: &Load,
) -> Option<Vec<Way>> {
    let part = tree.node(tree.handle(s.part)?)?;
    let slot = part.place().filter(|_| part.parent() == Some(key))?;
    let held = sim::ground::scene::Xform {
        pos: slot.position,
        rot: slot.orientation,
    };
    let middle = held.point(load.middle).ok()?;
    let over = |(pos, rot): (Vec3, Quat)| sim::ground::scene::Xform { pos, rot }.point(middle).ok();
    let mut at = over(s.start)?;
    let mut ways = Vec::new();
    for leg in s.legs() {
        let to = over(leg)?;
        ways.push(([at, to], load.half_length));
        at = to;
    }
    let walk = |w: crate::assembly::Walk| ([w.from, w.to], class_radius(c, w.body) * 1000);
    ways.extend(s.paths().map(walk));
    Some(ways)
}

/// What `load` takes up on the plan where it stands or lies at `x`: its own rectangle. None when it leans.
pub(in crate::engine) fn own_outline(
    load: &Load,
    x: &sim::ground::scene::Xform,
) -> Option<sim::activity::carry::Quad> {
    let [a, b, _] = upright_sides(load, x.rot)?;
    let m = x.point(load.middle).ok()?;
    let corner = |s: i64, t: i64| [m.x + s * a.x + t * b.x, m.z + s * a.z + t * b.z];
    Some([corner(-1, -1), corner(1, -1), corner(1, 1), corner(-1, 1)])
}

/// A part's outline as it lies, `lay`, as the stretch along its middle and half its width.
pub(super) fn middle_of_lay(lay: &sim::activity::carry::Quad) -> Way {
    let middle = |a: [i64; 2], b: [i64; 2]| Vec3::new((a[0] + b[0]) / 2, 0, (a[1] + b[1]) / 2);
    let at = |p: [i64; 2]| Vec3::new(p[0], 0, p[1]);
    let [p, q, r, s] = *lay;
    let (pq, qr) = (apart(at(p), at(q)), apart(at(q), at(r)));
    let (ends, wide) = match pq <= qr {
        true => ([middle(p, q), middle(r, s)], pq),
        false => ([middle(q, r), middle(s, p)], qr),
    };
    (ends, wide / 2)
}

/// The same, and how far from that a body stands clear of the part and of who carries it: [`STEP_CLEAR_WORK`] off its
/// long sides (#9242).
pub(super) fn clear_of_lay(lay: &sim::activity::carry::Quad) -> Way {
    let (ends, half) = middle_of_lay(lay);
    (ends, half + STEP_CLEAR_WORK)
}

/// How far `p` is from the stretch `a` to `b`, on the ground plane, µm.
pub(in crate::engine) fn off_way(p: Vec3, way: [Vec3; 2]) -> i64 {
    let [x, z] = beside_line(p, way);
    ((x * x + z * z) as u128).isqrt() as i64
}

/// Whether `p` is at least `by` µm off that stretch: [`off_way`], with no root to take.
pub(in crate::engine) fn clear_of_way(p: Vec3, way: [Vec3; 2], by: i64) -> bool {
    let [x, z] = beside_line(p, way);
    x * x + z * z >= i128::from(by).pow(2)
}

/// Where `p` is on the plan from the nearest point of the stretch from `a` to `b`, µm.
pub(super) fn beside_line(p: Vec3, [a, b]: [Vec3; 2]) -> [i128; 2] {
    let (dx, dz) = ((b.x - a.x) as i128, (b.z - a.z) as i128);
    let (px, pz) = ((p.x - a.x) as i128, (p.z - a.z) as i128);
    let len2 = dx * dx + dz * dz;
    if len2 == 0 {
        return [px, pz];
    }
    let t = (px * dx + pz * dz).clamp(0, len2);
    [px - dx * t / len2, pz - dz * t / len2]
}

/// An assembly being put up, as one step reads it for whoever comes to see it ([`Engine::put_up`], #9242).
pub struct PutUp<'a> {
    pub(super) site: WorkSite,
    /// What its open and filled places take.
    pub(super) takes: &'a BTreeMap<u64, BTreeSet<String>>,
    /// Who takes part in a build on it, or in any carry.
    pub(super) workers: BTreeSet<Id>,
    /// What is kept clear of it ([`Engine::work_ways`]), and of the other assemblies beside it.
    pub(super) ways: Vec<Way>,
    pub(super) near: Vec<Way>,
}

impl PutUp<'_> {
    pub(super) fn stand(
        &self,
        town: &sim::walk::town::Town,
        c: &Controller,
        body: Id,
        taken: &[(Id, [i64; 2])],
    ) -> Option<Vec3> {
        stand_beside(&self.site, (&self.ways, &self.near), town, c, body, taken)
    }
}

/// Where `body` may stand beside `site` ([`WorkSite::aside`]), clear of its `ways`, and of those `near` it where there is
/// such ground.
pub(super) fn stand_beside(
    site: &WorkSite,
    (ways, near): (&[Way], &[Way]),
    town: &sim::walk::town::Town,
    c: &Controller,
    body: Id,
    taken: &[(Id, [i64; 2])],
) -> Option<Vec3> {
    let both = || {
        let all: Vec<Way> = ways.iter().chain(near).copied().collect();
        site.aside(town, c, body, &all, taken)
    };
    let clear_of_both = (!near.is_empty()).then(both).flatten();
    clear_of_both.or_else(|| site.aside(town, c, body, ways, taken))
}

/// One of a crew, and where it is to stand by the part, x and z.
pub(super) type Walker = (Id, [i64; 2]);

/// What a joined build's crew is on its way to lift (#9142), until a crew has it: the walk there does not change the
/// choice, and how long it has come no nearer is counted. In memory only: after a restart the choice is made anew.
pub(in crate::engine) struct Choice {
    /// Who had joined the build. Another set of members is counted anew.
    pub(super) joins: BTreeSet<Id>,
    /// The place, the loose part for it, and where that part lay as it was chosen: one that has been moved since is
    /// chosen like any other.
    pub(super) job: (u64, Id),
    pub(super) at: Vec3,
    /// By place and part, for each of its crew and where that one is to stand (x, z): the least way it still had to go
    /// there, µm.
    pub(super) nearest: BTreeMap<((u64, Id), Walker), i64>,
    /// When it last came nearer.
    pub(super) since: Micros,
}

impl Choice {
    pub(super) fn new(joins: BTreeSet<Id>, job: (u64, Id), at: Vec3, now: Micros) -> Choice {
        Choice {
            joins,
            job,
            at,
            nearest: BTreeMap::new(),
            since: now,
        }
    }

    /// The crew is to lift the part of `job`, which lies at `at`. `left`: how far each of them that walks still has to go
    /// to its place, by the way it takes, and 0 for one that stands there; one that stands elsewhere is not in it. One
    /// that has [`LED_NEARER`] less to go than it ever had to that place starts the count again. So a crew that walks to
    /// and fro between two parts, or stands, is counted, and one that goes round something is not.
    pub(super) fn seen(&mut self, job: (u64, Id), at: Vec3, left: &[(Walker, i64)], now: Micros) {
        (self.job, self.at) = (job, at);
        for (who, far) in left {
            let nearest = self.nearest.entry((job, *who)).or_insert(i64::MAX);
            if *nearest > 0 && (*far == 0 || far.saturating_add(LED_NEARER) <= *nearest) {
                (*nearest, self.since) = (*far, now);
            }
        }
    }

    /// Whether the part of `job`, which lies at `at`, stays the crew's choice before one that lies nearer: while they come
    /// nearer to it. Once they have not for [`LED_SAID`] it is a part like any other again.
    pub(super) fn keeps(&self, job: (u64, Id), at: Vec3, now: Micros) -> bool {
        (self.job, self.at) == (job, at) && now - self.since < LED_SAID
    }
}

/// What a build says of place `slot` with no loose part to take for it: why it is `passed` over, where it is, before
/// anything about the parts that lie there; then that what lies there is shown to others only (`hidden`).
pub(super) fn none_loose(slot: u64, passed: Option<&Refusal>, hidden: bool) -> Refusal {
    match passed {
        Some(said) => said.clone(),
        None if hidden => refusal("object.private", ""),
        None => refusal("member.part-missing", format!("place {slot}")),
    }
}

#[test]
fn i9142_a_place_passed_over_keeps_its_reason_whatever_lies_there() {
    let over = refusal("carry-load-blocked", "place 5 is passed over until …");
    for hidden in [false, true] {
        assert_eq!(none_loose(5, Some(&over), hidden), over);
    }
    assert_eq!(none_loose(5, None, true).name, "object.private");
    assert_eq!(none_loose(5, None, false).name, "member.part-missing");
}

/// The [`Choice`] of each build whose crew is on its way, by build: two builds of one plan each have their own. Then the
/// parts each build has had in its crews' hands (#11082), and where each was when they first had it.
#[derive(Default)]
pub(in crate::engine) struct Choices(
    pub(super) BTreeMap<Id, Choice>,
    pub(super) BTreeMap<Id, BTreeMap<Id, Vec3>>,
);

/// #11082: how much nearer to its place a part has to lie than where the build first took it, µm, to have been set down
/// on its way there. One laid back where it came from is a part like any other.
const NEARER_BY: i64 = 1_000_000;

impl Choices {
    /// [`Choice::seen`] for `build`, which those of `joins` have joined.
    pub(super) fn seen(
        &mut self,
        (build, joins): (Id, BTreeSet<Id>),
        (job, at): ((u64, Id), Vec3),
        left: &[(Walker, i64)],
        now: Micros,
    ) {
        let new = || Choice::new(joins.clone(), job, at, now);
        let choice = self.0.entry(build).or_insert_with(new);
        if choice.joins != joins {
            *choice = new();
        }
        choice.seen(job, at, left, now);
    }

    /// Whether `build` has brought `part`, which lies at `at`, nearer to `place` ([`NEARER_BY`]) and set it down there.
    pub(super) fn on_its_way(&self, build: Id, part: Id, at: Vec3, place: Vec3) -> bool {
        let from = self.1.get(&build).and_then(|had| had.get(&part));
        let far = |p: Vec3| level_len(p.minus(place).unwrap_or(Vec3::ZERO));
        from.is_some_and(|from| far(at) + NEARER_BY <= far(*from))
    }

    /// [`Choice::keeps`] for `build`.
    pub(super) fn keeps(&self, build: Id, job: (u64, Id), at: Vec3, now: Micros) -> bool {
        self.0.get(&build).is_some_and(|c| c.keeps(job, at, now))
    }
}

/// #11082: only a part that was brought nearer to its place goes before others like it, not one laid back.
#[test]
fn i11082_a_part_laid_back_is_not_on_its_way() {
    let id = |n| Id::new(replica::ids::Scope([1; 16]), n).unwrap();
    let at = |x: i64, z: i64| Vec3::new(x * 1_000, 0, z * 1_000);
    let (build, part, place) = (id(9), id(1), at(0, 0));
    let mut c = Choices::default();
    assert!(!c.on_its_way(build, part, at(1_000, 0), place), "never had");
    c.1.entry(build).or_default().insert(part, at(4_900, 0));
    for (lies, is) in [
        (4_900, false),
        (4_000, false),
        (3_900, true),
        (-3_000, true),
    ] {
        assert_eq!(c.on_its_way(build, part, at(lies, 0), place), is, "{lies}");
    }
    let far = at(0, -6_000);
    assert!(
        !c.on_its_way(build, part, at(4_900, 0), far),
        "another place"
    );
    assert!(!c.on_its_way(id(8), part, at(0, 0), place), "another build");
}

/// #9142: a part laid for a place reaches out from it on the side it is raised from, and what lies behind that is on the
/// other.
#[test]
fn i9142_a_place_is_behind_one_whose_part_is_raised_from_the_other_side() {
    let far = 6_100_000;
    let at = Vec3::new(0, 0, 2_896_000);
    for (yaw, middle) in [(0, false), (180_000, true)] {
        let toward = laid(Quat::IDENTITY, yaw)
            .and_then(|q| q.rotate(Vec3::new(0, 1 << 20, 0)))
            .unwrap();
        let is = |z: i64| behind((at, toward), Vec3::new(0, 0, z), far);
        assert_eq!(is(0), middle, "{yaw}: {toward:?}");
        assert_eq!(is(2 * 2_896_000), !middle, "{yaw}: {toward:?}");
        assert!(!is(2_896_000 - far) && !is(2_896_000 + far), "too far off");
    }
}

/// #9142: two builds of one plan, each on its way to a part of its own, take their turn on every pass. Each is counted
/// by itself: both are given up 10 s after their crews last came nearer, and not one of them ever for the other.
#[test]
fn i9142_two_builds_of_one_plan_are_counted_each_by_itself() {
    let id = |n| Id::new(replica::ids::Scope([1; 16]), n).unwrap();
    let (sec, m) = (1_000_000, 1_000_000);
    let jobs = [(id(9), (1, id(1))), (id(8), (1, id(2)))];
    let mut c = Choices::default();
    for t in 0..12 {
        for (build, job) in jobs {
            let left = [((build, [0, 0]), 5 * m)];
            let joins = BTreeSet::from([build]);
            c.seen((build, joins), (job, Vec3::ZERO), &left, t * sec);
        }
        for (build, job) in jobs {
            let kept = c.keeps(build, job, Vec3::ZERO, t * sec);
            assert_eq!(kept, t < 10, "{t}");
        }
    }
    let (other, _) = jobs[1];
    assert!(
        !c.keeps(other, jobs[0].1, Vec3::ZERO, 0),
        "that is not its choice"
    );
}

#[test]
fn i9142_a_crew_that_walks_to_and_fro_between_two_parts_is_counted() {
    let id = |n| Id::new(replica::ids::Scope([1; 16]), n).unwrap();
    let (a, b, sec, m) = ((1, id(1)), (1, id(2)), 1_000_000, 1_000_000);
    let new = || Choice::new(BTreeSet::new(), a, Vec3::ZERO, 0);
    let up = |c: &Choice, now| !c.keeps(c.job, c.at, now);
    let [one, two] = [(id(5), [0, 0]), (id(6), [0, 9])];
    let seen =
        |c: &mut Choice, job, left: &[(Walker, i64)], now| c.seen(job, Vec3::ZERO, left, now);
    // One stands at its place, the other comes nearer all the time: the part is kept, however long the way is.
    let mut c = new();
    for t in 0..60 {
        seen(&mut c, a, &[(one, 0), (two, (90 - t) * m)], t * sec);
        assert!(!up(&c, t * sec), "{t}");
    }
    // It stops short: given up 10 s after it last came nearer.
    seen(&mut c, a, &[(one, 0), (two, 31 * m)], 68 * sec);
    assert!(!up(&c, 68 * sec) && up(&c, 69 * sec));
    // Until then no other part is kept, nor this one once it has been moved.
    let moved = Vec3::new(1, 0, 0);
    assert!(c.keeps(a, Vec3::ZERO, 68 * sec) && !c.keeps(a, Vec3::ZERO, 69 * sec));
    assert!(!c.keeps(b, Vec3::ZERO, 68 * sec) && !c.keeps(a, moved, 68 * sec));
    // It is kept again once it goes on, or another walks to that place in its stead, farther off as they are.
    seen(&mut c, a, &[(two, 30 * m)], 70 * sec);
    assert!(!up(&c, 70 * sec));
    seen(&mut c, a, &[((id(7), two.1), 60 * m)], 79 * sec);
    assert!(!up(&c, 88 * sec) && up(&c, 89 * sec));
    // Nobody walks, and not all stand at their places: given up 10 s after the last arrived.
    let mut c = new();
    for t in 0..12 {
        seen(&mut c, a, &[(one, 0)], t * sec);
        assert_eq!(up(&c, t * sec), t >= 10, "{t}");
    }
    // To and fro between two parts, 5 s each way, never nearer to either than the time before.
    let mut c = new();
    let mut first = None;
    for t in 0..60 {
        let (job, on) = if (t / 5) % 2 == 0 {
            (a, t % 5)
        } else {
            (b, t % 5)
        };
        seen(&mut c, job, &[(one, (20 - on) * m)], t * sec);
        first = first.or(up(&c, t * sec).then_some(t));
    }
    assert_eq!(first, Some(19), "10 s after its nearest to the second part");
}
