//! Keeping clear (#10179): when a walk, as it will go, meets somebody's way in the next [`AHEAD`], or somebody comes to it,
//! the change the world writes. It never plans anybody else's way and is in nobody's: the one that makes room is always
//! the thing itself.
//!
//! Somebody who starts to walk right beside it can be on it before it is out of the way. Then the two overlap for that
//! moment and the walker goes on unhindered: this code makes the time short, it does not promise there is none. One who
//! stops right on it has room again as soon as it can get away.

use std::cell::Cell;

use replica::pose::Vec3;
use replica::roam::{
    self, APART_MOST, Change, GLIDE, Moved, ONE, Reading, Rest, Roam, Run, TURN, Walk, between,
    mix, unit,
};
use replica::time::Micros;

use super::choose::BOW;
use super::{Ground, Wants, dist, flat, off_line, within};

/// How far ahead of itself it looks, world time µs.
pub const AHEAD: Micros = 4_000_000;
/// How often it looks while somebody is near, µs.
pub const OFTEN: Micros = 250_000;
/// The longest it goes without looking, µs.
pub const SELDOM: Micros = 10_000_000;
/// How near to it somebody's walk ends that comes to it, µm.
pub const VISIT: i64 = 1_300_000;
/// How near somebody who comes to it is when it stands for them, µm.
const VISIT_FROM: i64 = 8_000_000;
/// How long it waits for somebody who has come to it, µs.
pub const VISIT_STAY: Micros = 20_000_000;
/// How long a plan to get out of the way is followed when it is weighed, µs.
const WEIGHED: Micros = 6_000_000;
/// The longest it waits for somebody to pass before it looks again, µs.
const PASS_MOST: Micros = 10_000_000;
/// One moment to the next when paths are compared, µs.
const MOMENT: Micros = 200_000;
/// In this time it gets clear of somebody who is on it already, µs: from here on their rooms count as anybody's.
const CLEAR: Micros = 3_000_000;
/// A new plan must be better than the one it has by this much room, µm: a thing with nowhere good to go keeps still.
const BETTER: i64 = 100_000;
/// Room between it and somebody beyond both their own, once they have passed, µm.
const PASSED: i64 = 300_000;
/// How much way is asked for, in one look, for a way back to its walk, µm: past that its walk is chosen again.
const BACK_MOST: i64 = 100_000_000;
/// The longest a thing that stands waits before it turns to go when it is given a walk, µs: each its own time, so many
/// placed in one moment do not set out as one. With somebody on the way to it there is no such wait.
const PAUSE: Micros = 2_000_000;
/// How many clocks (seeds) are looked at for a walk that takes it away from where it stands at once, to a rest like any.
const CLOCKS: i64 = 32;
/// How many places compared with somebody's take as long as laying out a walk by one such clock.
const LAID: usize = 1_000;
/// It is a rest like any when it is no longer than this, or than its kind's longest, µs: whoever comes back to a walk has
/// two turns to make there, so for a kind that never rests longer than those next to no clock would do.
const LIKE_ANY: Micros = 3 * TURN;
/// A rest nearer than this is where the thing stands already, µm: no two places of a walk are so near.
const AWAY: i64 = 300_000;
/// What a new walk's hashes are for.
const TAG_PAUSE: u64 = 23;
const TAG_CLOCK: u64 = 24;
/// How far aside it may go, µm.
const ASIDE: [i64; 3] = [600_000, 1_000_000, 1_500_000];
/// Eight ways round, thousandths.
const ROUND: [[i64; 2]; 8] = [
    [0, 1000],
    [707, 707],
    [1000, 0],
    [707, -707],
    [0, -1000],
    [-707, -707],
    [-1000, 0],
    [-707, 707],
];

/// Somebody on the ground near it: a body, or one end of what a crew carries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mover {
    pub at: [i64; 2],
    /// The corners of the way ahead, in order; none for somebody who stands.
    pub ahead: Vec<[i64; 2]>,
    /// µm a second along it.
    pub speed: i64,
    /// The room it takes, µm from its middle.
    pub room: i64,
}

impl Mover {
    /// Where it will be `dt` µs from now, if it goes on as it goes.
    pub fn after(&self, dt: Micros) -> [i64; 2] {
        let mut left = (i128::from(self.speed) * i128::from(dt) / i128::from(ONE)) as i64;
        let mut p = self.at;
        for c in &self.ahead {
            let d = dist(p, *c);
            if d > left {
                let part = |k: usize| {
                    p[k] + (i128::from(c[k] - p[k]) * i128::from(left) / i128::from(d)) as i64
                };
                return [part(0), part(1)];
            }
            left -= d;
            p = *c;
        }
        p
    }

