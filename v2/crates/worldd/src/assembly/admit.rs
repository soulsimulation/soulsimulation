//! Whether a part may be put in from where it is held, and the search for a place to do it from.

use super::*;

/// Whether carrier `c` may be stepped to `to` in the move `rule`, the crew's other carriers walking `walks` (each who
/// has none stands). Only on the open ground, where every other body in the world is on it or on something on it, and
/// so counted; on any other ground (a building's floor, a deck, a part's) one just off its edge would not be, and no
/// step is taken. There: its whole walk from its feet, at every moment of it, judged against the crew's other carriers
/// ([`keep_apart`]), its own hold, the ground ([`GROUND_STEP`]), every other body ([`others`]) and every box at a body's
/// height ([`Around`]), in that order.
pub(crate) fn may_step(rule: &StepRule, c: &Carrier, walks: &[Walk], to: Vec3) -> R<bool> {
    let open = |k: Name| replica::world_model::plain(k.as_str()) == sim::ground::scene::GROUND;
    if !kind_of(rule.tree, rule.ground).is_ok_and(open) {
        return Ok(false);
    }
    let moved = |feet: Vec3| Carrier { feet, ..*c };
    let stepping = Walk {
        body: c.body,
        from: c.feet,
        to,
        speed: 0,
    };
    // Each tick of the track, as the world checks a holder then.
    let holds_on_the_way = || -> R<bool> {
        if !(rule.holds)(c.body) {
            return Ok(true);
        }
        let tick = sim::activity::carry::HOIST_TICK;
        for k in 0..=rule.track / tick {
            let feet = walked_to(&stepping, rule.track, k * tick);
            let node = between(rule.from, rule.to, (0, rule.track), k * tick)?;
            if out_of_reach(&[moved(feet)], node).is_err() {
                return Ok(false);
            }
        }
        Ok(true)
    };
    // #7230: judged by the carrier's own size class, as the walkers' map cuts round it.
    let radius = radius_of(rule.around, c.body);
    let room = |other: i64| i128::from(radius * 1000 + other);
    let crew = rule.carriers.iter().filter(|o| o.body != c.body).all(|o| {
        let w = walks.iter().find(|w| w.body == o.body);
        let theirs = w.map_or((o.feet, o.feet), |w| (w.from, w.to));
        keep_apart(
            (c.feet, to),
            theirs,
            room(radius_of(rule.around, o.body) * 1000),
        )
    });
    if !crew
        || !holds_on_the_way()?
        || !along(c.feet, to, GROUND_STEP)
            .windows(2)
            .all(|w| (rule.walkable)(c.body, w[0], w[1]))
    {
        return Ok(false);
    }
    let seen = rule.seen.0.get_or_init(|| {
        let (tree, ground, now) = (rule.tree, rule.ground, rule.now);
        others(
            tree,
            ground,
            rule.crew,
            now,
            rule.is_body,
            &|_| false,
            rule.around,
        )
    });
    let clear = seen.as_ref().is_some_and(|seen| {
        seen.iter()
            .all(|o| off_segment(o.at, c.feet, to) >= room(o.reaches).min(on_plan(o.at, c.feet)))
    });
    Ok(clear && (rule.around.clear)(rule.tree, c.feet, to, radius))
}

/// The parts a part put into assembly `th`'s place `k` joins by default, a Soul's `part:put` and a creator's place
/// alike (E209): every part filling a place its plan lists a join with `k`, whichever of the two lists it
/// ([`Structure::plan_joins`]), that `seated` keeps. So the finished assembly is joined the same whatever order it is
/// filled in: a beam joins the two frames its place names, a frame put after its beams joins them, a joist the two
/// beams under it, a sheet the joists its place names. None for a place the plan lists no join with.
pub fn default_joins(
    tree: &Tree,
    s: &Structure,
    th: replica::tree::Handle,
    k: u64,
    seated: &dyn Fn(Id) -> bool,
) -> Vec<Id> {
    let Some(plan) = tree.node(th).map(|n| n.kind().clone()) else {
        return Vec::new();
    };
    let at: BTreeMap<u64, Id> = tree
        .children(th)
        .unwrap_or(&[])
        .iter()
        .filter_map(|h| tree.node(*h))
        .filter_map(|n| Some((n.slot()?, n.id())))
        .collect();
    s.plan_joins(plan.as_str(), k)
        .into_iter()
        .filter_map(|p| at.get(&p).copied())
        .filter(|id| seated(*id))
        .collect()
}

