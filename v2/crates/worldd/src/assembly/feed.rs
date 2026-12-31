//! A part fed into its place from the side: the way, the hands on it, and what shuts it in.

use super::*;

/// A crew's node on its set-in track or its way back (#5067 item 3, [`Assembly::tracks`]): its crew, where the node is
/// on its ground (µm), when the track ends, whether it is the way back, and its carriers, held to their reach on it.
#[derive(Clone, Debug)]
pub struct OnTrack<'a> {
    pub activity: Id,
    pub node: (Vec3, Quat),
    pub until: Micros,
    pub back: bool,
    pub holding: &'a [Id],
    /// The intent and the Soul that asked the put.
    pub by: (Id, Id),
    /// The carriers of a fed set-in who have let go where the node is now ([`Setting::fed`]): not held to their reach,
    /// their holds not said.
    pub let_go: Vec<Id>,
    /// #9131: the members apart from the crew who hold the part where the node is now ([`Setting::taken`]): held to
    /// their reach as its carriers are, their holds said.
    pub taken: Vec<Id>,
}

/// The words a put's refusal starts with, then `x=<mm> z=<mm> mm` and which of its crew is toward the slot, when the
/// part would be admitted fed from there ([`Feed`]).
pub const FED_FROM: &str = "it would be fed with the crew's node at";

/// What a put needs to feed its part over what it rests on (FOR-FABLE 6; the engine's, from the crew's carry and its
/// ground's fixed geometry). Each check is given `T`, what it reads (the engine's tree as the put has it, so no copy
/// of it is made for a put that is set in straight).
#[allow(clippy::type_complexity)]
pub struct Feed<'a, T> {
    /// The held load for an inbound feed. Its long axis may differ from the line through its carriers.
    pub load: Option<&'a Load>,
    /// How far on the plan a feed may slide its part, µm: its own length and a put's reach.
    pub most: i64,
    /// Half the part's length and how far beyond its middle its leading carrier stands, µm: for where it would be fed
    /// from.
    pub half_length: i64,
    pub place: i64,
    /// Whether the part's node may go from one pose to another without meeting anything (`part.way-blocked`).
    pub clear: &'a dyn Fn(&T, (Vec3, Quat), (Vec3, Quat)) -> R<()>,
    /// Whether the part's node may go straight from its carriers' hands (first) into its place (second), #8511: the
    /// way out of the place judged the other way round (`sim::assembly::straight`), so what the part is seated in
    /// there is not in its way (`part.way-blocked`).
    pub straight: &'a dyn Fn(&T, (Vec3, Quat), (Vec3, Quat)) -> R<()>,
    /// The planned track from the hands (first) into the place (second) when the straight way is blocked
    /// (`sim::assembly::into`: a rise, across, a lowering), the poses after the hands, the last one the place; the
    /// reach test is asked at each turn. None when no such track is clear.
    pub planned: &'a PlannedWay<'a, T>,
    /// Whether that way meets a box of these alone (#8717): it names what [`Feed::clear`] refused and admits nothing.
    pub meets: &'a dyn Fn(&Fixed, (Vec3, Quat), (Vec3, Quat)) -> bool,
    /// Whether the part, its node there, rests on a fixed part under it.
    pub bears: &'a dyn Fn(&T, (Vec3, Quat)) -> bool,
    /// Whether a carrier may walk the straight way beside the part: ground it stands on, through no part of the
    /// holder.
    pub walk: &'a dyn Fn(&T, Id, Vec3, Vec3) -> bool,
    /// A body's radius, mm: its size class's (#7584), so a step aside keeps the room of the two bodies it passes.
    pub radius: &'a dyn Fn(Id) -> i64,
    /// #9131: the members of the part's activity apart from its crew, each where it stands, and the part's grips: one
    /// apart takes a grip nobody holds once it reaches one ([`crate::held_way`]).
    pub apart: &'a [crate::held_way::Stands],
    pub grips: &'a [crate::held_way::Grip],
    /// #9142: how high the part's node, held at that turn, is at least where the part is over the head of every one of
    /// those carriers, µm in their ground's frame. None: it is carried over no head.
    pub over: &'a dyn Fn(&[Carrier], Quat) -> Option<i64>,
    /// #9142: whether the part, its node going straight from one pose to another, goes into the body of this carrier, who
    /// stands still.
    pub into: &'a dyn Fn(&Carrier, (Vec3, Quat), (Vec3, Quat)) -> bool,
    /// What a search for another place to set the part in from reads of the world (#9186).
    pub reads: &'a dyn Fn(&T) -> Reads,
}

impl<'a> Feed<'a, Tree> {
    /// A seated part's feed the other way, out of its place (#9169), which only slides: it has no straight or planned
    /// way of its own, names nothing it met, and searches for no place, so it reads nothing for a search.
    #[allow(clippy::type_complexity)]
    pub fn out(
        load: &sim::activity::carry::Load,
        clear: &'a dyn Fn(&Tree, (Vec3, Quat), (Vec3, Quat)) -> R<()>,
        bears: &'a dyn Fn(&Tree, (Vec3, Quat)) -> bool,
        walk: &'a dyn Fn(&Tree, Id, Vec3, Vec3) -> bool,
        radius: &'a dyn Fn(Id) -> i64,
    ) -> Self {
        Feed {
            load: None,
            most: 2 * load.half_length + PUT_REACH,
            half_length: load.half_length,
            place: load.places()[1],
            clear,
            straight: &|_, _, _| Ok(()),
            planned: &|_, _, _, _| None,
            meets: &|_, _, _| false,
            bears,
            walk,
            radius,
            apart: &[],
            grips: &[],
            over: &|_, _| None,
            into: &|_, _, _| false,
            reads: &|_| Reads {
                fixed: None,
                ground: 0,
                carriers: Vec::new(),
            },
        }
    }
}