    fn moves(&self) -> bool {
        self.speed > 0 && !self.ahead.is_empty()
    }

    fn ends(&self) -> [i64; 2] {
        self.ahead.last().copied().unwrap_or(self.at)
    }

    /// Whether it can come to where a thing at `p` that goes at `speed` may be, `for_us` µs from now at the latest.
    fn can_meet(&self, p: [i64; 2], half: i64, speed: i64, for_us: Micros) -> bool {
        let both = i128::from(self.speed) + i128::from(speed);
        let far = (both * i128::from(for_us) / i128::from(ONE)) as i64;
        within(self.at, p, far + self.room + half)
    }

    /// Whether it can be here while a thing at `p` that goes at `speed` looks ahead, or is near and may come to it.
    fn matters(&self, p: [i64; 2], half: i64, speed: i64) -> bool {
        self.can_meet(p, half, speed, AHEAD) || (self.moves() && within(self.at, p, VISIT_FROM))
    }

    /// The room between it and a thing at `p` `half` µm to each side, `dt` µs from now.
    fn gap(&self, dt: Micros, p: [i64; 2], half: i64) -> i64 {
        dist(self.after(dt), p) - self.room - half
    }
}

/// What a look finds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Look {
    /// It goes on as it is.
    On,
    /// It does this, and then its walk again.
    Change(Change),
    /// It should get away, and no way leads back to its walk: its walk must be chosen again from where it is.
    Lost,
}

/// How a path does among everybody, the better the greater: how it ends (0 for clear of everybody from [`CLEAR`] on, else
/// how deep in somebody's room, µm below zero), then the least room on all of it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Room {
    ends: i64,
    least: i64,
}

impl Room {
    fn clear(self) -> bool {
        self.ends >= 0 && self.least >= 0
    }

    /// Better than `than` by enough to be worth a change.
    fn better(self, than: Room) -> bool {
        self.ends >= than.ends.saturating_add(BETTER)
            || self.least >= than.least.saturating_add(BETTER)
    }
}

/// How a thing that is where `at` says does over `until` µs from now. Somebody already on it at the start is counted in
/// the least room only while the two come nearer still, and in how it ends as everybody is.
fn room(
    at: impl Fn(Micros) -> [i64; 2],
    movers: &[&Mover],
    half: i64,
    until: Micros,
    ground: &impl Ground,
) -> Room {
    let here = at(0);
    ground.compared(movers.len() * (until / MOMENT) as usize);
    let first: Vec<i64> = movers.iter().map(|m| m.gap(0, here, half)).collect();
    let mut room = Room {
        ends: 0,
        least: i64::MAX,
    };
    let mut dt = MOMENT;
    while dt <= until {
        let p = at(dt);
        for (m, first) in movers.iter().zip(&first) {
            let gap = m.gap(dt, p, half);
            if dt >= CLEAR {
                room.ends = room.ends.min(gap);
            }
            // A gap that was already there and does not close is nobody's way being crossed.
            if gap < *first - MOMENT / 10 || gap >= 0 {
                room.least = room.least.min(gap);
            }
        }
        dt += MOMENT;
    }
    room
}

/// Whether a thing at `here` that goes at `speed` has anybody of `movers` to look at more closely: without one [`look`]
/// says [`Look::On`].
pub fn heeds<'a>(
    here: [i64; 2],
    speed: i64,
    wants: &Wants,
    movers: impl IntoIterator<Item = &'a Mover>,
) -> bool {
    let fast = wants.hurry.max(speed);
    let mut all = movers.into_iter();
    all.any(|m| m.matters(here, wants.half, fast))
}