/// What a Soul's client sends after `part put` (or `carry to`) to put crew `activity`'s part in `to` again (#5528, a
/// refusal's next step): `<crew> <bay> <slot>`, or `<crew> x,z` (m, `at` on the crew's ground) for a point.
pub(super) fn put_words(activity: Id, to: Frame, at: Vec3) -> String {
    match to.slot {
        Some(k) => format!("{} {} {k}", show(activity), show(to.node)),
        None => format!("{} {},{}", show(activity), metres(at.x), metres(at.z)),
    }
}

/// A put's refusal `r` with its next step (#5528): a body not of the crew standing where the part goes
/// (`site.occupied`) is waited out, and the same put asked again.
pub(super) fn next_put(mut r: Refusal, activity: Id, target: &Target) -> Refusal {
    if r.name == OCCUPIED && !r.detail.contains("next: ") {
        r.detail = format!(
            "{}; next: part put {} when it has stepped out",
            r.detail,
            put_words(activity, target.to, target.at)
        );
    }
    r
}

/// The words a put's `part.grip-out-of-reach` ends with, then `x=<mm> z=<mm> mm`, when the put would be admitted with
/// the crew's node there on its ground (#5067): a contract, read by the client's `part put`.
pub const ADMITTED_AT: &str = "admitted with the crew's node at";

/// The step and the extent of [`admitted_from`]'s search about where the part goes, µm.
pub(super) const ADMIT_STEP: i64 = 50_000;

/// How far inside a carrier's reach the place [`admitted_from`] names leaves each one who stands, µm.
const ADMIT_MARGIN: i64 = 50_000;

/// Where, nearest `from` on the plan, crew `carriers` (ends `ends`) whose node goes from there to `to` on a set-in
/// would be admitted (#5067): the whole crew moved together, each carrier the same way as its node, and [`ways`] asked
/// of it there, within [`PUT_REACH`] of `to`. None when nowhere within it is.
pub fn admitted_from(
    carriers: &[Carrier],
    ends: [Id; 2],
    from: (Vec3, Quat),
    (to, end_turn): (Vec3, Quat),
    walkable: &dyn Fn(Id, Vec3, Vec3) -> bool,
) -> Option<Vec3> {
    admitted_from_with_way(carriers, ends, from, (to, end_turn), walkable, &|_| true)
}

/// Existing admission candidates whose incoming carried-load path is also clear.
pub fn admitted_from_with_way(
    carriers: &[Carrier],
    ends: [Id; 2],
    from: (Vec3, Quat),
    to: (Vec3, Quat),
    walkable: &dyn Fn(Id, Vec3, Vec3) -> bool,
    incoming: &dyn Fn(Vec3) -> bool,
) -> Option<Vec3> {
    admitted_clear_from(carriers, ends, from, to, walkable, &|_, _| true, incoming)
}

/// The same search when the final part also cuts the ground beneath its own carriers. In one go: a put carries it over
/// ticks instead ([`Assembly::look`]), over the same places in the same order.
pub(crate) fn admitted_clear_from(
    carriers: &[Carrier],
    ends: [Id; 2],
    from: (Vec3, Quat),
    to: (Vec3, Quat),
    walkable: &dyn Fn(Id, Vec3, Vec3) -> bool,
    clear: &dyn Fn(Id, Vec3) -> bool,
    incoming: &dyn Fn(Vec3) -> bool,
) -> Option<Vec3> {
    let refused = std::cell::Cell::new(0);
    admission_spots(carriers, from, to.0)
        .into_iter()
        .find_map(|p| {
            let way = (&|_| Some(from.0) as Option<Vec3>, &|_, at| incoming(at));
            admitted_at(
                carriers,
                ends,
                from,
                to,
                walkable,
                clear,
                (&way.0, &way.1),
                p,
                &refused,
            )
        })
}