/// [`Feed::planned`]: what it reads, the hands' pose, the place's, and the reach test of a turn.
pub type PlannedWay<'a, T> = dyn Fn(&T, (Vec3, Quat), (Vec3, Quat), &dyn Fn((Vec3, Quat)) -> R<()>) -> Option<Vec<(Vec3, Quat)>>
    + 'a;

/// A fed set-in, admitted: its turn (the node raised, and how long that takes), how long its slide takes, who walks
/// beside the slide and who lets go when (µs after the slide starts).
#[derive(Clone, Debug)]
pub struct Fed {
    /// #9142: the turns before `via` of a way up in steps, each with when the node is there, µs after it sets off
    /// ([`over`]). Empty for every other: the first leg goes straight to `via`.
    pub before: Vec<((Vec3, Quat), Micros)>,
    pub via: (Vec3, Quat),
    pub rise: Micros,
    pub slide: Micros,
    /// Whether the slide comes first, to `via`, and `rise` is the lowering after it ([`lowered_last`]).
    pub lowers: bool,
    pub walks: Vec<Walk>,
    pub lets: Vec<(Id, Micros)>,
    /// #9131: each member apart from the crew who takes hold on the way: the grip it takes (the node's frame, µm),
    /// when, and when it lets go again if it does (µs after the slide starts; before it, on the first leg).
    pub takes: Vec<(Id, Vec3, Micros, Option<Micros>)>,
    /// Each carrier who lets go steps off the part's line from where it lets go, and when (µs after the slide starts),
    /// before a walker comes near ([`STEP_ASIDE`]).
    pub asides: Vec<(Walk, Micros)>,
}

/// The usual distance off a fed part's line a carrier who let go steps, µm, before a carrier walked in beside the part comes
/// that near the place it let go from (E102, found on #5386: else the two end in one place). More than a standard
/// body's width (two of `replica::kinds::sizes::Size::Standard`'s 280 mm radius).
pub const STEP_ASIDE: i64 = 600_000;

/// The fastest a carrier who let go steps aside, µm a second: a walk's pace.
pub const STEP_MOST_PACE: i64 = 1_400_000;

/// How far `p` is from the segment from `a` to `b` on the plan, µm.
pub(super) fn off_segment(p: Vec3, a: Vec3, b: Vec3) -> i128 {
    let (ux, uz) = (i128::from(b.x - a.x), i128::from(b.z - a.z));
    let (px, pz) = (i128::from(p.x - a.x), i128::from(p.z - a.z));
    let len = ux * ux + uz * uz;
    let (x, z) = match len {
        0 => (px, pz),
        _ => {
            let k = (px * ux + pz * uz).clamp(0, len);
            (px - ux * k / len, pz - uz * k / len)
        }
    };
    (x * x + z * z).isqrt()
}

/// How far beyond the seated part's end its leading carrier stands where [`fed_from`] names a place, µm.
const FEED_CLEAR: i64 = 200_000;

/// How near the turn a fed part is held at must be to the one it is seated at, as the thousandths of the cosine
/// between them (15 degrees): it is slid, not swung.
const FEED_COS: i128 = 966;

/// Whether a part's node held at the turn `held` is near enough ([`FEED_COS`]) to the turn `seated` it goes in at to be
/// fed from there.
pub fn turned_as_seated(held: Quat, seated: Quat) -> R<bool> {
    let ax = |q: Quat| {
        q.rotate(Vec3::new(1 << 20, 0, 0))
            .map_err(|e| refusal("part-pose", format!("{e:?}")))
    };
    let (a, b) = (ax(held)?, ax(seated)?);
    let dot = i128::from(a.x) * i128::from(b.x) + i128::from(a.z) * i128::from(b.z);
    Ok(dot * 1000 >= FEED_COS << 40)
}

/// Whether a crew that holds its part at the turn `held` has to come round, about the upright, before it sets it in at
/// the turn `seated` ([`turned_as_seated`]).
pub(super) fn comes_round(held: Quat, seated: Quat) -> R<bool> {
    let up = |q: Quat| {
        q.rotate(Vec3::new(0, 1_000_000, 0))
            .map_err(|e| refusal("part-pose", format!("{e:?}")))
    };
    Ok(unshifted(up(held)?, up(seated)?) && !turned_as_seated(held, seated)?)
}

/// The feed of a part from its crew's node at `from` to `to` (see the module's notes): raised straight up to `to`'s
/// height, then slid level; else, handed to members apart, up in steps ([`over`]). A blocked load sweep may instead
/// align position and turn to the target's lengthwise line during the first leg. An admitted original feed retains its
/// complete plan. Each leg is swept by `feed.clear`; every carrier reaches its hold through the timed first leg (each
/// hand of an authored pair); on the slide each stands within reach, or walks beside the part (`feed.walk`), or lets go
/// where its reach ends, the part borne from then on (`feed.bears`) and another carrier holding it to the end. Else
/// refused by name, saying why.
pub fn fed<T>(
    t: &T,
    carriers: &[Carrier],
    from: (Vec3, Quat),
    to: (Vec3, Quat),
    feed: &Feed<T>,
) -> R<Fed> {
    fed_stating(t, carriers, from, to, feed, NOBODY_UNDER, &mut None)
}

/// What at rest a feed was refused for (#8717). The thing met there is the caller's to name.
pub(super) enum Unfed {
    /// A carrier neither walks beside the part nor may let it go: that carrier and the straight way it was not given
    /// (`feed.walk`: the walkers' ground, cut round what rests on it, never round a body).
    Walk(Id, Vec3, Vec3),
    /// The part itself meets fixed geometry on its way from one pose of its crew's node to another (`feed.clear`).
    Load([(Vec3, Quat); 2]),
}

/// Why a body with its feet at a point can't stay there with the part seated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Unfit {
    /// The part would be too low over its head there, though it is over a usual one (#8145).
    Low,
    /// It would have no way out from there ([`Assembly::shut_in`], #11574).
    Shut,
}

