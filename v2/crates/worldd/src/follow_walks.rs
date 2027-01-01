//! A follow whose leader crossed a link (#7183). A standing `souls:follow` along a trail or beside its leader
//! (`sim::orders`, `skills::close::Follow`; #9121: hand in hand) walks by velocity, in close quarters: it never
//! crosses a link. When the leader stands on another node than its follower (through a doorway, up a stair), the
//! world pauses the follow and gives the follower one planned walk to where the leader stands, by the town's route as
//! any walk:
//! shut doors asked to open under their rules, narrow links taken in turns, other bodies' room, support and
//! admission all as a walk's. When the walk has brought it onto its leader's node the follow takes up the trail again
//! there. A walk refused or ended short ends the follow by the walk's own reason (`souls:order-ended`), the follower
//! standing where the walk left it; any move of its own that takes its legs ends it displaced. Nothing here touches
//! the leader, the clock or any other body.
//!
//! A follower beside its leader is walked the same way on its leader's own floor when it is out of its place's reach
//! (#9121: the leader went through a door of that floor, or round a wall, where it cannot follow straight). That
//! walk ends once it is back within reach; one that does not start leaves the follow as it is.
//!
//! So is a follower along a trail that is held on its leader's own floor past its follow's bound (#12134: it makes no
//! way toward its leader, a table, a fence or somebody between them; `sim::orders::Orders::held`). That walk ends once
//! the straight way to its leader is free, and the follow goes on from there. One that came as near as the others
//! there allow leaves the follower waiting until its leader goes on. Where no way leads to its leader (shut in, a gap
//! narrower than the body) it is not walked about: it stands where it was held, and tries again as its skill does. The
//! third time in a row that no way leads there, or that such a walk is refused or ends by a reason, ends the follow, by
//! `souls:no-way` or by that reason.
//!
//! A leader in a place that stays where it is (on a bench, in a bed) is walked up to and stayed by: a follower along a
//! trail that is past its follow's bound from where one stands to get into that place is walked there by the same
//! planned walk, which stops at its gap. It waits there, and takes the trail up once its leader gets up. Where no way
//! leads there the follow ends by `souls:no-way`, as above.
//!
//! A follower that stands on no floor, and a leader in a place that moves (a ride, a boat) or carried across a link,
//! are left as they are: the follower waits, standing still, until its leader is on a floor or in a place that stays.
use std::collections::BTreeMap;

use replica::bodies::Class;
use replica::ids::Id;
use replica::kinds::sizes::Size;
use replica::pose::{Support, Vec3};
use replica::time::Micros;
use sim::controller::Stance;
use sim::orders::{DISPLACED, Order, What};
use sim::walk::node_of;

use crate::bodies::{Ask, Asked, Bodies};

/// Walks after a leader in a row that end short of the node they were sent to with no reason of their own: past this,
/// the follow ends `souls:no-way`. A walk that reaches its node clears the count, so a leader that goes on through one
/// doorway after another is walked after as far as it goes.
pub const WALKS_MOST: u32 = 3;

/// The followers the world is walking after their leaders, and how each walk ended.
#[derive(Default)]
pub struct Walks {
    /// By follower: the walk it was sent on.
    going: BTreeMap<Id, Sent>,
    /// How each of those walks ended, as the bodies' step said, until it is read.
    ended: BTreeMap<Id, Result<(), String>>,
    /// By follower: the walks in a row that ended short of their node, and its order's intent.
    tries: BTreeMap<Id, (u32, Id)>,
    /// By follower: where its leader stood when its last walk after it on their own floor ended and left it out of
    /// its place's reach, or past its follow's bound. No walk brings it nearer a leader that still stands there.
    short: BTreeMap<Id, Vec3>,
    /// By follower beside its leader: the walks after it on their own floor, in a row, that got it nowhere
    /// ([`Walks::nowhere`]), and how far from its leader the last one that ended left it, µm. At [`WALKS_MOST`] the
    /// follow ends as its skill would end it (`skills::close::LOST_PLACE`): there is no way to its leader on that
    /// floor. By follower along a trail: the times in a row there was no way ([`Walks::no_way`]).
    lost: BTreeMap<Id, (u32, i64)>,
    /// By follower: its order's intent, whose `short` and `lost` those are. A new follow begins with neither.
    whose: BTreeMap<Id, Id>,
}

