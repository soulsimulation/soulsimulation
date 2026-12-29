//! #9142: where the world sets a build's load down so that the build can take it up again.
//!
//! A build goes on by itself with a load the world has set down: after a restart, as somebody left, as a way ended. On
//! its way a load may have come where its carriers cannot follow. One handed up goes in towards the build while those
//! below stand still: straight down from there it lies with an end too near the build for anybody to stand at, or, once
//! it is over the build, up on it, where nobody on the ground reaches it. No ground ever leads to those places. So the
//! place comes first where both who take it up by its ends have room and that is no higher than they carry it, straight
//! down or beside, as far as brings it out from over anything, past where the last to hold it would reach if it must: they
//! let go of it as it sets off ([`Engine::out_of_hands`]). Where there is none, the load goes down as any other does
//! ([`Engine::place_beside`]).
use super::*;
use sim::spots::to_segment;
use sim::walk::town::Passage;

/// Why a load is set down beside where it would come straight down, with nobody in its way there and enough to rest on.
pub(super) const NO_ROOM_TO_TAKE: &str = "carry.no-room-to-take";

/// The room one who stands keeps from a box, µm: the walkers' ground is cut so far round it.
const ROOM: i64 = (sim::ground::HUMAN_RADIUS + sim::ground::CUT_ROOM + 1) * 1000;

/// Whether a load let down for `why` goes where it can be taken up again past the reach of those who still hold it: after
/// a restart, or as one who held it is gone.
pub(super) fn leaves_hands(why: &str) -> bool {
    matches!(why, RESTARTED | "souls:partner-left")
}

/// How a load can be taken up again, seen from straight under where it is held.
pub(super) struct TakenUp {
    /// Where the two stand who take it up by its ends, each a whole answer ([`steps::takers`]).
    two: Vec<[[i64; 2]; 2]>,
    /// Their floor, and how far over it the load may lie: it is lifted to be carried, never lowered.
    pub(super) floor: i64,
    high: i64,
    /// How far beside it is worth looking: from over a thing until the whole load and one at its end are past it.
    pub(super) far: i64,
    /// The ways in and up near there: at a ladder's foot nobody stands to take it up.
    passages: Vec<Passage>,
}

impl TakenUp {
    /// Whether both have room among the boxes `fixed`, those of their floor, and stand in nobody's way in or up, with the
    /// load set down `d` aside.
    pub(super) fn room(&self, fixed: &Fixed, d: [i64; 2]) -> bool {
        let free = |p: &[i64; 2]| {
            let [x, z] = [p[0] + d[0], p[1] + d[1]];
            let ring = [[-1, -1], [1, -1], [1, 1], [-1, 1]];
            let body = ring.map(|[a, b]| [x + a * ROOM, z + b * ROOM]);
            let at = Vec3::new(x, 0, z);
            let mut ways = self.passages.iter();
            fixed.hit(&body).is_none() && ways.all(|(w, by)| to_segment(at, w[0], w[1]) >= *by)
        };
        self.two.iter().any(|two| two.iter().all(free))
    }

    /// Whether they reach it where its lowest side lies at `low`.
    pub(super) fn reached(&self, low: i64) -> bool {
        low - self.floor <= self.high
    }
}

impl Engine {
    /// How `carry`'s load can be taken up again. Only for a crew of a build: a load of any other is its carriers' own to
    /// place. None too for one that would not come to lie.
    pub(super) fn taken_up_at(
        &self,
        tree: &Tree,
        carry: &Carry,
        here: Option<Here>,
    ) -> Option<TakenUp> {
        steps::member_parent(tree, carry.activity)?;
        let n = tree.node(tree.handle(carry.board)?)?;
        let load = self.loads.for_kind(n.kind().as_str())?;
        let (under, turn) = carry.release_under(here)?;
        let axis = load.lies_along(turn.then(carry.load.turn).ok()?).ok()??;
        // Somebody is with them only to take the load over from them: it is handed on from there again.
        let handed = (self.activities.everyone(carry.activity)?.iter())
            .any(|m| self.activities.is_apart(&m.role));
        let entry = self.entries.get(plain(n.kind().as_str()));
        let middle = [under.x, under.z];
        let two = steps::takers(load, entry, (middle, axis), handed).ok()?;
        let out = |p: &[i64; 2]| (p[0] - middle[0]).abs().max((p[1] - middle[1]).abs());
        let far = two.iter().flatten().map(out).max()? + ROOM + load.half_length;
        let near = |(w, by): &&Passage| to_segment(under, w[0], w[1]) < 2 * far + by;
        let (on, all) = (self.passages.0, self.passages.1.iter());
        let here = on.is_some_and(|(ground, _)| ground == carry.ground);
        Some(TakenUp {
            passages: all.filter(|_| here).filter(near).copied().collect(),
            far,
            two,
            floor: under.y,
            // As its entry has it: a carry found by a restart has its load at the height it was found at.
            high: load.carried,
        })
    }