impl Unfit {
    /// The refusal of a put that would end with carrier `body` there.
    pub(super) fn refusal(self, body: Id) -> Refusal {
        match self {
            Unfit::Low => {
                let why = "would stand under it, its head too high for that";
                refusal(OCCUPIED, format!("{} {why}", show(body)))
            }
            Unfit::Shut => shuts_in(body, "it"),
        }
    }
}

/// Where a carrier was that would have been shut in, and when that was found.
pub(super) type ShutIn = (Vec3, Micros);

/// The points of `known` that still count at `now`.
pub(super) fn shut_since(known: &[ShutIn], now: Micros) -> Vec<Vec3> {
    let fresh = known.iter().filter(|(_, t)| now - t < TRIED_AGAIN_AFTER);
    fresh.map(|(p, _)| *p).collect()
}

/// #11574: where one was shut in counts for a while only: what shut it in may have been a thing that lay there.
#[test]
fn i11574_where_one_was_shut_in_counts_for_a_while() {
    let at = |x: i64| Vec3::new(x * 1_000, 0, 0);
    let known = [(at(1), 0), (at(2), 5)];
    assert_eq!(shut_since(&known, 6), [at(1), at(2)]);
    assert_eq!(shut_since(&known, TRIED_AGAIN_AFTER), [at(2)]);
    assert!(shut_since(&known, TRIED_AGAIN_AFTER + 5).is_empty());
}

/// The refusal of a seating that would leave `body` no way out (#11574), `part` the part in words.
pub(super) fn shuts_in(body: Id, part: &str) -> Refusal {
    let body = show(body);
    let why = format!("{body} would have no way out from where it stands with {part} in its place");
    refusal(CUTS_OFF, why)
}

pub(super) type Under<'a> = &'a dyn Fn(Id, Vec3) -> Option<Unfit>;

pub(super) const NOBODY_UNDER: Under<'static> = &|_, _| None;

/// How much sooner each end is that is tried for a carrier who would end `under` the part, µm.
const SHORT_STEP: i64 = 50_000;

/// [`fed`], and in `unfed` what at rest it was refused for, where that is what refused it (#8717). #9142: a part that too
/// few would hold on that way, or that its carriers do not reach on it, goes up in steps where members apart take it over
/// ([`over::up_in_steps`]).
pub(super) fn fed_stating<T>(
    t: &T,
    carriers: &[Carrier],
    from: (Vec3, Quat),
    to: (Vec3, Quat),
    feed: &Feed<T>,
    under: Under,
    unfed: &mut Option<Unfed>,
) -> R<Fed> {
    let why = match fed_up(t, carriers, from, to, feed, under, unfed) {
        Err(r) if over::may_help(&r, feed) => r,
        done => return done,
    };
    match over::up_in_steps(t, carriers, from, to, feed) {
        Ok(legs) => {
            let stepped = fed_by(t, carriers, (from, &legs, to), feed, under, &mut None);
            if stepped.is_ok() {
                *unfed = None;
                return stepped;
            }
        }
        // It would get there, but for what is in the way of its last leg.
        Err(Some((blocked, leg))) => {
            *unfed = Some(Unfed::Load(leg));
            return Err(blocked);
        }
        Err(None) => {}
    }
    Err(why)
}

/// Whether a member apart from the crew reaches a grip of the part with its node at `at` (#9131).
pub(super) fn taken_over<T>(feed: &Feed<T>, at: (Vec3, Quat)) -> bool {
    feed.apart.iter().any(|a| {
        feed.grips.iter().any(|g| {
            let c = Carrier {
                body: a.body,
                feet: a.feet,
                more: a.more,
                reach: a.reach,
                grip: g.at,
                hands: g.hands,
            };
            out_of_reach(&[c], at).is_ok()
        })
    })
}

/// [`fed_stating`] straight up to the place's height, then level into it. A carrier who would be `under` the part once
/// it is in walks beside it as far as it has its head clear and its hold in reach (#8145).
fn fed_up<T>(
    t: &T,
    carriers: &[Carrier],
    from: (Vec3, Quat),
    to: (Vec3, Quat),
    feed: &Feed<T>,
    under: Under,
    unfed: &mut Option<Unfed>,
) -> R<Fed> {
    let (dx, dz) = (to.0.x - from.0.x, to.0.z - from.0.z);
    let far = (i128::from(dx).pow(2) + i128::from(dz).pow(2)).isqrt();
    if far > i128::from(feed.most) {
        return Err(refusal(
            "part.out-of-reach",
            format!(
                "{} mm from where it would go; a feed slides it at most {} mm",
                far / 1000,
                feed.most / 1000
            ),
        ));
    }
    let pose = |e| refusal("part-pose", format!("{e:?}"));
    let b = to.1.rotate(Vec3::new(1 << 20, 0, 0)).map_err(pose)?;
    if !turned_as_seated(from.1, to.1)? {
        return Err(refusal(
            "part.feed-turned",
            "the part is not held as it is seated: a feed slides it without turning it",
        ));
    }
    let mut via = (Vec3::new(from.0.x, to.0.y, from.0.z), from.1);
    out_of_reach(carriers, from)?;
    // A carrier out of reach where the first leg ends is said before what is in the part's way, unless one apart
    // reaches a grip there (#9131): then who holds it is judged tick by tick, below.
    let reached = |at| match out_of_reach(carriers, at) {
        Err(r) if !taken_over(feed, at) => Err(r),
        _ => Ok(()),
    };
    reached(via)?;
    let mut rise = match (via.0.y - from.0.y).abs() {
        0 => 0,
        up => set_in_time(up),
    };
    // Preserve the whole original plan whenever its two load sweeps pass. Failures
    // later in admission (reach, bearing, walking or stepping aside) never select a
    // different path, even if they share the collision refusal's name.
    if let Err(blocked) = (feed.clear)(t, from, via).and_then(|()| (feed.clear)(t, via, to)) {
        if blocked.name != WAY_BLOCKED {
            return Err(blocked);
        }
        // One deterministic existing waypoint: project the current node onto the
        // target's lengthwise line, preserving its longitudinal position there.
        let (x, z) = (i128::from(from.0.x - to.0.x), i128::from(from.0.z - to.0.z));
        let along = x * i128::from(b.x) + z * i128::from(b.z);
        let norm = i128::from(b.x).pow(2) + i128::from(b.z).pow(2);
        if norm == 0 {
            *unfed = Some(Unfed::Load([from, to]));
            return Err(blocked);
        }
        let project = |axis: i64| {
            i64::try_from(along * i128::from(axis) / norm)
                .map_err(|e| refusal("part-pose", format!("{e:?}")))
        };
        via = (
            to.0.plus(Vec3::new(project(b.x)?, 0, project(b.z)?))
                .map_err(pose)?,
            to.1,
        );
        reached(via)?;
        for leg in [[from, via], [via, to]] {
            if let Err(blocked) = (feed.clear)(t, leg[0], leg[1]) {
                *unfed = (blocked.name == WAY_BLOCKED).then_some(Unfed::Load(leg));
                return Err(blocked);
            }
        }
        // Translation uses its full 3D displacement. Rotation alone still takes
        // the existing minimum set-in time; it cannot become an instantaneous turn.
        rise = if from == via {
            0
        } else {
            set_in_time(dist(from.0, via.0))
        };
    }
    fed_by(t, carriers, (from, &[(via, rise)], to), feed, under, unfed)
}