/// The places [`admitted_clear_from`] tries (x and z, µm), nearest `from` first.
pub(super) fn admission_spots(carriers: &[Carrier], from: (Vec3, Quat), to: Vec3) -> Vec<[i64; 2]> {
    // Moving the whole crew keeps every carrier's reach where the set-in starts: one out of reach there is not helped.
    if out_of_reach(carriers, from).is_err() {
        return Vec::new();
    }
    // Leave the same existing admission margin for a crew arriving beside its named point.
    let distance = PUT_REACH - ADMIT_MARGIN;
    let n = distance / ADMIT_STEP;
    let mut spots: Vec<(i128, i64, i64)> = (-n..=n)
        .flat_map(|i| (-n..=n).map(move |k| (i * ADMIT_STEP, k * ADMIT_STEP)))
        .filter(|(dx, dz)| {
            i128::from(*dx).pow(2) + i128::from(*dz).pow(2) <= i128::from(distance).pow(2)
        })
        .map(|(dx, dz)| {
            let (x, z) = (to.x + dx, to.z + dz);
            (
                i128::from(x - from.0.x).pow(2) + i128::from(z - from.0.z).pow(2),
                x,
                z,
            )
        })
        .collect();
    spots.sort_unstable();
    spots.into_iter().map(|(_, x, z)| [x, z]).collect()
}

/// How far behind a place a crew that comes round to it goes on straight from, µm (#9202).
const ROUND_BACK: i64 = 1_000_000;

/// Where a crew that comes round (#9202) goes on straight from to its place `at`: [`ROUND_BACK`] behind it on the line
/// from the part's own place `to`. With something between the two there is no straight way from where it is. The crew is
/// sent there first, in the open, and from there the place has a straight way like any other. How it gets there is its
/// walk's to find.
pub(super) fn round_from(to: Vec3, at: Vec3) -> Option<Vec3> {
    let (dx, dz) = (at.x - to.x, at.z - to.z);
    let l = (i128::from(dx).pow(2) + i128::from(dz).pow(2)).isqrt();
    let k = |v: i64| (i128::from(v) * i128::from(ROUND_BACK) / l) as i64;
    (l > 0).then(|| Vec3::new(at.x + k(dx), at.y, at.z + k(dz)))
}

/// Where a crew comes to a place straight from, and whether its part's way from there is clear.
pub(super) type Coming<'a> = (
    &'a dyn Fn(Vec3) -> Option<Vec3>,
    &'a dyn Fn(Vec3, Vec3) -> bool,
);