    /// Whether `carry`'s load can be taken up again from where it comes straight down; yes of one that nobody is to
    /// take up.
    pub(super) fn taken_up_below(
        &self,
        tree: &Tree,
        carry: &Carry,
        here: Option<Here>,
        fixed: Option<&Fixed>,
    ) -> bool {
        let Some((fixed, up)) = fixed.zip(self.taken_up_at(tree, carry, here)) else {
            return true;
        };
        let top = carry.release_top(fixed, here);
        top.is_some_and(|top| up.reached(up.floor + top))
            && up.room(&fixed.seen_from(up.floor), [0, 0])
    }

    /// Whether `carry`'s load, a build's, sets off to come to rest where somebody who holds it does not reach it from where
    /// they stand: down from a deck, or farther aside than they reach. It is in nobody's hands on the way there. `gone`:
    /// the Soul whose leave lets it down, whose hold counts no more.
    pub(super) fn out_of_hands(
        &self,
        c: &Controller,
        tree: &Tree,
        carry: &Carry,
        gone: Option<Id>,
    ) -> bool {
        let activity = carry.activity;
        let Some(h) = carry.hoist.filter(
            |h| matches!(h.phase, sim::activity::carry::Phase::Release(why) if leaves_hands(why)),
        ) else {
            return false;
        };
        let Some(mut on) = holds_on(tree, activity)
            .filter(|on| on.phase == grips::CARRY && on.load == carry.board)
            .filter(|_| steps::member_parent(tree, activity).is_some())
        else {
            return false;
        };
        let members = self.activities.everyone(activity).unwrap_or_default();
        on.holds
            .retain(|x| !(members.iter()).any(|m| m.body == x.body && Some(m.soul) == gone));
        let reach = |b| {
            sim::slots::standing_reach(c.build(b).unwrap_or(replica::kinds::sizes::Build::STANDARD))
        };
        let hands = self.contact_carriers(tree, carry.ground, activity, &on, reach);
        hands.into_iter().any(|(ground, hand)| {
            let reaches = |feet| {
                let hand = crate::assembly::Carrier {
                    feet,
                    more: reach_more(c, hand.body),
                    ..hand
                };
                let there = |at| crate::assembly::out_of_reach(&[hand], at).is_ok();
                there(h.from) && there(h.to)
            };
            !stands_on(tree, c, ground, hand.body).is_ok_and(reaches)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::kept_reads_tests::boxes_at;
    use super::super::turning::support_tests::{crews_fixture, humanoid};
    use super::*;
    use replica::rules::json::parse;

    /// How far aside it goes, how it can be taken up again, the boxes there and what the world said.
    type Down = (Option<[i64; 2]>, TakenUp, Fixed, Vec<String>);

    /// Two who hold a rail of 2.5 m at rest, 1.5 m either side of its middle, for a `build` or by themselves, with a box
    /// 0.4 m wide and 1.2 m high at each of `boxes`, mm on the plan. What the world lets down, and what it said.
    fn let_down(build: bool, boxes: &[[i64; 2]]) -> Down {
        let (down, ..) = let_down_as(build, None, false, boxes, RESTARTED);
        down
    }

    /// As [`let_down`], for a build and with the rail found `high` µm over the ground by a restart, one of the two
    /// holding it `alone`.
    fn let_down_from(high: i64, alone: bool, boxes: &[[i64; 2]]) -> Down {
        let at = (Vec3::new(0, high, 0), replica::pose::Quat::IDENTITY);
        let_down_as(true, Some((at, Some(0))), alone, boxes, RESTARTED).0
    }

    /// What [`let_down`] gives, for `why`, and whether they still hold it as it sets off.
    fn let_down_as(
        build: bool,
        here: Option<Here>,
        alone: bool,
        boxes: &[[i64; 2]],
        why: &'static str,
    ) -> (Down, bool) {
        let_down_then(build, here, alone, boxes, why, |_, _, _, _| ())
    }

    /// [`let_down_as`], and `then` with the world as it sets off.
    fn let_down_then(
        build: bool,
        here: Option<Here>,
        alone: bool,
        boxes: &[[i64; 2]],
        why: &'static str,
        then: impl FnOnce(&Engine, &Tree, &mut Controller, &Carry),
    ) -> (Down, bool) {
        let rail = r#"{"format": "souls-entry/1", "kind": "souls:board", "owner": "thing",
            "points": {"a": {"role": "grip", "at_mm": [-1200, 50, 0]},
                       "b": {"role": "grip", "at_mm": [1200, 50, 0]}},
            "geometry": {"bounds_mm": [2500, 100, 100]}}"#;
        let rail = parse(rail).unwrap();
        let (mut e, mut tree, mut c, mut acts) =
            crews_fixture(None, 300_000, 0, &[0], false, false, Some(&rail), None);
        let crew = acts.remove(0).target.unwrap();
        let mut carry = e.carries.remove(&crew).unwrap();
        if let Some(((at, _), Some(floor))) = here {
            // As a restart finds it ([`Engine::rider_held`]).
            carry.track.clear();
            carry.load = carry.load.at_height(at.y, floor);
        }
        let at = |p: &[i64; 2]| Vec3::new(p[0] * 1000, 0, p[1] * 1000);
        boxes_at(&e, &mut tree, &carry, boxes.iter().map(at).collect());
        let world = (6_000_000, Actor::World, Cause::World);
        if alone {
            let mut h = holds_on(&tree, crew).unwrap();
            h.holds.truncate(1);
            e.activities.next = tree.next();
            (e.activities.carry_grips(&mut tree, crew, &h, world)).unwrap();
        }
        let mut built = tree.frozen();
        let of = vec![(steps::F_MEMBER_ACTIVITY, carry.ground.to_value())];
        e.activities.next = tree.next();
        e.set_goal(&mut built, 6_000_000, crew, of).unwrap();
        let up = e.taken_up_at(&built, &carry, here).unwrap();
        if build {
            tree = built;
        }
        e.activities.next = tree.next();
        let fixed = Fixed::of(&tree, carry.ground).unwrap();
        let said = e.activities.stream.len();
        let down = e.kept_or_down(&c, &mut tree, carry, here, why, world);
        let said = (e.activities.stream[said..].iter())
            .flat_map(|e| e.events.iter().flatten())
            .map(|v| match v.fields.get(&3) {
                Some(Value::Bytes(b)) => String::from_utf8_lossy(b).into_owned(),
                _ => v.name.as_str().to_owned(),
            })
            .collect();
        let mut down = down.expect("it comes down");
        let aside = down.aside;
        (e.broke_off(&c, &mut down, &mut tree, 6_000_000, here, why, None)).unwrap();
        assert!(down.lowering());
        let held = holds_on(&tree, crew).unwrap().phase == grips::CARRY;
        then(&e, &tree, &mut c, &down);
        ((aside, up, fixed, said), held)
    }

    #[test]
    fn i9142_a_builds_rail_comes_down_where_two_can_take_it_up() {
        // Nothing stands at its ends: straight down, as ever.
        let (aside, up, fixed, said) = let_down(true, &[]);
        assert!(up.room(&fixed, [0, 0]));
        assert_eq!((aside, said.len()), (None, 0), "{said:?}");
        // A box where one of them would stand: beside, and it is said why.
        let (aside, up, fixed, said) = let_down(true, &[[1_900, 0]]);
        assert!(!up.room(&fixed, [0, 0]));
        let d = aside.expect("beside");
        assert!(up.room(&fixed, d), "{d:?}");
        assert_eq!(said, [NO_ROOM_TO_TAKE]);
        // Two who carry it by themselves choose its place by themselves.
        let (aside, _, _, said) = let_down(false, &[[1_900, 0]]);
        assert_eq!((aside, said.len()), (None, 0), "{said:?}");
    }

    #[test]
    fn i9142_with_no_room_anywhere_near_it_comes_straight_down_as_before() {
        let rows = (-8..=8).flat_map(|k| [[1_900, 400 * k], [-1_900, 400 * k]]);
        let (aside, up, fixed, _) = let_down(true, &rows.collect::<Vec<_>>());
        assert!(!up.room(&fixed, [0, 0]));
        assert_eq!(aside, None);
    }

    /// It would lie on two boxes as high as it is carried over them, where nobody on the ground takes it up: it goes out
    /// from over both, farther than its own length if it must.
    #[test]
    fn i9142_a_builds_rail_does_not_stay_up_on_what_it_is_carried_over() {
        let boxes = [[-500, 0], [500, 0]];
        // Also where one alone has it, who reaches no such place from where they stand.
        for alone in [false, true] {
            let (aside, up, fixed, said) = let_down_from(3_000_000, alone, &boxes);
            assert!(!up.reached(1_200_000), "nobody lowers it to carry it");
            let d = aside.expect("beside");
            assert!(up.room(&fixed, d), "{d:?}");
            assert_eq!(said, [NO_ROOM_TO_TAKE]);
        }
    }

    /// The same with the other gone from the world and nobody else to hold it, and in both cases it is said that the one
    /// left has let go as it sets off to where they do not reach it. One who does reach it holds it all the way down.
    #[test]
    fn i9142_a_builds_rail_leaves_the_hands_that_do_not_reach_its_place() {
        let boxes = [[-500, 0], [500, 0]];
        let high = |y| Some(((Vec3::new(0, y, 0), replica::pose::Quat::IDENTITY), Some(0)));
        for why in ["souls:partner-left", RESTARTED] {
            let ((aside, up, fixed, _), held) =
                let_down_as(true, high(3_000_000), true, &boxes, why);
            let d = aside.expect("beside");
            assert!(up.room(&fixed, d), "{why}: {d:?}");
            assert!(!held, "{why}: said to be held {d:?} off");
            let ((aside, ..), held) = let_down_as(true, None, true, &[], why);
            assert_eq!((aside, held), (None, true), "{why}");
        }
    }

    /// Out of the hands of two, it stops for somebody who has come under it, as one that a single holder has let go does.
    #[test]
    fn i9142_a_rail_in_nobodys_hands_stops_for_a_body_under_it() {
        let boxes = [[-500, 0], [500, 0]];
        let high = (Vec3::new(0, 3_000_000, 0), replica::pose::Quat::IDENTITY);
        for alone in [false, true] {
            let stops = |e: &Engine, tree: &Tree, c: &mut Controller, carry: &Carry| {
                let holds = holds_on(tree, carry.activity).unwrap();
                assert_eq!(holds.phase, grips::RELEASED);
                assert_eq!(holds.holds.len(), if alone { 1 } else { 2 });
                let clear =
                    |c: &Controller| e.release_descent_clear(tree, carry, Some(c), 6_050_000, 0);
                clear(c).unwrap();
                let who = c.ids().find(|b| holds.of(*b).is_none()).unwrap();
                let (mut body, build) = (*c.body(who).unwrap(), c.build(who).unwrap());
                let to = carry.hoist.unwrap().to.0;
                body.pose.position = Vec3::new(to.x, 0, to.z);
                assert!(c.remove(who));
                c.add_built(humanoid(), body, build).unwrap();
                assert!(clear(c).is_err(), "somebody is under it");
            };
            let ((aside, ..), held) =
                let_down_then(true, Some((high, Some(0))), alone, &boxes, RESTARTED, stops);
            assert!(aside.is_some() && !held);
        }
    }

    /// As it was after a restart in the served world: the sheet's node 1.96 m west of the row's middle, the row's low
    /// beam 0.57 m west of it. Nobody can stand between them; 0.3 m farther out both can.
    #[test]
    fn i9142_a_sheet_let_down_beside_a_beam_lies_too_near_it() {
        let kinds = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../content/kinds/construction/"
        );
        let entry = |name: &str| {
            let text = std::fs::read_to_string(format!("{kinds}{name}.json")).unwrap();
            parse(&text).unwrap()
        };
        let sheet = entry("plywood_sheet");
        let load = Load::of(&sheet).unwrap();
        let along = load
            .lies_along(replica::pose::Quat::IDENTITY)
            .unwrap()
            .unwrap();
        let lies = ([-1_960_000, -2_057_000], along);
        let beam = [
            [-597_500, -2_819_500],
            [-546_500, -2_819_500],
            [-546_500, -76_500],
            [-597_500, -76_500],
        ];
        let fixed = Fixed::with_heights(vec![beam], vec![[449_000, 551_000]]);
        for handed in [false, true] {
            let two = steps::takers(&load, Some(&sheet), lies, handed).unwrap();
            let up = TakenUp {
                two,
                floor: 0,
                high: load.carried,
                far: 0,
                passages: Vec::new(),
            };
            assert!(!up.room(&fixed, [0, 0]));
            assert!(!up.room(&fixed, [-200_000, 0]));
            assert!(up.room(&fixed, [-300_000, 0]));
        }
        // A beam's two stand off its line, on opposite sides; one that is handed on is taken on it.
        let beam = entry("rack_beam");
        let load = Load::of(&beam).unwrap();
        let lies = ([0, 0], [0, 1_000_000]);
        let at = |handed| steps::takers(&load, Some(&beam), lies, handed).unwrap();
        let off = |two: &[[i64; 2]; 2]| two.map(|p| p[0]);
        let sides: Vec<_> = at(false).iter().map(off).collect();
        assert_eq!(sides, [[450_000, -450_000], [-450_000, 450_000]]);
        assert_eq!(at(true).iter().map(off).collect::<Vec<_>>(), [[0, 0]]);
    }
}