/// The feed of a part along `legs` from its crew's node at `from`, each leg's end with when the node is there, and level
/// from the last one's end into its place `to`. The legs are swept already: here its carriers' walks and steps are
/// found, and who holds the part is judged at every tick.
fn fed_by<T>(
    t: &T,
    carriers: &[Carrier],
    (from, legs, to): (over::Pose, &[over::Leg], over::Pose),
    feed: &Feed<T>,
    under: Under,
    unfed: &mut Option<Unfed>,
) -> R<Fed> {
    let walkable = |body, a, b| (feed.walk)(t, body, a, b);
    let Some((&(via, rise), before)) = legs.split_last() else {
        return Err(refusal("part-pose", "a feed with no first leg"));
    };
    let tick = sim::activity::carry::HOIST_TICK;
    let (dx, dz) = (to.0.x - via.0.x, to.0.z - via.0.z);
    let slide_far = (i128::from(dx).pow(2) + i128::from(dz).pow(2)).isqrt();
    let slide = set_in_time(i64::try_from(slide_far).unwrap_or(i64::MAX));
    let n = slide / tick;
    let at = |k: i64| between(via, to, (0, slide), k * tick);
    // #9131: the way's ticks, judged whole ([`crate::held_way`]): the samples of the legs before the slide (the
    // carriers stand, each hand of an authored pair judged at every one, the endpoints and the turn included), then the
    // slide's.
    let up = rise / tick;
    let node = |k: i64| match k <= up {
        true => on_legs((from, 0), legs, k * tick),
        false => at(k - up - 1),
    };
    // A carrier who holds through the first leg and whose reach ends on the slide walks beside the part where it
    // may: where its feet are at each tick of the slide.
    let mut walks = Vec::new();
    let mut walked: Vec<(Id, Vec<Vec3>)> = Vec::new();
    let mut stuck = None;
    // #8145: the walk of `c` toward `beside` to the furthest point it is not under the part at, its hold in reach at
    // every tick.
    let out_from_under = |c: &Carrier, beside: Vec3| {
        let far = i64::try_from(on_plan(c.feet, beside)).unwrap_or(0);
        let short = |left: i64| {
            let k = |a: i64, b: i64| {
                a + (i128::from(b - a) * i128::from(left) / i128::from(far)) as i64
            };
            Vec3::new(k(c.feet.x, beside.x), c.feet.y, k(c.feet.z, beside.z))
        };
        let ends = (1..=far).rev().step_by(SHORT_STEP as usize).map(short);
        ends.filter(|p| under(c.body, *p).is_none() && walkable(c.body, c.feet, *p))
            .find_map(|to| {
                let walk = Walk {
                    body: c.body,
                    from: c.feet,
                    to,
                    speed: pace(c.feet, to, slide),
                };
                let feet = steps_of(&walk, n).ok()?;
                (0..=n)
                    .zip(&feet)
                    .all(|(j, feet)| {
                        at(j).is_ok_and(|p| {
                            out_of_reach(&[Carrier { feet: *feet, ..*c }], p).is_ok()
                        })
                    })
                    .then_some((walk, feet))
            })
    };
    for c in carriers {
        let mut out = false;
        for k in 0..=up + 1 + n {
            if out_of_reach(&[*c], node(k)?).is_err() {
                out = k > up;
                break;
            }
        }
        let beside = Vec3::new(c.feet.x + dx, c.feet.y, c.feet.z + dz);
        if under(c.body, if out { beside } else { c.feet }).is_some()
            && let Some((walk, feet)) = out_from_under(c, beside)
        {
            walks.push(walk);
            walked.push((c.body, feet));
            continue;
        }
        if !out {
            continue;
        }
        if !walkable(c.body, c.feet, beside) {
            stuck.get_or_insert((c.body, c.feet, beside));
            continue;
        }
        let walk = Walk {
            body: c.body,
            from: c.feet,
            to: beside,
            speed: pace(c.feet, beside, slide),
        };
        // A clear line alone does not keep a hand on the load: the walker arrives
        // early while the slide may also turn. Judge the exact controller steps
        // before admitting either leg, including the ticks after arrival.
        let feet = steps_of(&walk, n)?;
        for (j, feet) in (0..=n).zip(&feet).skip(1) {
            out_of_reach(&[Carrier { feet: *feet, ..*c }], at(j)?)?;
        }
        walks.push(walk);
        walked.push((c.body, feet));
    }
    let members: Vec<crate::held_way::Member> = carriers
        .iter()
        .map(|c| crate::held_way::Member {
            body: c.body,
            more: c.more,
            reach: c.reach,
            grip: Some(c.grip),
            hands: c.hands,
            spare: 0,
        })
        .chain(feed.apart.iter().map(|a| crate::held_way::Member {
            body: a.body,
            more: a.more,
            reach: a.reach,
            grip: None,
            hands: None,
            spare: a.spare,
        }))
        .collect();
    let feet = |body: Id, k: usize| {
        let on = usize::try_from(k as i64 - up - 1).unwrap_or(0);
        if let Some((_, line)) = walked.iter().find(|w| w.0 == body) {
            return line[on.min(line.len() - 1)];
        }
        let stands = carriers.iter().find(|c| c.body == body).map(|c| c.feet);
        let apart = || feed.apart.iter().find(|a| a.body == body).map(|a| a.feet);
        stands.or_else(apart).unwrap_or(Vec3::ZERO)
    };
    let holds = crate::held_way::held(
        &members,
        &crate::held_way::Way {
            last: usize::try_from(up + 1 + n).unwrap_or(0),
            crew: carriers.len(),
            grips: feed.grips,
            node: &|k| node(k as i64),
            feet: &feet,
            bears: &|k| node(k as i64).is_ok_and(|p| (feed.bears)(t, p)),
        },
    )
    .inspect_err(|_| *unfed = stuck.map(|(body, a, b)| Unfed::Walk(body, a, b)))?;
    // When each change of hold falls, µs after the slide starts (before it: on the first leg).
    let when = |k: usize| match k as i64 <= up {
        true => k as i64 * tick - rise,
        false => (k as i64 - up - 1) * tick,
    };
    let carries = |b: Id| carriers.iter().any(|c| c.body == b);
    let lets: Vec<(Id, Micros)> = holds
        .iter()
        .filter(|h| carries(h.body))
        .filter_map(|h| Some((h.body, when(h.until?))))
        .collect();
    let takes = holds
        .iter()
        .filter(|h| !carries(h.body))
        .map(|h| (h.body, h.grip, when(h.from), h.until.map(when)))
        .collect();
    // One who lets go on the first leg stands where it is: nobody is walked in beside a part that has not slid yet.
    let sliding: Vec<(Id, Micros)> = lets.iter().copied().filter(|l| l.1 >= 0).collect();
    let asides = step_asides(t, carriers, (dx, dz), slide, &walks, &sliding, feed)?;
    let ends = |c: &&Carrier| {
        let mut all = asides.iter().map(|(w, _)| w).chain(&walks);
        all.find(|w| w.body == c.body).map_or(c.feet, |w| w.to)
    };
    let unfit = |c: &Carrier| Some(under(c.body, ends(&c))?.refusal(c.body));
    if let Some(r) = carriers.iter().find_map(unfit) {
        return Err(r);
    }
    Ok(Fed {
        before: before.to_vec(),
        via,
        rise,
        slide,
        lowers: false,
        walks,
        lets,
        takes,
        asides,
    })
}

