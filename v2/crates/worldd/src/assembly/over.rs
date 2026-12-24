//! #9142: a part handed between two levels that goes up in steps, and where its crew sets it off from.
//!
//! A way straight up beside a floor keeps the part as far from those who stand on that floor as its carriers stand from
//! it. A wide part is then held by both levels only from a narrow band of places, narrower than a walk's end is exact.
//! So where the way straight up is not held, it goes up in steps ([`up_in_steps`]):
//!
//! 1. up to just over its carriers' heads ([`Feed::over`]);
//! 2. in, level, as far as every carrier reaches its hold where it stands, and as far as the part is clear;
//! 3. up to its place's height, where members apart take it over;
//! 4. in, level, to its place, as every feed ends.
//!
//! Who holds it is judged at every tick by the rule of any feed ([`crate::held_way`]). A place to set it off from is
//! judged by that same rule ([`judged_from`]); one from where it is held also when the crew ends its walk as far off as a
//! walk may end comes before one with no such room. The places are looked through over ticks, as a straight set-in's are.
//!
//! What decides is the part's size, the reach of those who hold it and the opening: a crate handed onto a stage and a
//! sheet handed onto a floor go by it alike. Nothing here names a kind or a role.
use super::*;

pub(super) type Pose = (Vec3, Quat);
/// A leg's end, and when the node is there, µs after the way began.
pub(super) type Leg = (Pose, Micros);

/// How far short of its carriers' reach, and of what it would meet, the step in ends, µm.
const SPARE: i64 = 10_000;
/// How finely the end of the step in is found, µm.
const FINE: i64 = 5_000;
/// The least step in worth taking, µm: less gives those above nothing.
const LEAST: i64 = 50_000;

/// The node's pose at `at` on a track from `from` (its pose and when it sets off) along `turns`.
pub(super) fn on_legs(from: Leg, turns: &[Leg], at: Micros) -> R<Pose> {
    let mut last = from;
    for (n, turn) in turns.iter().enumerate() {
        if at <= turn.1 || n + 1 == turns.len() {
            return between(last.0, turn.0, (last.1, turn.1), at);
        }
        last = *turn;
    }
    Ok(last.0)
}

/// Whether a way up in steps may do what the way straight up was refused for: too few hold it there, or it leaves its
/// carriers' reach, and there are members apart to take it over.
pub(super) fn may_help<T>(why: &Refusal, feed: &Feed<T>) -> bool {
    let held = [crate::held_way::UNHELD, "part.grip-out-of-reach"];
    !feed.apart.is_empty() && held.contains(&why.name)
}

/// The farthest `d` up to `far`, µm, that `good` holds at, every lesser one good too; None when it is not at 0.
fn farthest(far: i64, good: &dyn Fn(i64) -> bool) -> Option<i64> {
    if good(far) {
        return Some(far);
    }
    if !good(0) {
        return None;
    }
    let (mut in_, mut out) = (0, far);
    while out - in_ > FINE {
        let middle = in_ + (out - in_) / 2;
        match good(middle) {
            true => in_ = middle,
            false => out = middle,
        }
    }
    Some(in_)
}

/// The legs of a way up in steps (the module's 1 to 3) for a part whose crew holds it at `from`, to where it goes level
/// into its place `to`. Swept, that last way too. Refused with none where the carriers cannot step it in or nobody apart
/// reaches it there; with a reason and the leg it is of where its way in from there is blocked.
#[allow(clippy::type_complexity)]
pub(super) fn up_in_steps<T>(
    t: &T,
    carriers: &[Carrier],
    from: Pose,
    to: Pose,
    feed: &Feed<T>,
) -> Result<Vec<Leg>, Option<(Refusal, [Pose; 2])>> {
    let clear = |a: Pose, b: Pose| (feed.clear)(t, a, b);
    let Some(high) = (feed.over)(carriers, from.1).map(|h| h.max(from.0.y)) else {
        return Err(None);
    };
    if high >= to.0.y || out_of_reach(carriers, from).is_err() {
        return Err(None);
    }
    let via = (Vec3::new(from.0.x, to.0.y, from.0.z), from.1);
    let far = i64::try_from(on_plan(via.0, to.0)).unwrap_or(i64::MAX);
    let on = |d: i64| between(via, to, (0, far), d).unwrap_or(to);
    let low = |p: Pose| (Vec3::new(p.0.x, high, p.0.z), p.1);
    let up = low(via);
    let reached = |d: i64| out_of_reach(carriers, low(on(d))).is_ok();
    let step = farthest(far, &reached).map_or(0, |d| d - SPARE);
    // Members apart have to reach it where the step can end: asked before anything is swept.
    if step < LEAST || !taken_over(feed, on(step)) || clear(from, up).is_err() {
        return Err(None);
    }
    let free = |d: i64| clear(up, low(on(d))).is_ok() && clear(low(on(d)), on(d)).is_ok();
    let step = match free(step) {
        true => step,
        false => farthest(step, &free).map_or(0, |d| d - SPARE),
    };
    if step < LEAST {
        return Err(None);
    }
    let there = on(step);
    if let Err(blocked) = clear(there, to) {
        return Err((blocked.name == WAY_BLOCKED).then_some((blocked, [there, to])));
    }
    let mut at = 0;
    let mut here = from;
    let mut legs = Vec::new();
    for end in [up, low(there), there] {
        if end != here {
            at += set_in_time(dist(here.0, end.0));
            legs.push((end, at));
        }
        here = end;
    }
    Ok(legs)
}

