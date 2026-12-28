//! Where one who holds a standing part could stand while it holds it, and what keeps it from each place (#11474).
//!
//! The world gives a holder one stance beside its part ([`super::holding_stance`]). In a joined build it can be
//! in the way of the build itself: beside the end the next part comes past, or in the opening of the very part it
//! holds, which came to rest round it. [`Engine::holder_stands`] lists the others: beyond the end of the part and along
//! both its faces, as far as its hands reach, each with the way there or with what keeps the holder from it.
//!
//! [`Engine::holders_give_way`] chooses: a holder whom a crew of its build is refused for goes to the nearest stand
//! that no open place was refused for, else to the one the fewest were. It never goes back to a stand for the place it
//! left it for, as long as that place is open and somebody is at work on it. From the first such refusal on, and for as
//! long as it holds that part, only this moves it: it stays where it went, or where it was if it had nowhere to go. The
//! world's own stance leaves it alone ([`Engine::stance_walks`]).
//!
//! - Both hands stay on the part all the way: every step is judged as the world's own stance is ([`Holder::way`]).
//! - Where the part's entry says where its holders stand (#9091), that is the only place listed.
//! - Who holds for a take-apart is left to the world's own look at them (#9142, [`Engine::holders_due`]).
use super::holding_stance::{Holder, Kept, Stance, part_pose, standing_near};
use super::steps::{BuildWait, member_parent};
use super::{ByRevision, Engine, carry_room, fixed_seated, goal_of, holds_on, stands};
use replica::ids::Id;
use replica::pose::Vec3;
use replica::time::Micros;
use replica::tree::Tree;
use sim::activity::carry::{GRIP_REACH, grips};
use sim::controller::{Controller, Track};
use sim::walk::town::Town;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// How far apart the places along a face are, µm.
const ALONG: i64 = 200_000;
/// How much nearer than a grip's whole reach the last place along a face is, µm.
const SPARE: i64 = 20_000;
/// A holder nearer than this to a place stands there, µm.
const THERE: i64 = 30_000;

/// How long a crew is given to go on, once a holder has come to a stand, before it is asked to another, µs.
const GIVEN: Micros = 3_000_000;

/// What a crew is at work on: a plan, and which of its slots; or the part in its hands that it only sets down again,
/// and [`SET_DOWN`].
type Place = (Id, u64);

/// No slot of a plan: the part is to come down where it is.
const SET_DOWN: u64 = u64::MAX;

/// What a holder's stands were found to be in the way of. In memory only: after a restart it is found again.
pub(in crate::engine) struct Tried {
    /// What it holds for, and the part.
    hold: (Id, Id),
    /// The open places a crew was refused for while it stood there, by the stand's number in the list.
    bars: BTreeMap<usize, BTreeSet<Place>>,
    /// The places that none of its stands is left for. Once nobody is at work on one, all may be tried for it again.
    spent: BTreeSet<Place>,
    /// The stand it was sent to last.
    to: Option<usize>,
    /// When it came to stand where it stands.
    since: Micros,
}

impl Tried {
    /// How bad stand `k` is for `place`: whether it was in its way, and in the way of how many.
    fn cost(&self, k: usize, place: Place) -> (bool, usize) {
        let bars = self.bars.get(&k);
        (
            bars.is_some_and(|b| b.contains(&place)),
            bars.map_or(0, BTreeSet::len),
        )
    }

    /// Keeps only what is said of places still `open`, and of the spent ones only those still `worked` on.
    fn forget(&mut self, open: impl Fn(Place) -> bool, worked: &BTreeSet<Place>) {
        let again: Vec<Place> = self.spent.difference(worked).copied().collect();
        self.spent.retain(|p| worked.contains(p));
        self.bars.retain(|_, places| {
            places.retain(|p| open(*p) && !again.contains(p));
            !places.is_empty()
        });
    }
}