/// Where the controller's own steps have walk `w`'s body as it sets off and at each of the `n` ticks after.
fn steps_of(w: &Walk, n: i64) -> R<Vec<Vec3>> {
    let mut track = sim::controller::Track {
        link: None,
        line: vec![w.to],
        speed: w.speed,
        to: w.body, // Position preview never uses the landing surface.
        arrive: None,
        hold: false,
    };
    let mut feet = vec![w.from];
    for _ in 0..n {
        let next = track.step_position(feet[feet.len() - 1], sim::activity::carry::HOIST_TICK)?;
        feet.push(next);
    }
    Ok(feet)
}

/// An admitted feed's other order, for a part that goes in lower than its carriers hold it: slid level at the height
/// they carry it at, then lowered straight down into its place, so nobody walks bent over a part held low. The same
/// ways, walks and checks as [`fed`]: each leg is swept (`feed.clear`) and each carrier, where it stands or walked
/// beside the part (`feed.walk`), reaches its hold at every tick of both legs. Refused where one does not, nobody
/// letting go on this order, or would end where it can't stay (`under`: the other order may have had it step short of
/// there): the part then goes in as it was admitted, lowered first.
pub(super) fn lowered_last<T>(
    t: &T,
    carriers: &[Carrier],
    from: (Vec3, Quat),
    to: (Vec3, Quat),
    feed: &Feed<T>,
    under: Under,
) -> R<Fed> {
    let via = (Vec3::new(to.0.x, from.0.y, to.0.z), to.1);
    (feed.clear)(t, from, via)?;
    (feed.clear)(t, via, to)?;
    let tick = sim::activity::carry::HOIST_TICK;
    let slide = set_in_time(dist(from.0, via.0));
    let lower = set_in_time(dist(via.0, to.0));
    let (n, last) = (slide / tick, (slide + lower) / tick);
    let node = |k: i64| match k <= n {
        true => between(from, via, (0, slide), k * tick),
        false => between(via, to, (0, lower), (k - n) * tick),
    };
    let holds = |c: &Carrier, feet: &[Vec3]| -> R<()> {
        for k in 0..=last {
            let feet = feet[usize::try_from(k).unwrap_or(0).min(feet.len() - 1)];
            out_of_reach(&[Carrier { feet, ..*c }], node(k)?)?;
        }
        Ok(())
    };
    let mut walks = Vec::new();
    for c in carriers {
        if holds(c, &[c.feet]).is_ok() {
            continue;
        }
        let by = Vec3::new(via.0.x - from.0.x, 0, via.0.z - from.0.z);
        let beside = Vec3::new(c.feet.x + by.x, c.feet.y, c.feet.z + by.z);
        if !(feed.walk)(t, c.body, c.feet, beside) {
            let why = format!("{} cannot walk beside it at that height", show(c.body));
            return Err(way_blocked(None, why).refusal);
        }
        let walk = Walk {
            body: c.body,
            from: c.feet,
            to: beside,
            speed: pace(c.feet, beside, slide),
        };
        holds(c, &steps_of(&walk, n)?)?;
        walks.push(walk);
    }
    let ends = |c: &Carrier| {
        let walk = walks.iter().find(|w| w.body == c.body);
        walk.map_or(c.feet, |w| w.to)
    };
    let unfit = |c: &Carrier| Some(under(c.body, ends(c))?.refusal(c.body));
    if let Some(r) = carriers.iter().find_map(unfit) {
        return Err(r);
    }
    Ok(Fed {
        before: Vec::new(),
        via,
        rise: lower,
        slide,
        lowers: true,
        walks,
        lets: Vec::new(),
        takes: Vec::new(),
        asides: Vec::new(),
    })
}