/// Whether a crew that holds its part as `carriers` do with its node at `from` would have it held the whole way into its
/// place `to` if it stood about `at` as it stands about its node now: every carrier on ground it can stand on, every leg
/// clear, enough holding it at every tick. A pure question: it reads the tree and moves nothing.
pub(crate) fn holds_from<T>(
    t: &T,
    carriers: &[Carrier],
    (from, at, to): (Pose, Vec3, Pose),
    feed: &Feed<T>,
    under: Under,
) -> bool {
    let at = (at, to.1);
    carriers_at(carriers, from, at).is_ok_and(|crew| {
        crew.iter().all(|c| (feed.walk)(t, c.body, c.feet, c.feet))
            && fed_stating(t, &crew, at, to, feed, under, &mut None).is_ok()
    })
}

/// The places a crew is sent to with a part to hand up: those [`fed_from`] tries, then those all round the place,
/// nearest the crew first.
pub(super) fn places<T>(from: Vec3, to: Pose, feed: &Feed<T>) -> Vec<[i64; 2]> {
    let along = starts_along(from, to, feed).map(|(p, ..)| [p.x, p.z]);
    along.chain(spots_about(from, to.0, feed.most)).collect()
}

/// Whether the part is held the whole way from a node at `at` ([`holds_from`]): none where it is not, else whether it is
/// also with the crew a walk's end off to any side. One held with no such room is told of only for `any`. Who would hold
/// it is asked first, as if nothing were in its way: a sweep reads the ground and costs far more, and `swept` counts the
/// ways it was asked of.
pub(super) fn judged_from<T>(
    t: &T,
    carriers: &[Carrier],
    (from, at, to): (Pose, Vec3, Pose),
    feed: &Feed<T>,
    under: Under,
    any: bool,
    swept: &mut usize,
) -> Option<bool> {
    const OFF: i64 = skills::route::AT_SPOT;
    let unswept = Feed {
        clear: &|_, _, _| Ok(()),
        ..*feed
    };
    let asked = |p: Vec3, feed: &Feed<T>| holds_from(t, carriers, (from, p, to), feed, under);
    let off = [(OFF, 0), (-OFF, 0), (0, OFF), (0, -OFF)]
        .map(|(x, z)| Vec3::new(at.x + x, at.y, at.z + z));
    if !asked(at, &unswept) {
        return None;
    }
    let room = off.iter().all(|p| asked(*p, &unswept));
    if !room && !any {
        return None;
    }
    let mut held = |p: Vec3| {
        *swept += 1;
        asked(p, feed)
    };
    held(at).then(|| room && off.iter().all(|p| held(*p)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::held_way::{Grip, Stands, UNHELD};
    use replica::ids::Scope;

    const MM: i64 = 1_000;
    const REACH: i64 = 2_060 * MM;
    /// A stage 2.4 m up whose edge runs along x at z 0.3 m.
    const STAGE: i64 = 2_400 * MM;
    const EDGE: i64 = 300 * MM;
    /// A crate 1.0 by 0.4 by 0.4 m, its grips 0.2 m up at the corners of its long sides.
    const CORNERS: [(i64, i64); 4] = [(-500, -200), (500, -200), (-500, 200), (500, 200)];

    fn id(n: u64) -> Id {
        Id::new(Scope([0x32; 16]), n).unwrap()
    }

    fn grip(k: usize) -> Vec3 {
        Vec3::new(CORNERS[k].0 * MM, 200 * MM, CORNERS[k].1 * MM)
    }

    /// The two who carry it by the side away from the stage, 0.4 m behind their grips, its node at `z`.
    fn below(z: i64) -> [Carrier; 2] {
        [0, 1].map(|k| Carrier {
            body: id(k as u64 + 1),
            feet: Vec3::new(CORNERS[k].0 * MM, 0, z - 600 * MM),
            reach: REACH,
            grip: grip(k),
            hands: None,
        })
    }

    /// The crate put onto the stage from `z`, two on the stage 0.34 m back from its edge: carried over heads 1.8 m up at
    /// least where `over`, the opening over the stage as deep as `deep` lets its far side go.
    fn put<A>(over: bool, deep: i64, ask: impl FnOnce(&Feed<()>, (Vec3, Quat)) -> A) -> A {
        let stands = [2, 3].map(|k| Stands {
            body: id(k as u64 + 1),
            feet: Vec3::new(CORNERS[k].0 * MM, STAGE, EDGE + 340 * MM),
            reach: REACH,
            spare: 2,
        });
        let grips = [0, 1, 2, 3].map(|k| Grip {
            at: grip(k),
            hands: None,
            needs: 2,
            by: Vec::new(),
        });
        let clear = |_: &(), a: (Vec3, Quat), b: (Vec3, Quat)| {
            let far = a.0.z.max(b.0.z) + 200 * MM;
            let meets = (a.0.y.min(b.0.y) < STAGE && far > EDGE) || far > deep;
            match meets {
                true => Err(way_blocked(None, "would pass through the stage".to_owned()).refusal),
                false => Ok(()),
            }
        };
        let high = |_: &[Carrier], _: Quat| over.then_some(1_800 * MM);
        let feed = Feed::<()> {
            load: None,
            most: 3_000 * MM,
            half_length: 500 * MM,
            place: 0,
            clear: &clear,
            straight: &|_, _, _| Ok(()),
            planned: &|_, _, _, _| None,
            meets: &|_, _, _| false,
            bears: &|_, _| false,
            walk: &|_, _, a, b| a == b,
            radius: &|_| 300,
            apart: &stands,
            grips: &grips,
            over: &high,
            reads: &|_| Reads {
                fixed: None,
                ground: 0,
                carriers: Vec::new(),
            },
        };
        ask(&feed, (Vec3::new(0, STAGE, 600 * MM), Quat::IDENTITY))
    }

    fn hands(z: i64) -> (Vec3, Quat) {
        (Vec3::new(0, 850 * MM, z), Quat::IDENTITY)
    }

    /// A crate handed onto a stage from 0.8 m off its edge: straight up, those on the stage never reach it before the two
    /// below let go. Up in steps they do, and it is held at every tick.
    #[test]
    fn a_crate_goes_up_in_steps_onto_a_stage_out_of_reach_straight_up() {
        let from = hands(-500 * MM);
        let crew = below(-500 * MM);
        let straight = put(false, i64::MAX, |f, to| fed(&(), &crew, from, to, f));
        let why = straight.expect_err("not straight up");
        assert!(
            [UNHELD, "part.grip-out-of-reach"].contains(&why.name),
            "{why}"
        );
        let f = put(true, i64::MAX, |f, to| fed(&(), &crew, from, to, f)).expect("in steps");
        println!("{f:?}");
        let [(up, t1), (over, t2)] = f.before[..] else {
            panic!("two turns before it rises: {f:?}");
        };
        assert_eq!(
            up.0,
            Vec3::new(0, 1_800 * MM, -500 * MM),
            "over their heads"
        );
        // 0.4 m behind their grips, with 0.7 m of reach on the plan: 0.3 m in, less what is spared.
        let step = over.0.z - up.0.z;
        assert!((280 * MM..=290 * MM).contains(&step), "{step}");
        assert_eq!(f.via.0, Vec3::new(0, STAGE, over.0.z), "and up from there");
        assert!(0 < t1 && t1 < t2 && t2 < f.rise, "one after the other");
        assert_eq!(f.takes.len(), 2);
        let last_let = f.lets.iter().map(|l| l.1).min().unwrap();
        assert!(f.takes.iter().all(|t| t.2 < last_let && t.3.is_none()));
    }

    /// Where the opening over the stage is too shallow for it, the part is refused by that name, however it goes up.
    #[test]
    fn an_opening_too_small_is_refused_as_a_blocked_way() {
        for z in [-500, -250] {
            let (from, crew) = (hands(z * MM), below(z * MM));
            let r = put(true, 700 * MM, |f, to| fed(&(), &crew, from, to, f));
            assert_eq!(r.expect_err("too shallow").name, WAY_BLOCKED, "from {z}");
        }
    }

    /// The place named to set it off from holds it the whole way, also with its crew a walk's end off to any side.
    #[test]
    fn a_place_to_set_it_off_from_has_room_for_a_walks_end() {
        const OFF: i64 = skills::route::AT_SPOT;
        let from = hands(-1_900 * MM);
        let crew = below(-1_900 * MM);
        put(true, i64::MAX, |f, to| {
            let judged = |at: [i64; 2]| {
                let p = Vec3::new(at[0], from.0.y, at[1]);
                let ask = (from, p, to);
                let room = judged_from(&(), &crew, ask, f, NOBODY_UNDER, false, &mut 0);
                (room == Some(true)).then_some(p)
            };
            let p = places(from.0, to, f).into_iter().find_map(judged);
            let p = p.expect("a place");
            println!("{p:?}");
            for (x, z) in [(0, 0), (OFF, 0), (-OFF, 0), (0, OFF), (0, -OFF)] {
                let at = Vec3::new(p.x + x, p.y, p.z + z);
                assert!(holds_from(&(), &crew, (from, at, to), f, NOBODY_UNDER));
            }
        });
    }

    #[test]
    fn a_track_goes_from_turn_to_turn() {
        let at = |y: i64| (Vec3::new(0, y, 0), Quat::IDENTITY);
        let turns = [(at(10), 100), (at(30), 200)];
        let y = |t| on_legs((at(0), 0), &turns, t).unwrap().0.y;
        assert_eq!(
            [-5, 0, 50, 100, 150, 200, 900].map(y),
            [0, 0, 5, 10, 20, 30, 30]
        );
    }
}