/// A walk after a leader, as it was sent.
struct Sent {
    /// The walk and the follower's order, by intent.
    walk: Id,
    order: Id,
    /// The node its leader stood on, and its point there.
    node: Id,
    at: Vec3,
    /// The follower stood on that node too (#9121, #12134).
    same: bool,
}

/// A leader this far from where its follower's walk was sent, µm, has walked on.
const MOVED_ON: i64 = 200_000;

/// A walk after a leader stops once its follower, beside it, is this near it on its floor, µm, and the follower takes
/// its place up again by its skill. Its skill closes only from within `skills::close::LET_GO`; this is inside that by
/// what a walking leader gains in the ticks between the walk's stop and the skill's first step (three ticks at a
/// walk's pace, 0.2 m, and as much again): more in a world whose walk is faster (#8641), less where it is slower.
fn back_in(b: &Bodies) -> i64 {
    skills::close::LET_GO - 300_000 * b.paces().walk() / crate::bodies::WALK
}

/// The gait of a walk after a leader on the follower's own floor: faster than the leader walks (in every world,
/// `sim::gaits::JOG_OVER`), so each walk ends nearer it than the last.
const AFTER: &str = sim::gaits::JOG.name;

/// A standing follow the world may walk after its leader: not a place at an offset, which is a carry crew's: its way
/// through a door is its carry's, not a walk of its own.
struct Kept {
    follower: Id,
    leader: Id,
    order: Id,
    actor: replica::effects::Actor,
    /// It keeps a place beside its leader; else it follows its trail.
    beside: bool,
    /// Along a trail: the gap it keeps and the bound it is to be within, µm.
    gap: i64,
    bound: i64,
}

impl Kept {
    fn of(o: &Order) -> Option<Kept> {
        match o.what {
            What::Follow {
                leader,
                at: None,
                beside,
                band,
                ..
            } => Some(Kept {
                follower: o.body,
                leader,
                order: o.intent,
                actor: o.actor,
                beside: beside.is_some(),
                gap: band.0,
                bound: band.1,
            }),
            _ => None,
        }
    }
}

/// Whether any way on foot leads `follower` to its leader at `to`, on the floor it stands on, or to a point `gap` from
/// it (a larger body may not fit where its leader stands): the map's word ([`sim::walk::town::Town::may_walk_to`]).
fn leads(b: &Bodies, follower: Id, to: Vec3, gap: i64) -> bool {
    let round = [(0, 0), (gap, 0), (0, gap), (-gap, 0), (0, -gap)];
    let near = round.map(|(x, z)| Vec3::new(to.x + x, to.y, to.z + z));
    (b.runner.controller.body(follower))
        .is_some_and(|f| near.iter().any(|p| b.town.may_walk_to(f, *p)))
}

/// Whether the way of `follower` to its `leader`, at `to` on the floor it stands on, is free and straight: the ground
/// leads it there, and nobody else stands in it.
fn straight(b: &Bodies, follower: Id, leader: Id, to: Vec3) -> bool {
    let c = &b.runner.controller;
    c.body(follower).is_some_and(|f| {
        let from = f.pose.position;
        let in_way = |o: &sim::mover::Body| {
            o.id != follower
                && o.id != leader
                && node_of(o) == node_of(f)
                && sim::spots::to_segment(o.pose.position, from, to) < sim::orders::GAP_LEAST
        };
        !c.bodies().any(in_way) && b.town.walks_straight(f, to)
    })
}

/// How much farther apart than two bodies of today's size `follower` and `leader` stand at their nearest, µm: a
/// larger body's place beside its leader is that much farther from it, and so is every distance here that says
/// whether it is within its place's reach.
fn room(b: &Bodies, follower: Id, leader: Id) -> i64 {
    let size = |body| {
        b.runner
            .controller
            .build(body)
            .map_or(Size::Standard, |b| b.size)
    };
    // As the rest of the engine counts two bodies' room: a small body as a standard one.
    (size(follower).apart_mm(size(leader)) - 2 * Size::Standard.radius_mm()) * 1000
}

/// How far apart two points of one floor are on the plan, µm.
fn apart(a: Vec3, c: Vec3) -> i64 {
    (i128::from(a.x - c.x).pow(2) + i128::from(a.z - c.z).pow(2)).isqrt() as i64
}