/// Where walk `w`, set off as a slide of `slide` µs starts, has its body `at` µs into the slide (its pace brings it
/// there [`WALK_EARLY`] before the slide ends: [`pace`]).
pub(super) fn walked_to(w: &Walk, slide: Micros, at: Micros) -> Vec3 {
    let whole = i128::from((slide - WALK_EARLY).max(WALK_EARLY));
    let done = i128::from(at.clamp(0, slide)).min(whole);
    let k = |a: i64, b: i64| a + i64::try_from(i128::from(b - a) * done / whole).unwrap_or(0);
    Vec3::new(k(w.from.x, w.to.x), w.from.y, k(w.from.z, w.to.z))
}

pub(crate) fn passing_room(a: i64, b: i64) -> i64 {
    a.max(sim::ground::HUMAN_RADIUS) + b.max(sim::ground::HUMAN_RADIUS)
}

pub(crate) fn pass_clear(from: Vec3, to: Vec3, at: Vec3, room_mm: i64) -> bool {
    off_segment(at, from, to) >= i128::from(room_mm) * 1000
}

fn passing_pair_clear(w: &Walk, step: &Walk, start: Micros, slide: Micros, room: i128) -> R<bool> {
    let track = |walk: &Walk| sim::controller::Track {
        link: None,
        line: vec![walk.to],
        speed: walk.speed,
        to: walk.body,
        arrive: None,
        hold: false,
    };
    let (mut along, mut aside) = (track(w), track(step));
    let (mut a, mut b) = (w.from, step.from);
    let tick = sim::activity::carry::HOIST_TICK;
    for k in 0..slide / tick {
        let next = along.step_position(a, tick)?;
        let side = if k * tick >= start {
            aside.step_position(b, tick)?
        } else {
            b
        };
        if on_plan(a, b) < room || !keep_apart((a, next), (b, side), room) {
            return Ok(false);
        }
        (a, b) = (next, side);
    }
    Ok((a, b) == (w.to, step.to))
}

/// For each carrier of `lets` (who lets go when, µs into a slide of `slide` µs along `(dx, dz)` on the plan), its
/// step at least [`STEP_ASIDE`] off the part's line, to whichever side it may walk (`feed.walk`), from when it lets go: at a
/// set-in's pace, or faster where a walker of `walks` would otherwise come within [`STEP_ASIDE`] of it first. Refused
/// `part.way-blocked`, naming it, when it can step to neither side, or a walker would be that near before it lets go.
pub(super) fn step_asides<T>(
    t: &T,
    carriers: &[Carrier],
    (dx, dz): (i64, i64),
    slide: Micros,
    walks: &[Walk],
    lets: &[(Id, Micros)],
    feed: &Feed<T>,
) -> R<Vec<(Walk, Micros)>> {
    let far = (i128::from(dx).pow(2) + i128::from(dz).pow(2))
        .isqrt()
        .max(1);
    let tick = sim::activity::carry::HOIST_TICK;
    let mut out = Vec::new();
    for (body, at) in lets {
        let Some(c) = carriers.iter().find(|c| c.body == *body) else {
            continue;
        };
        // #8717: judged against the ground and the crew's own walks, never a body outside it. Its caller folds this
        // refusal into the put's own ([`Assembly::put`], "not fed from here"), which states its own.
        let rest = Tested::AtRest {
            thing: None,
            loose: false,
        };
        let blocked =
            |why: String| way_blocked(Some(rest), format!("{} {why}", show(c.body))).refusal;
        // Review of the step (#5386, 2): each side's end is judged by how near it comes to the lines of the walkers,
        // the feet of the crew who stand, and the ends of steps already taken; the side farther from them first, and
        // only one clear of all of them by more than the two bodies' radii (#7584: each of its own size class).
        let mine = (feed.radius)(c.body);
        let clearance = |to: Vec3| {
            let lines = walks.iter().map(|w| (w.body, w.from, w.to));
            let points = carriers
                .iter()
                .filter(|o| o.body != c.body && !walks.iter().any(|w| w.body == o.body))
                .map(|o| (o.body, o.feet, o.feet))
                .chain(
                    out.iter()
                        .map(|(w, _): &(Walk, Micros)| (w.body, w.to, w.to)),
                );
            lines
                .chain(points)
                .map(|(o, a, b)| {
                    off_segment(to, a, b) - i128::from((mine + (feed.radius)(o)) * 1000)
                })
                .min()
                .unwrap_or(i128::MAX)
        };
        let choose = |distance: i64| {
            let off =
                |v: i64| i64::try_from(i128::from(v) * i128::from(distance) / far).unwrap_or(0);
            let mut sides = [(-dz, dx), (dz, -dx)].map(|(x, z)| {
                let to = Vec3::new(c.feet.x + off(x), c.feet.y, c.feet.z + off(z));
                (clearance(to), to)
            });
            sides.sort_by_key(|(d, _)| std::cmp::Reverse(*d));
            sides
                .into_iter()
                .find(|(d, to)| *d > 0 && (feed.walk)(t, c.body, c.feet, *to))
                .map(|(_, to)| (to, distance))
        };
        // Keep a working step. With one walker passing one released carrier, try
        // the same margin beyond their combined radii as for two standard bodies.
        let side = choose(STEP_ASIDE).or_else(|| {
            let [walker] = walks else { return None };
            if carriers.len() != 2 || lets.len() != 1 || walker.body == c.body {
                return None;
            }
            // Size::apart_mm counts each body as at least standard at rest.
            let extra =
                passing_room(mine, (feed.radius)(walker.body)) - 2 * sim::ground::HUMAN_RADIUS;
            if extra <= 0 {
                return None;
            }
            choose(STEP_ASIDE + extra * 1000)
        });
        let (side, distance) = side.ok_or_else(|| {
            blocked(
                "could not step off the part's line where it lets go, clear of the crew".to_owned(),
            )
        })?;
        // The first tick a walker comes within the chosen distance of where it lets go from.
        let near = |w: &Walk, k: i64| {
            let p = walked_to(w, slide, k * tick);
            let (x, z) = (i128::from(p.x - c.feet.x), i128::from(p.z - c.feet.z));
            (x * x + z * z).isqrt() < i128::from(distance)
        };
        let comes = (0..=slide / tick)
            .find(|k| walks.iter().any(|w| near(w, *k)))
            .map(|k| k * tick);
        let speed = match comes {
            Some(k) if k <= *at => {
                return Err(blocked(
                    "would have a carrier walked in beside the part on it before it lets go"
                        .to_owned(),
                ));
            }
            Some(k) => pace(c.feet, side, k - at).max(SET_IN_PACE),
            None => SET_IN_PACE,
        };
        // Review of the step (#5386, 4): never faster than a walk; with less time than that, refused.
        if speed > STEP_MOST_PACE {
            return Err(blocked(format!(
                "would have to step {} mm off the part's line faster than a walk before a carrier walked in beside it \
                 comes near",
                distance / 1000
            )));
        }
        if distance > STEP_ASIDE {
            let w = &walks[0];
            // A wider step is new ground. Check both actual tracks, including
            // the interval before release and the final partial step.
            let room = i128::from(passing_room(mine, (feed.radius)(w.body)) * 1000);
            let step = Walk {
                body: c.body,
                from: c.feet,
                to: side,
                speed,
            };
            if !passing_pair_clear(w, &step, *at, slide, room)? {
                return Err(blocked(
                    "would pass too close to the other carrier".to_owned(),
                ));
            }
        }
        out.push((
            Walk {
                body: c.body,
                from: c.feet,
                to: side,
                speed,
            },
            *at,
        ));
    }
    Ok(out)
}