/// Whether the set-in would be admitted with the crew's node at `[x, z]`, come to from where `start` says, and that
/// place. Every check only refuses, so their order changes no answer (#9186): the one that refused the place before
/// (`refused`) is asked first, as places beside each other are mostly refused for the same thing.
#[allow(clippy::too_many_arguments)]
pub(super) fn admitted_at(
    carriers: &[Carrier],
    ends: [Id; 2],
    from: (Vec3, Quat),
    (to, end_turn): (Vec3, Quat),
    walkable: &dyn Fn(Id, Vec3, Vec3) -> bool,
    clear: &dyn Fn(Id, Vec3) -> bool,
    (start, way): Coming,
    [x, z]: [i64; 2],
    refused: &std::cell::Cell<usize>,
) -> Option<Vec3> {
    let at = Vec3::new(x, from.0.y, z);
    let begins = start(at)?;
    let stood = |p: Vec3| -> Vec<Carrier> {
        let (dx, dz) = (p.x - from.0.x, p.z - from.0.z);
        let feet = |c: &Carrier| Vec3::new(c.feet.x + dx, c.feet.y, c.feet.z + dz);
        let moved = carriers.iter().map(|c| Carrier {
            feet: feet(c),
            ..*c
        });
        moved.collect()
    };
    let (before, moved) = (stood(begins), stood(at));
    // This advice translates the existing crew to the candidate before the set-in.
    // Each real carrier must be able to make that incoming movement too.
    let arrives = || {
        let mut crew = before.iter().zip(&moved);
        crew.all(|(before, after)| walkable(before.body, before.feet, after.feet))
    };
    let set_in = || {
        // With a margin: every carrier who stands to the end (walks for no one) is [`ADMIT_MARGIN`] inside its reach
        // there, judged with its feet that much further off its grip, so a walk that ends a few centimetres off still
        // reaches.
        let Ok(walks) = ways_turning(&moved, ends, at, to, (from.1, end_turn), walkable) else {
            return false;
        };
        let walk = |c: &Carrier| walks.iter().find(|w| w.body == c.body);
        if moved
            .iter()
            .any(|c| !clear(c.body, walk(c).map_or(c.feet, |w| w.to)))
        {
            return false;
        }
        let standing: Vec<Carrier> = moved
            .iter()
            .filter(|c| walk(c).is_none())
            .map(|c| {
                let g = end_turn.rotate(c.grip).unwrap_or(c.grip);
                let grip = [to.x + g.x, to.z + g.z];
                let (dx, dz) = (
                    i128::from(c.feet.x - grip[0]),
                    i128::from(c.feet.z - grip[1]),
                );
                let d = (dx * dx + dz * dz).isqrt().max(1);
                let k = |v: i128| (v * (d + i128::from(ADMIT_MARGIN)) / d) as i64;
                Carrier {
                    feet: Vec3::new(grip[0] + k(dx), c.feet.y, grip[1] + k(dz)),
                    ..*c
                }
            })
            .collect();
        out_of_reach(&standing, (to, end_turn)).is_ok()
    };
    let comes = || way(begins, at);
    let checks: [&dyn Fn() -> bool; 3] = [&arrives, &set_in, &comes];
    let first = refused.get();
    for k in std::iter::once(first).chain((0..checks.len()).filter(|k| *k != first)) {
        if !checks[k]() {
            refused.set(k);
            return None;
        }
    }
    Some(at)
}

/// How many places the search for a set-in tries in one tick, in the whole world (#9186): counted, never timed, so a
/// replay tries the same.
pub(crate) const TRIES: usize = 24;

/// How many more of [`TRIES`] a place to feed a part from counts for once its whole feed is judged there (#6034): that
/// includes both load sweeps and each carrier's walk. Leave room for the rest of the tick even with two builds.
pub(super) const FEED_JUDGED: usize = TRIES / 3 - 1;

/// How many of them in the tick a search begins in (#9239): listing the places and reading what stands about them costs
/// as much as the other half.
pub(super) const TRIES_BEGUN: usize = TRIES / 2;

/// A put whose search goes on next tick: no answer, never told to a Soul and never a build's wait. The caller asks the
/// same put again at the next tick.
pub(crate) const SEARCHING: &str = "part.search-goes-on";

/// How long the build keeps the answer of a put refused after a search, its crew where it was, before it asks that put
/// again.
pub(crate) const ASKED_AGAIN: Micros = 1_000_000;

/// What a search reads of the world besides its crew and its place (#9186): the boxes the part's way meets, the walkers'
/// ground, and each carrier's size class and whether the world carries it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reads {
    pub fixed: Option<Fixed>,
    pub ground: u64,
    pub carriers: Vec<(replica::kinds::sizes::Size, bool)>,
}