/// Where `body` stands, when it stands on a floor: that floor's node and its point there.
fn standing(b: &Bodies, body: Id) -> Option<(Id, Vec3)> {
    let m = b.runner.controller.body(body)?;
    matches!(m.pose.support, Support::Surface { .. }).then(|| (node_of(m), m.pose.position))
}

/// Where a follower comes to `leader`, and whether that one is in a place: on a floor, where it stands; along a trail
/// (not `beside`, a hand held), in a place that stays where it is, where one stands by it, on that floor: of a slot of
/// several (a dance floor, a long bench), by the one it is in, which may be far from the first.
fn led_at(b: &Bodies, leader: Id, beside: bool) -> Option<(Id, Vec3, bool)> {
    if let Some((node, at)) = standing(b, leader) {
        return Some((node, at, false));
    }
    let c = &b.runner.controller;
    let held = matches!(c.body(leader)?.pose.support, Support::Slot);
    let place = b.slots.held_from(c, leader).filter(|_| held && !beside)?;
    if b.slots.moves(place.thing) {
        return None;
    }
    let (.., k) = b.slots.spot_of(leader)?;
    let by = place.walk_end_of(k, Stance::Stand).ok()?;
    Some((place.floor, by, true))
}

/// Whether paused `follower` has a move or a skill of its own: a walk that is not the world's `walk`, a sit, lie or
/// rise waiting for its reach, or a skill holding its legs while the world walks nothing for it (one holding only
/// its hands leaves the follow be).
fn own_act(b: &Bodies, follower: Id, walk: Option<Id>) -> bool {
    b.asking(follower)
        || b.moving(follower).is_some_and(|m| Some(m) != walk)
        || (walk.is_none_or(|w| b.moving(follower) != Some(w)) && legs_held(b, follower))
}

/// Whether a skill holds any of `body`'s locomotion resources.
fn legs_held(b: &Bodies, body: Id) -> bool {
    b.runner.controller.claims(body).is_some_and(|c| {
        c.family()
            .resources
            .iter()
            .any(|r| r.class == Class::Locomotion && c.holder(&r.name).is_some())
    })
}

impl Walks {
    /// A walk after its leader on their own floor got `follower` nowhere ([`Walks::nowhere`]). Whether that ends
    /// the follow: after [`WALKS_MOST`] such walks in a row it ends as its skill ends a place not kept. (A skill
    /// taken up again counts nothing until its leader moves, and each move brings a new walk, so nothing else would
    /// end it.)
    fn lost_place(
        &mut self,
        b: &mut Bodies,
        follower: Id,
        ended: Option<(i64, bool)>,
        now: Micros,
    ) -> bool {
        let lost = self.nowhere(follower, ended);
        if lost {
            crate::orders::end(b, follower, skills::close::LOST_PLACE, now);
        }
        lost
    }

    /// A walk after its leader on their own floor did not start (`ended` none), or ended out of its place's reach
    /// `ended.0` µm from its leader, which stood where the walk was sent (`ended.1`) or had walked on. It got the
    /// follower nowhere when it did not start, when its leader stood, or when it ended no nearer its leader than the
    /// walk before: counted in a row, and whether this one is [`WALKS_MOST`]. A walk that ended nearer a leader that
    /// walks on is catching it up: the count starts again.
    fn nowhere(&mut self, follower: Id, ended: Option<(i64, bool)>) -> bool {
        let (n, last) = self.lost.entry(follower).or_insert((0, i64::MAX));
        if let Some((gap, stood)) = ended {
            let closer = !stood && gap < *last;
            *last = gap;
            if closer {
                *n = 0;
                return false;
            }
        }
        *n += 1;
        if *n < WALKS_MOST {
            return false;
        }
        self.within(follower);
        true
    }

    /// #12134: `follower`, held along its leader's trail on their own floor, has no way to it, by `why`. Whether that
    /// ends the follow, by `why`: the [`WALKS_MOST`]th time in a row does.
    fn no_way(&mut self, b: &mut Bodies, follower: Id, why: &str, now: Micros) -> bool {
        let n = &mut self.lost.entry(follower).or_insert((0, i64::MAX)).0;
        *n += 1;
        if *n < WALKS_MOST {
            return false;
        }
        self.within(follower);
        crate::orders::end(b, follower, why, now);
        true
    }

    /// `follower` is within its place's reach: nothing is held against it.
    fn within(&mut self, follower: Id) {
        self.short.remove(&follower);
        self.lost.remove(&follower);
    }