/// The best of `stands`, each a number, how long the way to it is and what it was in the way of ([`Tried::cost`]): one
/// that `place` was not refused for, in the way of the fewest, the nearest. None when `place` was refused for all.
fn best(stands: impl Iterator<Item = (usize, i64, (bool, usize))>) -> Option<usize> {
    stands
        .filter(|(.., (barred, _))| !barred)
        .min_by_key(|&(k, long, (_, bars))| (bars, long, k))
        .map(|(k, ..)| k)
}

/// One place a holder could stand, on the ground of its part, µm; and its way there, or what keeps it from it. None: it
/// stands there.
type Stand = (Vec3, Option<Result<Way, Kept>>);

/// A way to a stand, judged as the bodies stood when it was asked.
pub(in crate::engine) struct Way {
    track: Track,
    stance: Stance,
    /// How long it is, µm.
    long: i64,
}

/// The places along the part to stand at, in its own frame: `end`, beyond its end, and the hands' own `contact`, then
/// further in as far as a hand reaches from a face `off` µm away. All lie on the contact's side of the end.
fn along(contact: i64, end: i64, off: i64) -> Vec<i64> {
    let reach = i128::from(GRIP_REACH - SPARE);
    let span = (reach.pow(2) - i128::from(off).pow(2)).max(0).isqrt() as i64;
    let inward = (contact - end).signum();
    let mut at = vec![end, contact];
    at.extend(
        (1..)
            .map(|k| k * ALONG)
            .take_while(|d| *d < span)
            .chain([span])
            .filter(|d| *d > 0)
            .map(|d| contact + inward * d),
    );
    at
}

/// The places to stand at beside a part whose `middle` and `half` across are given, in its own frame, for a hand at
/// `hand`: `end`, beyond its end, then along the one face and the other, `off` µm from each. As many on both faces, also
/// where the hand isn't midway between them: none lies further in than it reaches from the farther face.
fn beside(hand: Vec3, end: Vec3, (middle, half): (i64, i64), off: i64) -> Vec<Vec3> {
    let faces = [1, -1].map(|out| middle + out * (half + off));
    let far = faces.map(|z| (z - hand.z).abs());
    let row = along(hand.x, end.x, far[0].max(far[1]));
    let mut places = vec![end];
    for z in faces {
        places.extend(row.iter().map(|x| Vec3::new(*x, 0, z)));
    }
    places
}

/// Which places of the list a holder goes between in one straight step: neighbours along a face, round the end, and
/// from face to face at one place in from the end, where the part may stand open. `n` places a face; the end is 0, then
/// the one face, then the other.
fn next_to(k: usize, n: usize) -> Vec<usize> {
    if k == 0 {
        return vec![1, 1 + n];
    }
    let (face, i) = ((k - 1) / n, (k - 1) % n);
    let on = |face: usize, i: usize| 1 + face * n + i;
    let mut to = Vec::new();
    if i > 0 {
        to.push(on(face, i - 1));
    } else {
        to.push(0);
    }
    if i + 1 < n {
        to.push(on(face, i + 1));
    }
    if i > 1 {
        to.push(on(1 - face, i));
    }
    to
}

impl Engine {
    /// The places `body`, who holds a standing part for `activity`, could stand while it does, in a fixed order: beyond
    /// the part's end, then along the one face from the end inwards, then along the other. Empty when it holds none, or
    /// its hands don't reach the part.
    pub(super) fn holder_stands(
        &self,
        tree: &Tree,
        c: &Controller,
        town: &Town,
        (activity, body): (Id, Id),
        now: Micros,
    ) -> Vec<Stand> {
        self.stands_listed(tree, c, town, (activity, body), now)
            .unwrap_or_default()
    }