/// On each side the shortest clear slide leaves the leading carrier clear of the slot. Pick the nearer of those
/// two starts to the crew. The flag says whether its front is toward the slot there.
pub fn fed_from<T>(t: &T, to: (Vec3, Quat), from: Vec3, feed: &Feed<T>) -> Option<(Vec3, bool)> {
    let least = feed.half_length + feed.place + FEED_CLEAR;
    starts_along(from, to, feed).find_map(|(p, side, d)| {
        let p = Vec3::new(p.x, from.y, p.z);
        if legs_clear(t, p, to, feed) {
            return Some((p, front_toward(p, to)));
        }
        // At most once per side: a small skew at pickup can send the shortest slide
        // through the neighbouring part. Check the seated axis at the same distance.
        if d != least {
            return None;
        }
        let axis = feed_axis(to.1, Some(feed.load?))?;
        let exact = spot_in(Vec3::new(to.0.x, from.y, to.0.z), axis, side, d)?;
        (exact != p && legs_clear(t, exact, to, feed)).then(|| (exact, front_toward(exact, to)))
    })
}

/// Joined crews walk to the feed and can stop a little short. Keep their starts
/// on the line of the carriers, where their approach and both sweeps are judged.
pub(super) fn spots_along<T>(
    from: Vec3,
    to: (Vec3, Quat),
    feed: &Feed<T>,
) -> impl Iterator<Item = [i64; 2]> {
    starts_along(from, to, feed).map(|(p, _, _)| [p.x, p.z])
}

/// Try each side from the slot outwards. A longer slide may lose its last hold before the part rests on anything.
/// Compare the next untried start on each side. The crew's +x side still wins ties.
pub(super) fn starts_along<T>(
    from: Vec3,
    to: (Vec3, Quat),
    feed: &Feed<T>,
) -> impl Iterator<Item = (Vec3, i64, i64)> {
    let least = feed.half_length + feed.place + FEED_CLEAR;
    let axis = feed_axis(to.1, None);
    let side = |s| {
        (least..=feed.most)
            .step_by(ADMIT_STEP as usize)
            .filter_map(move |d| Some((spot_in(to.0, axis?, s, d)?, s, d)))
            .peekable()
    };
    let (mut front, mut back) = (side(1), side(-1));
    let distance = move |p: Vec3| {
        (i128::from(p.x) - i128::from(from.x)).pow(2)
            + (i128::from(p.z) - i128::from(from.z)).pow(2)
    };
    std::iter::from_fn(move || match (front.peek(), back.peek()) {
        (Some(f), Some(b)) if distance(b.0) < distance(f.0) => back.next(),
        (Some(_), _) => front.next(),
        (None, _) => back.next(),
    })
}

/// How far apart the places are that [`spots_about`] names, µm.
pub(super) const ABOUT_STEP: i64 = 250_000;

/// The places all round the slot out to `most`, nearest to a crew whose node is at `from` first (#6034): where a part is
/// fed from when no place along its length will do. A feed slides its part from any side: a wide one between posts goes
/// in over a corner.
pub(super) fn spots_about(from: Vec3, to: Vec3, most: i64) -> Vec<[i64; 2]> {
    let n = most / ABOUT_STEP;
    let far = |x: i64, z: i64, p: Vec3| i128::from(x - p.x).pow(2) + i128::from(z - p.z).pow(2);
    let mut spots: Vec<(i128, i64, i64)> = (-n..=n)
        .flat_map(|i| (-n..=n).map(move |k| (to.x + i * ABOUT_STEP, to.z + k * ABOUT_STEP)))
        .filter(|(x, z)| far(*x, *z, to) <= i128::from(most).pow(2))
        .map(|(x, z)| (far(x, z, from), x, z))
        .collect();
    spots.sort_unstable();
    spots.into_iter().map(|(_, x, z)| [x, z]).collect()
}