    /// The bodies' moves that ended this tick: those that were the world's walks after a leader are kept to read.
    pub fn ended(&mut self, ends: &[(Id, Result<(), String>)]) {
        for (id, how) in ends {
            if self.going.values().any(|s| s.walk == *id) {
                self.ended.insert(*id, how.clone());
            }
        }
    }

    /// One tick: each walk under way read, each follow whose leader is on another node handed to a walk. `mint`
    /// gives each new walk its intent id. The orders' ends go to `b.orders.log`, written with the tick's follow
    /// orders.
    pub fn keep(&mut self, b: &mut Bodies, mut mint: impl FnMut() -> Option<Id>, now: Micros) {
        let mut done: Vec<Id> = Vec::new();
        // Followers beside their leaders whose walk ended on their leader's node, still far from it: walked again.
        let mut again: Vec<Id> = Vec::new();
        for (follower, going) in std::mem::take(&mut self.going) {
            let (walk, order, sent, sent_at) = (going.walk, going.order, going.node, going.at);
            let how = self.ended.remove(&walk);
            let kept = match b.orders.open(follower) {
                Some(o) if o.intent == order && b.orders.paused(follower) => match Kept::of(o) {
                    Some(k) => k,
                    None => continue,
                },
                // Ended while it walked (a cancel, its expiry, its leader gone): the walk stops where it is.
                _ => {
                    if b.moving(follower) == Some(walk) {
                        let _ = b.cancel(walk);
                    }
                    continue;
                }
            };
            // A move of its own took its legs (its walk replaced the world's, or a sit, lie or rise did): the follow is
            // over, and the Soul's own move goes on.
            if own_act(b, follower, Some(walk))
                || matches!(&how, Some(Err(why)) if why == "claim-taken")
            {
                if b.moving(follower) == Some(walk) {
                    let _ = b.cancel(walk);
                }
                crate::orders::end(b, follower, DISPLACED, now);
                continue;
            }
            let (leader, beside) = (kept.leader, kept.beside);
            let stood = standing(b, follower);
            let come = led_at(b, leader, beside);
            let (led, seated) = (come.map(|l| (l.0, l.1)), come.is_some_and(|l| l.2));
            let here = stood.map(|s| s.0);
            if b.moving(follower) == Some(walk) {
                // On its leader's floor before its walk is done: the leader came back onto the follower's floor, or
                // the follower, beside it, is near enough to take its place up again. The walk stops, and the follow
                // goes on from where it stands.
                let same = here.is_some() && here == led.map(|s| s.0);
                let back = same && here != Some(sent);
                let near = same
                    && stood.zip(led).is_some_and(|(f, l)| {
                        let gap = apart(f.1, l.1);
                        if beside {
                            gap <= back_in(b) + room(b, follower, leader)
                        } else if seated {
                            // Up to one who sits: no nearer than the gap it keeps.
                            gap <= kept.gap && straight(b, follower, leader, l.1)
                        } else {
                            // #12134: past what stood between them, or its leader has walked on to where it can
                            // follow straight.
                            going.same
                                && (gap <= kept.bound || apart(l.1, sent_at) > MOVED_ON)
                                && straight(b, follower, leader, l.1)
                        }
                    });
                if back || near {
                    // Read as an ended walk at the next tick, its legs free by then.
                    let _ = b.cancel(walk);
                }
                self.going.insert(follower, going);
                continue;
            }
            done.push(follower);
            if here.is_some() && here == led.map(|s| s.0) {
                self.tries.remove(&follower);
                // A follower beside its leader takes its place up again near it. Its walk went to where the leader
                // stood when it was sent; the leader walked on meanwhile and is out of the place's reach
                // (`skills::close::LET_GO`): walked after it again, to where it stands now, as often as it walks on.
                // A leader that has not moved is as near as a walk brings it. One along a trail takes the trail up again
                // where its leader is within its bound, or can be followed straight (#12134).
                let reach = if beside {
                    skills::close::LET_GO + room(b, follower, leader)
                } else {
                    kept.bound
                };
                let out = stood
                    .zip(led)
                    .map(|(f, l)| (l.1, apart(f.1, l.1)))
                    .filter(|(l, gap)| {
                        *gap > reach && (beside || seated || !straight(b, follower, leader, *l))
                    });
                if let Some((l, gap)) = out {
                    let stands = apart(l, sent_at) <= MOVED_ON;
                    // #12134: refused, ended by a reason, or as near as it can come to a leader the ground does not
                    // lead it to: no way. Kept off by others alone, it waits.
                    let refused = match how {
                        _ if beside => None,
                        Some(Err(why)) => Some(why),
                        _ if !leads(b, follower, l, kept.gap) => {
                            Some(sim::orders::NO_WAY.to_owned())
                        }
                        _ => None,
                    };
                    let over = match &refused {
                        _ if beside => self.lost_place(b, follower, Some((gap, stands)), now),
                        Some(why) => self.no_way(b, follower, why, now),
                        None => {
                            self.lost.remove(&follower);
                            false
                        }
                    };
                    if over {
                        // Three walks in a row got it nowhere: the follow is over.
                    } else if !stands && refused.is_none() {
                        again.push(follower);
                    } else {
                        // As near as a walk brings it, and still out of its place's reach. (One refused tries again.)
                        if refused.is_none() {
                            self.short.insert(follower, l);
                        }
                        if crate::orders::unpause(b, follower).is_err() {
                            crate::orders::end(b, follower, DISPLACED, now);
                        }
                    }
                } else if crate::orders::unpause(b, follower).is_err() {
                    crate::orders::end(b, follower, DISPLACED, now);
                }
            } else if let Some(Err(why)) = how {
                self.tries.remove(&follower);
                crate::orders::end(b, follower, &why, now);
            } else if here == Some(sent) {
                // Arrived where it was sent, and the leader has gone on to another node: walked after again below.
                self.tries.remove(&follower);
            } else {
                // Ended short of its node with no reason of its own: walked again below, a bounded number of times
                // in a row.
                let t = self.tries.entry(follower).or_insert((0, order));
                *t = if t.1 == order {
                    (t.0 + 1, order)
                } else {
                    (1, order)
                };
                if t.0 >= WALKS_MOST {
                    self.tries.remove(&follower);
                    crate::orders::end(b, follower, sim::orders::NO_WAY, now);
                }
            }
        }
        self.tries
            .retain(|f, (_, o)| b.orders.open(*f).is_some_and(|x| x.intent == *o));
        let open: Vec<Kept> = (b.orders.opened())
            .filter_map(Kept::of)
            .filter(|k| !self.going.contains_key(&k.follower))
            .collect();
        self.short
            .retain(|f, _| open.iter().any(|k| k.follower == *f) || self.going.contains_key(f));
        self.lost
            .retain(|f, _| open.iter().any(|k| k.follower == *f) || self.going.contains_key(f));
        self.whose
            .retain(|f, _| open.iter().any(|k| k.follower == *f) || self.going.contains_key(f));
        for k in open {
            let (follower, leader, order, beside) = (k.follower, k.leader, k.order, k.beside);
            // A follow sent in place of another has its whole try, whatever the one before it met (#12134).
            if self.whose.insert(follower, order) != Some(order) {
                self.within(follower);
            }
            let paused = b.orders.paused(follower);
            // Paused with no walk of the world's: any move or skill of its own ends the follow.
            if paused && !done.contains(&follower) && own_act(b, follower, None) {
                crate::orders::end(b, follower, DISPLACED, now);
                continue;
            }
            let (Some(here), Some((node, point, seated))) =
                (standing(b, follower), led_at(b, leader, beside))
            else {
                // A follower on no floor, a leader in a place that moves or carried across a link: the trail waits
                // for it standing.
                if paused && crate::orders::unpause(b, follower).is_err() {
                    crate::orders::end(b, follower, DISPLACED, now);
                }
                continue;
            };
            // A follower beside its leader, on its leader's floor and out of its place's reach
            // (`skills::close::LET_GO`): its leader went where it cannot follow by walking straight (through a door
            // of one floor, round a wall). It is walked after it by the town's route, as onto another floor, before
            // its skill lets go. Not when its last such walk left it this far from a leader that has not moved since.
            // One along a trail when it is held (#12134), or its leader is in a place, where no trail leads.
            let gap = apart(here.1, point);
            let reach = if beside {
                skills::close::LET_GO + room(b, follower, leader)
            } else {
                k.bound
            };
            if here.0 == node && gap <= reach {
                self.within(follower);
            }
            let out = (beside || seated || b.orders.held(follower))
                && here.0 == node
                && gap > reach
                && self
                    .short
                    .get(&follower)
                    .is_none_or(|at| apart(*at, point) > MOVED_ON);
            if out && !beside && !leads(b, follower, point, k.gap) {
                self.no_way(b, follower, sim::orders::NO_WAY, now);
                continue;
            }
            if here.0 == node && !again.contains(&follower) && !out {
                // Paused, and its leader came back onto its node: the trail again.
                self.tries.remove(&follower);
                if paused && crate::orders::unpause(b, follower).is_err() {
                    crate::orders::end(b, follower, DISPLACED, now);
                }
                continue;
            }
            if b.moving(follower).is_some() || b.asking(follower) {
                continue;
            }
            let Some(walk) = mint() else { continue };
            if !paused && !crate::orders::pause(b, follower) {
                continue;
            }
            let started = b.start_own(vec![(
                walk,
                Asked {
                    body: follower,
                    actor: k.actor,
                    ask: Ask::Walk {
                        node,
                        point: Some(point),
                        // After a leader on its own floor: faster than it walks.
                        gait: (here.0 == node).then_some(AFTER),
                    },
                    fallbacks: Vec::new(),
                },
            )]);
            match started.into_iter().find(|(id, _)| *id == walk) {
                Some((_, Ok(()))) => {
                    let same = here.0 == node;
                    self.going.insert(
                        follower,
                        Sent {
                            walk,
                            order,
                            node,
                            at: point,
                            same,
                        },
                    );
                    self.short.remove(&follower);
                }
                // A walk after a leader on the follower's own floor that does not start: the follower takes its place
                // up again from where it stands, as with no walk. Only a walk onto another floor ends the follow.
                r @ (Some((_, Err(_))) | None) if here.0 == node => {
                    // Not asked again while its leader stands where it does.
                    self.short.insert(follower, point);
                    let why = r.and_then(|(_, r)| r.err());
                    let over = if beside {
                        self.lost_place(b, follower, None, now)
                    } else {
                        self.no_way(
                            b,
                            follower,
                            why.map_or(sim::orders::NO_WAY, |r| r.name),
                            now,
                        )
                    };
                    if !over && crate::orders::unpause(b, follower).is_err() {
                        crate::orders::end(b, follower, DISPLACED, now);
                    }
                }
                Some((_, Err(r))) => crate::orders::end(b, follower, r.name, now),
                None => crate::orders::end(b, follower, sim::orders::NO_WAY, now),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use replica::ids::Scope;

    /// #9121: walks after a leader on one floor that get the follower nowhere are counted in a row, by follower, and
    /// the third ends the follow: one that did not start, one that ended out of reach of a leader that stood, one
    /// that ended no nearer a leader that walked on than the walk before. A walk that ended nearer a walking leader
    /// is catching it up and starts the count again, however many there are; so does one back within reach.
    /// (No test has a floor with no way to the leader; this count is what ends a hold through a wall.)
    #[test]
    fn the_third_walk_in_a_row_that_gets_a_follower_nowhere_is_the_last() {
        const M: i64 = 1_000_000;
        let id = |n| Id::new(Scope([0x21; 16]), n).unwrap();
        let mut w = Walks::default();
        // A chase that closes: 12 m, 7 m, 4 m, 2.2 m behind a leader that walks on. Never counted.
        for gap in [12 * M, 7 * M, 4 * M, 2_200_000] {
            assert!(!w.nowhere(id(1), Some((gap, false))), "closing at {gap}");
        }
        assert_eq!(w.lost[&id(1)].0, 0);
        // Behind a wall, the leader walking about: no nearer each time.
        assert!(
            !w.nowhere(id(1), Some((3 * M, false))),
            "farther: the first"
        );
        assert!(
            !w.nowhere(id(1), Some((3 * M, false))),
            "no nearer: the second"
        );
        assert!(!w.nowhere(id(2), None), "another follower's first");
        w.within(id(1));
        // The leader stands, or the walk does not start.
        assert!(!w.nowhere(id(1), Some((2 * M, true))), "the first again");
        assert!(!w.nowhere(id(1), None));
        assert!(
            w.nowhere(id(1), Some((1_900_000, true))),
            "the third in a row"
        );
        assert!(
            !w.lost.contains_key(&id(1)),
            "nothing kept of an ended follow"
        );
        assert_eq!(w.lost[&id(2)].0, 1);
    }
}