    fn stands_listed(
        &self,
        tree: &Tree,
        c: &Controller,
        town: &Town,
        (activity, body): (Id, Id),
        now: Micros,
    ) -> Option<Vec<Stand>> {
        let held = holds_on(tree, activity).filter(|h| h.phase == grips::HELD)?;
        let grip = held.of(body)?.clone();
        let build = c.build(body)?;
        let (ground, feet) = stands(c, body).ok()?;
        let x = part_pose(tree, held.load, ground)?;
        let [Ok(a), Ok(b)] = grip.hands.map(|p| x.point(p)) else {
            return None;
        };
        let high = |p: &Vec3| p.y - feet.y > sim::slots::standing_reach(build);
        if [a, b].iter().any(high) {
            return None;
        }
        let part = tree.node(tree.handle(held.load)?)?;
        let load = self.loads.for_kind(part.kind().as_str())?;
        let contact = grip.hands[0].x;
        let (places, faced) = match self.hold_said(tree, held.load, ground).ok()? {
            Some((said, side)) => {
                let said = said[usize::from(contact >= 0)];
                let side = if side == 0 { said.z } else { side };
                let (at, faced) = grips::stance_said(&grip, build.size, said, side)?;
                (vec![at], faced)
            }
            None => {
                let (end, faced) = grips::stance_for(&grip, build.size)?;
                let off = (contact - end.x).abs().max(build.size.radius_mm() * 1000);
                let across = (load.middle.z, load.half.z);
                (beside(grip.hands[0], end, across, off), faced)
            }
        };
        let flat = |p: Vec3| x.point(p).ok().map(|p| Vec3::new(p.x, feet.y, p.z));
        let places: Vec<Vec3> = places.into_iter().map(flat).collect::<Option<_>>()?;
        let face = flat(faced)?;
        let (walls, _) = fixed_seated(tree, &self.loads, ground).ok()?;
        let places_at = carry_room::places_at(tree, c, Some(&*self.slot_points()), now);
        let holder = Holder {
            tree,
            c,
            town,
            walls: &walls,
            places_at: &places_at,
            others: standing_near(tree, ground, c, body, &places_at),
            dt: self.controller_tick?,
            now,
            body,
            build,
            ground,
            feet,
            hands: [a, b],
        };
        let here = |p: Vec3| sim::spots::flat(p, feet) < THERE;
        let mut found: Vec<Option<Result<Way, Kept>>> = places.iter().map(|_| None).collect();
        let mut from = VecDeque::new();
        let mut asks = |k: usize, line: Vec<Vec3>, from: &mut VecDeque<(usize, Vec<Vec3>)>| {
            if here(places[k]) || matches!(found[k], Some(Ok(_))) {
                return;
            }
            match holder.way(line.clone()) {
                Ok((track, trace)) => {
                    let legs = std::iter::once(&feet).chain(&line).zip(&line);
                    let long = legs.map(|(a, b)| sim::spots::flat(*a, *b)).sum();
                    let stance = Stance::of(
                        &holder,
                        (activity, held.load, grip.clone()),
                        (x, face),
                        trace,
                    );
                    found[k] = Some(Ok(Way {
                        track,
                        stance,
                        long,
                    }));
                    from.push_back((k, line));
                }
                // What kept it from the place itself, the straight way, is what is said of it.
                Err(why) => {
                    found[k].get_or_insert(Err(why));
                }
            }
        };
        for (k, place) in places.iter().enumerate() {
            asks(k, vec![*place], &mut from);
        }
        let n = (places.len() - 1) / 2;
        while let Some((k, line)) = from.pop_front() {
            for to in next_to(k, n).into_iter().filter(|to| *to < places.len()) {
                let mut line = line.clone();
                line.push(places[to]);
                asks(to, line, &mut from);
            }
        }
        Some(places.into_iter().zip(found).collect())
    }