/// Whether, and how, the thing on `moved` at world time `t` makes way for `movers`.
pub fn look(
    moved: &Moved,
    t: Micros,
    wants: &Wants,
    movers: &[Mover],
    ground: &impl Ground,
) -> Look {
    let now = moved.at(t);
    let here = flat(now.at);
    let half = wants.half;
    if !heeds(here, now.speed, wants, movers) {
        return Look::On;
    }
    let fast = wants.hurry.max(now.speed);
    // Whoever cannot come to it while a plan is followed is no part of any.
    let near = |for_us| -> Vec<&Mover> {
        let meets = |m: &&Mover| m.can_meet(here, half, fast, for_us);
        movers.iter().filter(meets).collect()
    };
    let goes = |dt| flat(moved.at(t + dt).at);
    let as_it_goes = room(goes, &near(AHEAD), half, AHEAD, ground);
    // One it waits for already, or is about to, is waited for.
    let waits = moved.change.as_ref().and_then(Change::waits).unwrap_or(t);
    let visitor = movers.iter().find(|m| {
        m.moves()
            && within(m.ends(), here, VISIT)
            && within(m.at, here, VISIT_FROM)
            && waits < t + comes_in(m) + ONE
    });
    if as_it_goes.clear() && visitor.is_none() {
        return Look::On;
    }
    let near = near(WEIGHED);
    let begins = beginning(&now, t, ground);
    let stands = begins.stands();
    let mut best: Option<(Room, Change)> = None;
    let to = std::iter::once(stands).chain(
        ASIDE
            .iter()
            .flat_map(|far| ROUND.map(|[x, z]| [x * (far / 1000), z * (far / 1000)]))
            .filter_map(|[x, z]| {
                let p = ground.rest([stands.x + x, stands.z + z])?;
                ground.way(stands, flat(p))
            }),
    );
    for to in to {
        let mut c = begins.clone();
        c.runs.push(Run {
            to,
            speed: wants.hurry,
            stay: WEIGHED,
            hurries: true,
            sees: None,
        });
        // It sets out before it has glided out: straight across that corner is open ground too.
        let across = || {
            let on = c.read(t + GLIDE).map_or(to, |r| r.at);
            ground.way(now.at, flat(on)).is_some()
        };
        if c.glide > 0 && to != stands && !across() {
            continue;
        }
        let at = |dt| flat(c.read(t + dt).map_or(to, |r| r.at));
        let room = room(at, &near, half, WEIGHED, ground);
        if best.as_ref().is_none_or(|(b, _)| room > *b) {
            best = Some((room, c));
        }
        if room.clear() {
            break;
        }
    }
    let Some((room, mut c)) = best else {
        return Look::On;
    };
    if visitor.is_none() && !room.clear() && !room.better(as_it_goes) {
        return Look::On;
    }
    let to = c.runs[0].to;
    c.runs[0].stay = 0;
    let arrives = c.until() - TURN - t;
    let (stay, sees) = match visitor {
        Some(m) => (comes_in(m) + VISIT_STAY - arrives, m.ends()),
        None => {
            let passed = passed(movers, flat(to), half, arrives);
            // What it waited for it still waits for, aside.
            (
                passed.max(waits - t) - arrives,
                nearest(movers, flat(to), arrives),
            )
        }
    };
    c.runs[0].stay = stay.max(ONE);
    c.runs[0].sees = Some(unit([
        i128::from(sees[0]) - i128::from(to.x),
        i128::from(sees[1]) - i128::from(to.z),
    ]));
    match rejoin(c, [moved.roam.clone()], wants, movers, ground) {
        Some(Moved {
            change: Some(c), ..
        }) => Look::Change(c),
        _ => Look::Lost,
    }
}

/// How long until a walker is where it goes, µs.
fn comes_in(m: &Mover) -> Micros {
    let mut long = 0;
    let mut p = m.at;
    for c in &m.ahead {
        long += dist(p, *c);
        p = *c;
    }
    (i128::from(long) * i128::from(ONE) / i128::from(m.speed.max(1))) as i64
}

/// When everybody has gone by a thing at `p`, or stands, µs from now; not before `from`.
fn passed(movers: &[Mover], p: [i64; 2], half: i64, from: Micros) -> Micros {
    let mut dt = from;
    while dt < from + PASS_MOST {
        let gone = |m: &Mover| {
            let (a, b) = (m.gap(dt, p, half), m.gap(dt + MOMENT, p, half));
            (a >= PASSED && b >= a) || (a == b)
        };
        if movers.iter().all(gone) {
            break;
        }
        dt += MOMENT;
    }
    dt
}

fn nearest(movers: &[Mover], p: [i64; 2], dt: Micros) -> [i64; 2] {
    movers
        .iter()
        .map(|m| m.after(dt))
        .min_by_key(|q| dist(*q, p))
        .unwrap_or(p)
}