/// How far a crew may shift, µm on each axis, and still stand where it was (#9186): a carrier that has arrived is still
/// brought to its place by a few micrometres at a time. Far less than [`ADMIT_MARGIN`], which a place found allows for.
pub(super) const SHIFTED: i64 = 1_000;

/// Whether `b` is where `a` was, to [`SHIFTED`].
pub(super) fn unshifted(a: Vec3, b: Vec3) -> bool {
    [(a.x, b.x), (a.y, b.y), (a.z, b.z)]
        .iter()
        .all(|(a, b)| (a - b).abs() <= SHIFTED)
}

/// Whether `b` is turned as `a` was: a point a metre off on either axis of the ground is [`unshifted`].
fn unturned(a: Quat, b: Quat) -> bool {
    let axes = [Vec3::new(1_000_000, 0, 0), Vec3::new(0, 0, 1_000_000)];
    axes.iter().all(|v| {
        a.rotate(*v)
            .ok()
            .zip(b.rotate(*v).ok())
            .is_some_and(|(a, b)| unshifted(a, b))
    })
}

/// Whether `b` are the carriers `a` were, each where it was.
pub(super) fn same_carriers(a: &[Carrier], b: &[Carrier]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(a, b)| Carrier { feet: b.feet, ..*a } == *b && unshifted(a.feet, b.feet))
}

/// The places a straight set-in is tried from.
pub(super) fn near_spots(s: &Sought) -> Vec<[i64; 2]> {
    admission_spots(&s.carriers, s.from, s.end.0)
}

/// What a search is for: another crew's place, pose or carriers is another search.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Sought {
    pub(super) part: Id,
    pub(super) goal: (Id, Option<u64>),
    pub(super) from: (Vec3, Quat),
    pub(super) end: (Vec3, Quat),
    pub(super) ends: [Id; 2],
    /// Its carriers as the search has them, each walked to its place by the part, and as they stood when it was last
    /// asked.
    pub(super) carriers: Vec<Carrier>,
    pub(super) stood: Vec<Carrier>,
}

impl Sought {
    /// Whether `o` is for the same place, turned as it was, with the crew where it was. How the part itself is turned
    /// follows from where its carriers stand.
    pub(super) fn same(&self, o: &Sought) -> bool {
        (self.part, self.goal, self.ends) == (o.part, o.goal, o.ends)
            && unshifted(self.from.0, o.from.0)
            && unshifted(self.end.0, o.end.0)
            && unturned(self.end.1, o.end.1)
            && same_carriers(&self.carriers, &o.carriers)
    }
}

/// What a search tries: its places in order; whether its crew comes round to them once none has a straight way to it
/// (#9202); and how many of the tick's tries it leaves to another search of the same crew, in every tick but the one it
/// begins in.
pub(super) struct Tries<'a, 'env, 'w> {
    /// Minimum available before judging the first place or rereading it.
    pub(super) first_cost: usize,
    /// The same crew has already reached a movable obstruction once without
    /// enough tries left for the opposite end.
    pub(super) pair_waiting: bool,
    pub(super) current: Option<&'a search::Current<'env, 'w>>,
    pub(super) spots: &'a dyn Fn(&Sought) -> Vec<[i64; 2]>,
    pub(super) rounds: &'a dyn Fn() -> bool,
    pub(super) leave: usize,
}

/// What a try of a search says of itself: the check that refused it ([`admitted_at`]), and how many more tries than one
/// it counts for.
#[derive(Debug, Default)]
pub(super) struct Tried {
    pub(super) refused: std::cell::Cell<usize>,
    /// Available before this try. An opposite feed has the same price as the first.
    pub(super) budget: std::cell::Cell<Option<usize>>,
    /// The first feed was a movable obstruction with no budget for its opposite.
    pub(super) deferred: std::cell::Cell<bool>,
    pub(super) more: std::cell::Cell<usize>,
    /// A clear load path where a freestanding obstacle stops the final carrier walk. Used
    /// only when no feed works, so the ordinary put can name what must move (#8717). Of a part handed up, a place it is
    /// held from only when the crew ends its walk right there: used only when none leaves room for a walk's end (#9142).
    pub(super) blocked_walk: std::cell::Cell<Option<Vec3>>,
}