    /// Every holder of a standing part that its own build says is in its way: it, what it holds for and what, and the
    /// build.
    fn holders_named(&self, tree: &Tree) -> Vec<(Id, (Id, Id), Id)> {
        let named = self.build_waits.iter().filter_map(|(build, wait)| {
            let BuildWait::Refused(_, Some(sim::activity::Tested::Body(who))) = wait else {
                return None;
            };
            let activity = self.activities.holder(*who)?;
            if self.of_take_apart(tree, activity) {
                return None;
            }
            let held = holds_on(tree, activity)
                .filter(|h| h.phase == grips::HELD && h.of(*who).is_some())?;
            (member_parent(tree, activity) == Some(*build)).then_some(())?;
            Some((*who, (activity, held.load), *build))
        });
        named.collect()
    }

    /// What each build's crew is at work on: the open place its part goes to, else the part it has yet to set down.
    fn places_worked(&self, tree: &Tree) -> BTreeMap<Id, Place> {
        let crews = self.activities.ids().into_iter().filter_map(|crew| {
            let slot = sim::activity::carry::SLOT;
            let in_hand = || Some((crate::assembly::in_slot(tree, crew, slot)?, SET_DOWN));
            let place = goal_of(tree, crew).filter(|p| is_open(tree, *p));
            Some((member_parent(tree, crew)?, place.or_else(in_hand)?))
        });
        let (down, places): (Vec<_>, Vec<_>) = crews.partition(|(_, p)| p.1 == SET_DOWN);
        down.into_iter().chain(places).collect()
    }

    /// Each holder whom a crew of its build is refused for goes to another stand, its hands on the part ([`best`]). One
    /// that has none left stays, and what is said of the refusal names it.
    pub(super) fn holders_give_way(
        &mut self,
        tree: &Tree,
        c: &mut Controller,
        town: &Town,
        now: Micros,
    ) {
        let named = self.holders_named(tree);
        if named.is_empty() && self.stands_tried.is_empty() {
            return;
        }
        let worked = self.places_worked(tree);
        let mut all = std::mem::take(&mut self.stands_tried);
        let at_work: BTreeSet<Place> = worked.values().copied().collect();
        let open = |p: Place| at_work.contains(&p) || p.1 != SET_DOWN && is_open(tree, p);
        all.retain(|body, t| {
            t.forget(open, &at_work);
            // Kept for as long as it holds the part: sent back once the place is filled, it would walk into the way of
            // the crew that comes with the next one.
            let (activity, part) = t.hold;
            holds_on(tree, activity)
                .is_some_and(|h| h.phase == grips::HELD && h.load == part && h.of(*body).is_some())
        });
        for (body, t) in &mut all {
            if self.on_its_way(c, *body) {
                t.since = now;
            }
        }
        for (body, hold, build) in named {
            let Some(&place) = worked.get(&build) else {
                continue;
            };
            // #11617: the crew comes round it, so it stays.
            let mut rounds = self.put_rounds.values();
            if rounds.any(|((who, ..), by)| *who == body && by.is_some()) {
                continue;
            }
            let t = all.entry(body).or_insert_with(|| Tried {
                hold,
                bars: BTreeMap::new(),
                spent: BTreeSet::new(),
                to: None,
                since: now - GIVEN,
            });
            if self.on_its_way(c, body) || now - t.since < GIVEN || t.spent.contains(&place) {
                continue;
            }
            let mut list = self.holder_stands(tree, c, town, (hold.0, body), now);
            // Where it stands was in the way; one it was sent to and didn't come to is not tried again for this either.
            let here = list.iter().position(|(_, way)| way.is_none());
            for k in here.into_iter().chain(t.to.take()) {
                t.bars.entry(k).or_default().insert(place);
            }
            let free = list
                .iter()
                .enumerate()
                .filter_map(|(k, (_, way))| match way {
                    Some(Ok(way)) => Some((k, way.long, t.cost(k, place))),
                    _ => None,
                });
            let Some(k) = best(free) else {
                t.spent.insert(place);
                continue;
            };
            t.since = now;
            t.to = Some(k);
            if let Some(Ok(way)) = list.swap_remove(k).1 {
                self.takes_stand(c, (hold.0, body), way);
            }
        }
        self.stands_tried = all;
    }