/// Whether the front of a crew whose node stands at `p`, turned as at `to`, is toward `to`: its node's +x runs from its
/// back to its front.
pub(super) fn front_toward(p: Vec3, to: (Vec3, Quat)) -> bool {
    to.1.rotate(Vec3::new(1 << 20, 0, 0)).is_ok_and(|u| {
        let ahead = |to: i64, p: i64, u: i64| i128::from(to - p) * i128::from(u);
        ahead(to.0.x, p.x, u.x) + ahead(to.0.z, p.z, u.z) > 0
    })
}

/// The carriers of a crew whose node stands at `from` as they would stand about it at `at`.
pub(super) fn carriers_at(
    carriers: &[Carrier],
    from: (Vec3, Quat),
    at: (Vec3, Quat),
) -> R<Vec<Carrier>> {
    let off = |e| refusal("part-pose", format!("{e:?}"));
    let turn = at.1.then(conj(from.1)?).map_err(off)?;
    let moved = |c: &Carrier| {
        let d = Vec3::new(c.feet.x - from.0.x, 0, c.feet.z - from.0.z);
        let d = turn.rotate(d).map_err(off)?;
        let feet = Vec3::new(at.0.x + d.x, c.feet.y, at.0.z + d.z);
        Ok(Carrier { feet, ..*c })
    };
    carriers.iter().map(moved).collect()
}

/// [`fed_from`] on one side of the slot only (`side` 1 or -1 along the part's length as it is seated), #9169: where
/// a part fed out that way ends over its carriers' hands.
pub fn fed_from_side<T>(
    t: &T,
    to: (Vec3, Quat),
    y: i64,
    feed: &Feed<T>,
    side: i64,
) -> Option<Vec3> {
    let mut d = feed.half_length + feed.place + FEED_CLEAR;
    while d <= feed.most {
        if let Some(p) = fed_at(t, to, y, feed, side, d) {
            return Some(p);
        }
        d += ADMIT_STEP;
    }
    None
}

/// The crew's node `d` µm from the slot on `side` of it, at height `y`, when both legs of a feed from there are
/// clear ([`fed_from`]).
fn fed_at<T>(t: &T, to: (Vec3, Quat), y: i64, feed: &Feed<T>, side: i64, d: i64) -> Option<Vec3> {
    let p = spot_along(to, side, d)?;
    let p = Vec3::new(p.x, y, p.z);
    legs_clear(t, p, to, feed).then_some(p)
}

/// The crew already reached a movable obstruction at one end. Judge the
/// shortest feed at the opposite end in full before suggesting the walk.
pub(super) fn opposite_feed<T>(
    t: &T,
    carriers: &[Carrier],
    from: (Vec3, Quat),
    end: (Vec3, Quat),
    feed: &Feed<T>,
    under: Under,
) -> Option<Vec3> {
    let (_, side, distance) = starts_along(from.0, end, feed).next()?;
    let q = fed_at(t, end, from.0.y, feed, -side, distance)?;
    let at = (q, end.1);
    let crew = carriers_at(carriers, from, at).ok()?;
    if !crew.iter().all(|c| (feed.walk)(t, c.body, c.feet, c.feet)) {
        return None;
    }
    fed_stating(t, &crew, at, end, feed, under, &mut None).ok()?;
    Some(q)
}

/// The place `d` µm from `to` along the part's length as it is seated, on `side`, at the slot's height.
pub(super) fn spot_along(to: (Vec3, Quat), side: i64, d: i64) -> Option<Vec3> {
    spot_in(to.0, feed_axis(to.1, None)?, side, d)
}

/// Along the seated part, with its sign chosen toward the front carrier for ties. Use the crew line
/// when the part stands upright or has no stated axis. Never change the pose judged by the sweep.
pub(super) fn feed_axis(crew: Quat, load: Option<&Load>) -> Option<Vec3> {
    let front = crew.rotate(Vec3::new(1 << 20, 0, 0)).ok()?;
    let Some(load) = load else { return Some(front) };
    let seated = crew.then(load.turn).ok()?;
    let Some([x, z]) = load.lies_along(seated).ok()? else {
        return Some(front);
    };
    let dot = i128::from(front.x) * i128::from(x) + i128::from(front.z) * i128::from(z);
    Some(if dot < 0 {
        Vec3::new(-x, 0, -z)
    } else {
        Vec3::new(x, 0, z)
    })
}

fn spot_in(at: Vec3, u: Vec3, side: i64, d: i64) -> Option<Vec3> {
    let l = (i128::from(u.x).pow(2) + i128::from(u.z).pow(2))
        .isqrt()
        .max(1);
    let k = |v: i64| (i128::from(side) * i128::from(v) * i128::from(d) / l) as i64;
    Some(Vec3::new(
        at.x.checked_add(k(u.x))?,
        at.y,
        at.z.checked_add(k(u.z))?,
    ))
}

/// Whether a part held at `p` and turned as it is seated is clear on both legs of its feed: up, and over to its slot.
pub(super) fn legs_clear<T>(t: &T, p: Vec3, to: (Vec3, Quat), feed: &Feed<T>) -> bool {
    let via = (Vec3::new(p.x, to.0.y, p.z), to.1);
    (feed.clear)(t, (p, to.1), via).is_ok() && (feed.clear)(t, via, to).is_ok()
}

/// The conjugate of a unit quaternion: its inverse turn. A half turn (w 0) is written with its other sign, its one
/// byte form (a crew whose front stands straight behind its back along -x faced a 2x4 the wrong way: `orientation-sign`).
pub(super) fn conj(q: Quat) -> R<Quat> {
    let [w, x, y, z] = q.parts();
    // A half turn (w 0) is written with its other sign, its one byte form (as the deck lane's #5256 has it).
    Quat::new(w, -x, -y, -z)
        .or_else(|_| Quat::new(-w, x, y, z))
        .map_err(|e| refusal("part-pose", format!("{e:?}")))
}