impl Tried {
    /// An already reached, movable obstruction is still useful to name. Look
    /// at just the opposite start before returning it. Repeat the same source
    /// on a fresh turn when short of tries. A changing straight search that
    /// leaves too few twice gets the ordinary answer, never a perpetual delay.
    pub(super) fn opposite(&self, here: Vec3, clear: impl FnOnce() -> Option<Vec3>) -> Vec3 {
        let price = FEED_JUDGED + 1;
        let Some(budget) = self.budget.get() else {
            return here;
        };
        if budget < 2 * price {
            self.deferred.set(true);
            return here;
        }
        self.more.set(self.more.get() + price);
        clear().unwrap_or(here)
    }
}

/// One try of a search: a place, and whether the crew comes round to it.
pub(super) type TryAt<'a> = dyn Fn([i64; 2], bool, &Tried) -> Option<Vec3> + 'a;

/// A put's search, carried over ticks (#9186). In memory alone: after a restart it begins again and ends the same.
#[derive(Debug)]
pub(super) struct Search {
    pub(super) evidence: search::Evidence,
    /// A deferred reread is still a pending put, including for the caller's deadline.
    pub(super) checking: bool,
    pub(super) sought: Sought,
    /// What it read as it began.
    pub(super) reads: Option<Reads>,
    pub(super) spots: Vec<[i64; 2]>,
    /// The next place to try, and what the last one said. Past the last place each is tried once more, the crew coming
    /// round to it ([`round_from`]).
    pub(super) next: usize,
    pub(super) tried: Tried,
    /// Whether its crew comes round, asked once no place has a straight way to it.
    pub(super) round: Option<bool>,
    /// Its answer, once it has one.
    pub(super) found: Option<Option<Vec3>>,
    /// The part has no place to be fed from either, as it was first asked while this search went on (#9239).
    pub(super) unfed: bool,
}

/// For how many ticks a crew that asked for its turn is waited for (#9186): one that asks only every other tick keeps
/// its place, and one that asks no more holds up nobody for long.
const WAITED_FOR: u64 = 4;

/// Whose search goes on this tick (#9186): one crew's in the whole world, each once a round, so ten that search cost a
/// tick what one does. A put that needs no search takes no turn.
#[derive(Debug, Default)]
pub(super) struct Turns {
    pub(super) now: Option<Micros>,
    pub(super) tick: u64,
    /// Those whose search goes on, by the tick each last asked at.
    pub(super) waits: BTreeMap<Id, u64>,
    /// Those who had their turn this round.
    pub(super) had: std::collections::BTreeSet<Id>,
    /// Whose turn this tick is, and the tries left of it.
    pub(super) whose: Option<Id>,
    pub(super) left: usize,
}

impl Turns {
    /// Whether crew `crew`'s search goes on at `now`: the first to ask in a tick that had no turn this round. A round
    /// ends when everyone who waits had one.
    pub(super) fn take(&mut self, crew: Id, now: Micros) -> bool {
        if self.now != Some(now) {
            self.now = Some(now);
            self.tick += 1;
            (self.whose, self.left) = (None, TRIES);
            let since = self.tick.saturating_sub(WAITED_FOR);
            self.waits.retain(|_, asked| *asked >= since);
        }
        self.waits.insert(crew, self.tick);
        if self.whose.is_none() {
            if self.waits.keys().all(|c| self.had.contains(c)) {
                self.had.clear();
            }
            if self.had.insert(crew) {
                self.whose = Some(crew);
            }
        }
        self.whose == Some(crew)
    }

    /// Crew `crew`'s put has its answer: it waits no more. It had its turn this round all the same.
    pub(super) fn answered(&mut self, crew: Id) {
        self.waits.remove(&crew);
    }
}