    /// Whether holder `body` is on its way to a stand.
    fn on_its_way(&self, c: &Controller, body: Id) -> bool {
        c.carried(body) || self.stance_face.contains_key(&body)
    }

    /// Holder `body` of `activity` goes the `way` to its stand, its hands on the part.
    pub(super) fn takes_stand(&mut self, c: &mut Controller, (activity, body): (Id, Id), way: Way) {
        if !c.carried(body)
            && c.carry_for_activity(body, activity, way.track).is_ok()
            && let Some(generation) = c.activity_track_generation(body, activity)
        {
            self.stance_face.insert(body, way.stance.taken(generation));
        }
    }
}

/// Whether nothing is in `place` yet.
fn is_open(tree: &Tree, (plan, slot): Place) -> bool {
    tree.handle(plan).is_some() && crate::assembly::in_slot(tree, plan, slot).is_none()
}

#[cfg(test)]
mod tests {
    use super::super::turning::support_tests::BOARD;
    use super::*;

    fn place(slot: u64) -> Place {
        (Id::new(replica::ids::Scope([7; 16]), 1).unwrap(), slot)
    }

    fn tried(bars: &[(usize, &[u64])]) -> Tried {
        Tried {
            hold: (place(0).0, place(0).0),
            bars: (bars.iter())
                .map(|(k, slots)| (*k, slots.iter().map(|s| place(*s)).collect()))
                .collect(),
            spent: BTreeSet::new(),
            to: None,
            since: 0,
        }
    }

    /// One who holds a plain board, no part of any plan, by its + x end: where it could stand, with `stranger` about.
    fn of_a_board(stranger: Vec3) -> (Engine, Tree, Controller, Town, (Id, Id)) {
        use super::super::turning::support_tests::{fixture, town};
        use replica::effects::{Actor, Cause};
        let (mut e, mut tree, c, act) = fixture(Some(stranger), 400_000);
        let activity = act.target.unwrap();
        let town = town(&e, &tree, &act);
        let ground = c.body(act.body).unwrap().pose.frame.node;
        let mut carry = e.carries.remove(&activity).unwrap();
        e.loads.insert(BOARD.into(), carry.load);
        e.controller_tick = Some(50_000);
        let transfer = Id::new(replica::ids::Scope([19; 16]), 1).unwrap();
        carry
            .set_down_here(&mut tree, 5_000_000, ground, None, transfer)
            .unwrap();
        let mut h = holds_on(&tree, activity).unwrap();
        h.phase = grips::HELD.into();
        e.activities.next = tree.next();
        let by = (5_000_000, Actor::World, Cause::World);
        e.activities
            .carry_grips(&mut tree, activity, &h, by)
            .unwrap();
        (e, tree, c, town, (activity, act.body))
    }