/// A change that begins at `t` as the thing then is, with no run yet. Where it would glide to ground that is not open (a
/// step past the end of its way, or ground cut away) it stands at once.
fn beginning(now: &Reading, t: Micros, ground: &impl Ground) -> Change {
    let mut change = Change {
        since: t,
        from: now.at,
        facing: now.facing,
        heads: now.heads,
        glide: now.speed,
        went: now.went.min(APART_MOST),
        runs: Vec::new(),
        last: now.facing,
    };
    let there = flat(change.stands());
    if change.glide > 0 && (ground.rest(there).is_none() || ground.way(now.at, there).is_none()) {
        change.glide = 0;
    }
    change
}

/// Whether a straight way from `a` to `c` keeps off everybody of `movers` who stands. One it is already nearer to than that
/// it may walk away from.
fn past(movers: &[Mover], a: Vec3, c: Vec3, half: i64) -> bool {
    movers.iter().filter(|m| !m.moves()).all(|m| {
        let keeps = (m.room + half).min(dist(m.at, flat(a)));
        off_line(m.at, flat(a), flat(c)) >= keeps
    })
}

/// `change` with its way back to a walk: to the first rest it can be at while the thing rests there, straight from where
/// its runs end or by where it began, through nobody of `movers` who stands. The walk is the first of `roams`, all of the
/// same places, on which that is elsewhere than where its runs end and it stands there no longer than it ever rests (or than
/// [`LIKE_ANY`]); or the one nearest to that.
fn rejoin(
    change: Change,
    roams: impl IntoIterator<Item = Roam>,
    wants: &Wants,
    movers: &[Mover],
    ground: &impl Ground,
) -> Option<Moved> {
    let begins = change.stands();
    let from = change.runs.last().map_or(begins, |r| r.to);
    let run = |to: Vec3| Run {
        to,
        speed: wants.speed,
        stay: 0,
        hurries: false,
        sees: None,
    };
    let left = Cell::new(BACK_MOST);
    let reaches = |a: Vec3, c: Vec3| {
        if flat(a) == flat(c) {
            return true;
        }
        if !past(movers, a, c, wants.half) {
            return false;
        }
        left.set(left.get() - dist(flat(a), flat(c)));
        left.get() >= 0 && ground.way(a, flat(c)).is_some()
    };
    let mut round = None;
    // The same few places come again and again: each asked once.
    let mut by: Vec<(Vec3, Option<Vec<Run>>)> = Vec::new();
    let mut back = |roam: &Roam| {
        for rest in roam.rests(change.since) {
            let known = by.iter().position(|(p, _)| *p == rest.at);
            let k = known.unwrap_or_else(|| {
                let runs = if reaches(from, rest.at) {
                    Some(vec![run(rest.at)])
                } else if *round.get_or_insert_with(|| reaches(from, begins))
                    && reaches(begins, rest.at)
                {
                    Some(vec![run(begins), run(rest.at)])
                } else {
                    None
                };
                by.push((rest.at, runs));
                by.len() - 1
            });
            let Some(runs) = &by[k].1 else { continue };
            let mut c = change.clone();
            c.runs.extend(runs);
            c.last = rest.facing;
            if c.until() <= rest.until - TURN {
                let stays = dist(flat(rest.at), flat(from)) < AWAY;
                let stands = rest.until - (c.until() - TURN);
                let early = rest.from - c.until();
                if let Some(last) = c.runs.last_mut() {
                    last.stay = early.max(0);
                }
                return Some((c.load().ok()?, (stays, stands)));
            }
        }
        None
    };
    // The best so far, by whether it stays where it stands and how long it then stands at one place.
    let mut best: Option<((bool, Micros), Moved)> = None;
    for roam in roams {
        let Some((change, does)) = back(&roam) else {
            continue;
        };
        if best.as_ref().is_none_or(|(b, _)| does < *b) {
            let change = Some(change);
            best = Some((does, Moved { roam, change }));
        }
        if !does.0 && does.1 <= wants.rest[1].max(LIKE_ANY) {
            break;
        }
    }
    best.map(|(_, moved)| moved)
}