    /// The list on something that is neither a rack nor a shade: past the end and on both faces, nowhere that a hand
    /// would have to let go, and who stands in one of the places is named for it alone.
    #[test]
    fn i11474_a_board_can_be_held_from_its_end_and_from_both_its_faces() {
        let (mut e, tree, mut c, town, who) = of_a_board(Vec3::new(8_000_000, 0, 0));
        let hand = Vec3::new(1_100_000, 0, 0);
        let list = e.holder_stands(&tree, &c, &town, who, 6_000_000);
        for side in [-1, 1] {
            let n = list.iter().filter(|s| s.0.z.signum() == side).count();
            assert!(n >= 3, "{n} on this face: {side}");
        }
        for s in &list {
            assert!(sim::spots::flat(s.0, hand) <= GRIP_REACH, "{:?}", s.0);
            assert!(!matches!(s.1, Some(Err(_))), "{:?}", s.0);
        }
        let taken = list
            .iter()
            .map(|s| s.0)
            .find(|at| at.z > 0 && at.x < hand.x);
        let taken = taken.unwrap();
        let (e2, tree2, c2, town2, who2) = of_a_board(taken);
        let third = c2.ids().find(|b| {
            let at = c2.body(*b).unwrap().pose.position;
            (at.x, at.z) == (taken.x, taken.z)
        });
        let list2 = e2.holder_stands(&tree2, &c2, &town2, who2, 6_000_000);
        for s in &list2 {
            match &s.1 {
                Some(Err(why)) => assert_eq!(*why, Kept::Body(third.unwrap()), "{:?}", s.0),
                _ => assert!(s.0.z <= 0 || sim::spots::flat(s.0, taken) > 500_000),
            }
        }
        assert!(
            list2
                .iter()
                .any(|s| s.0 == taken && matches!(s.1, Some(Err(_))))
        );
        assert!(
            list2
                .iter()
                .any(|s| s.0.z < 0 && matches!(s.1, Some(Ok(_))))
        );
        // It goes to one of them with its hold on the board as it was.
        let before = holds_on(&tree, who.0).unwrap();
        let (at, way) = list
            .into_iter()
            .filter_map(|s| Some((s.0, s.1?.ok()?)))
            .find(|(at, _)| at.z < 0)
            .unwrap();
        e.takes_stand(&mut c, who, way);
        assert!(e.stance_face.contains_key(&who.1));
        let end = *c.track_line(who.1).unwrap().last().unwrap();
        assert_eq!((end.x, end.z), (at.x, at.z));
        assert_eq!(holds_on(&tree, who.0).unwrap(), before);
    }

    /// A part of a creator's own, held off the middle of it: one face is nearer to the hands than the other. The list has
    /// as many places on both, nothing outside it is asked for, and no place is beyond a hand's reach that has a way.
    #[test]
    fn i11474_a_part_held_off_its_middle_has_as_many_stands_on_both_faces() {
        for off in [-250_000, -100_000, -60_000, 60_000, 100_000, 250_000] {
            let (mut e, tree, c, town, who) = of_a_board(Vec3::new(8_000_000, 0, 0));
            let mut load = *e.loads.for_kind(BOARD).unwrap();
            load.middle.z += off;
            e.loads.insert(BOARD.into(), load);
            let list = e.holder_stands(&tree, &c, &town, who, 6_000_000);
            let (end, faces) = list.split_first().unwrap();
            let (one, other) = faces.split_at(faces.len() / 2);
            assert_eq!(one.len(), other.len(), "{off}");
            assert!(one.len() >= 2 && end.0.x > 1_100_000, "{off}");
            for (a, b) in one.iter().zip(other) {
                assert!(a.0.x == b.0.x && a.0.z > off && b.0.z < off, "{off}");
            }
            let hand = Vec3::new(1_100_000, 0, 0);
            let mut free = list.iter().filter(|s| !matches!(s.1, Some(Err(_))));
            assert!(free.all(|s| sim::spots::flat(s.0, hand) <= GRIP_REACH));
        }
    }

    /// One who was moved for a place stays where it went once that place is filled: the world's usual stance would take
    /// it back into the way of the crew that comes with the next part. Who was never moved does take that stance, and
    /// who was moved for another part it held.
    #[test]
    fn i11474_who_was_moved_stays_there_for_as_long_as_it_holds_the_part() {
        let after = |moved_for: Option<fn(Id, Id) -> Id>| {
            let (mut e, tree, mut c, town, who) = of_a_board(Vec3::new(8_000_000, 0, 0));
            if let Some(part) = moved_for {
                let held = holds_on(&tree, who.0).unwrap().load;
                let t = Tried {
                    hold: (who.0, part(held, who.1)),
                    ..tried(&[(0, &[9])])
                };
                e.stands_tried.insert(who.1, t);
            }
            // Long after it was moved, and place 9 is open no more.
            e.holders_give_way(&tree, &mut c, &town, 60_000_000);
            e.stances.insert(who.0);
            e.stance_walks(&tree, &mut c, &town, 60_000_000);
            c.carried(who.1)
        };
        assert!(after(None), "never moved");
        assert!(!after(Some(|held, _| held)), "moved for the part it holds");
        assert!(after(Some(|_, other| other)), "moved for another");
    }

    /// Two stands, each in the way of another open place: the holder doesn't go to and fro between them. It takes the
    /// nearest that nothing was refused for, though it is further, and when all were, the one the fewest were.
    #[test]
    fn i11474_a_holder_does_not_go_back_to_a_stand_for_the_place_it_left_it_for() {
        let of = |t: &Tried, slot, stands: &[(usize, i64)]| {
            best(
                stands
                    .iter()
                    .map(|&(k, long)| (k, long, t.cost(k, place(slot)))),
            )
        };
        let t = tried(&[(0, &[21]), (1, &[9])]);
        assert_eq!(of(&t, 21, &[(0, 1), (1, 2), (2, 9), (3, 8)]), Some(3));
        assert_eq!(of(&t, 21, &[(0, 1), (1, 2)]), Some(1));
        let t = tried(&[(0, &[21]), (1, &[9, 12]), (2, &[9])]);
        assert_eq!(of(&t, 21, &[(0, 1), (1, 2), (2, 3)]), Some(2));
        let t = tried(&[(0, &[21]), (1, &[9, 21])]);
        assert_eq!(of(&t, 21, &[(0, 1), (1, 2)]), None);
    }

    /// A stand is only kept clear of for places that are open. One that no stand was left for is tried again from the
    /// start once nobody is at work on it.
    #[test]
    fn i11474_what_a_stand_was_in_the_way_of_is_forgotten_once_the_place_is_filled() {
        let mut t = tried(&[(0, &[21]), (1, &[9, 21])]);
        t.forget(|p| p != place(9), &BTreeSet::new());
        assert_eq!(t.bars, tried(&[(0, &[21]), (1, &[21])]).bars);
        t.spent.insert(place(21));
        t.forget(|_| true, &BTreeSet::from([place(21)]));
        assert_eq!(t.bars.len(), 2, "still at work on it");
        t.forget(|_| true, &BTreeSet::new());
        assert!(t.bars.is_empty() && t.spent.is_empty());
    }

    /// The hands 900 mm along a part whose holder stands 350 mm beyond them: from the face 400 mm off, a place short of
    /// the upright at 800 mm is listed, and none lies beyond a grip's reach.
    #[test]
    fn i11474_the_places_along_a_face_go_in_as_far_as_a_hand_reaches() {
        for sign in [1, -1] {
            let (contact, end) = (sign * 900_000, sign * 1_250_000);
            let row = along(contact, end, 400_000);
            assert_eq!(row[..4], [1_250, 900, 700, 500].map(|x| sign * x * 1000));
            assert_eq!(row.len(), 5);
            for x in &row {
                let d = (i128::from(x - contact).pow(2) + 400_000_i128.pow(2)).isqrt();
                assert!(d <= GRIP_REACH.into(), "{x}");
            }
            assert!(sign * row[4] < 460_000, "{row:?}");
        }
    }

    /// Each place leads back to every place that leads to it, and the end leads to the first of both faces only.
    #[test]
    fn i11474_the_list_is_gone_through_both_ways() {
        let n = 5;
        assert_eq!(next_to(0, n), [1, 6]);
        for k in 0..=2 * n {
            for to in next_to(k, n) {
                assert!(to <= 2 * n && next_to(to, n).contains(&k), "{k} {to}");
            }
        }
        // At the hands and beyond them the part itself is between the faces.
        assert!(!next_to(1, n).contains(&6) && !next_to(2, n).contains(&7));
        assert!(next_to(3, n).contains(&8));
    }
}