/// The thing that is as `now` at `t` taken onto the walk `roam`, just chosen for it: by `first`, when it does not stand on
/// the walk's ground and that is the ground beside it. `None` when none of its places can be walked to straight, past
/// everybody of `movers` who stands.
///
/// It turns to go within [`PAUSE`], and at once when somebody walks who can be here within [`AHEAD`]. A walk is read from the world's time, so it may be most of a minute from coming by
/// where the thing stands: then the same places are given another clock ([`CLOCKS`]), here, before the walk is written.
pub fn onto(
    now: &Reading,
    t: Micros,
    first: Option<Vec3>,
    roam: Roam,
    wants: &Wants,
    movers: &[Mover],
    ground: &impl Ground,
) -> Option<Moved> {
    let walk = roam.walk().clone();
    let mut change = beginning(now, t, ground);
    let run = |to: Vec3, stay: Micros| Run {
        to,
        speed: wants.speed,
        stay,
        hurries: false,
        sees: None,
    };
    let goes = walk.places.len() > 1;
    let here = flat(now.at);
    let comes = |m: &Mover| m.speed > 0 && m.can_meet(here, wants.half, 0, AHEAD);
    if goes && now.speed == 0 && !movers.iter().any(comes) {
        let pause = between(mix(walk.seed, 0, 0, TAG_PAUSE), 0, PAUSE);
        change.runs.push(run(change.stands(), pause));
    }
    change.runs.extend(first.map(|to| run(to, 0)));
    let clocks = if goes { CLOCKS } else { 1 };
    let others = (1..clocks).filter_map(|k| {
        ground.compared(LAID);
        let walk = Walk {
            seed: roam::seed(mix(walk.seed, k, 0, TAG_CLOCK)),
            ..walk.clone()
        };
        walk.load().ok()
    });
    let roams = std::iter::once(roam).chain(others);
    rejoin(change, roams, wants, movers, ground)
}

/// Whether a thing on `moved` may go on for the next `for_s` µs from `t` on: that much of its way, straight, is open
/// ground, or it stands. Asked while its walk is being checked on ground that was cut again.
pub fn goes_on(moved: &Moved, t: Micros, for_s: Micros, ground: &impl Ground) -> bool {
    let (a, c) = (moved.at(t).at, moved.at(t + for_s).at);
    flat(a) == flat(c) || ground.way(a, flat(c)).is_some()
}

/// Whether what is left of `moved`'s change at `t` lies on open ground: from where it is to every end of a run to come.
pub fn change_holds(moved: &Moved, t: Micros, ground: &impl Ground) -> bool {
    let ahead = moved.change.as_ref().map(|c| c.ahead(t));
    let mut at = moved.at(t).at;
    ahead.unwrap_or_default().into_iter().all(|to| {
        let open = flat(at) == flat(to) || ground.way(at, flat(to)).is_some();
        at = to;
        open
    })
}

/// The walk of a thing that is as `now` at `t` and has nowhere to go: it stops, and rests there until another is chosen.
pub fn stands(
    now: &Reading,
    t: Micros,
    wants: &Wants,
    seed: u64,
    ground: &impl Ground,
) -> Option<Moved> {
    let mut change = beginning(now, t, ground);
    let at = change.stands();
    let roam = Walk {
        places: vec![at],
        speed: wants.speed,
        rest: wants.rest,
        bow: BOW,
        seed: roam::seed(seed),
    }
    .load()
    .ok()?;
    let long = |r: &Rest| r.until - TURN > t + 2 * TURN;
    let rest = roam.rests(t).into_iter().find(long)?;
    change.last = rest.facing;
    change.runs.push(Run {
        to: at,
        speed: wants.speed,
        stay: 0,
        hurries: false,
        sees: None,
    });
    let early = rest.from - change.until();
    change.runs[0].stay = early.max(0);
    Some(Moved {
        roam,
        change: Some(change.load().ok()?),
    })
}

/// When it looks again, µs from now, at `here` among `movers`, none of whom goes faster than `fastest`: somebody far away
/// costs nothing.
pub fn next_look<'a>(
    here: [i64; 2],
    movers: impl IntoIterator<Item = &'a Mover>,
    wants: &Wants,
    fastest: i64,
) -> Micros {
    let mut near = i64::MAX / 4;
    for m in movers {
        // Most are farther than the nearest so far.
        if within(m.at, here, near + m.room + wants.half) {
            near = near.min(m.gap(0, here, wants.half));
        }
    }
    let speed = i128::from(fastest.max(1)) + i128::from(wants.hurry);
    let free = i128::from(near) * i128::from(ONE) / speed - i128::from(AHEAD);
    (free as i64).clamp(OFTEN, SELDOM)
}
