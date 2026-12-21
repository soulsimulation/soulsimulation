//! #4086, #4118: no take at a distance. A bare `take` (a hand step naming no move, as 60 entries in `content/kinds`
//! write it) binds to an approach to its thing, then the hand step. A body within reach takes at once, with no walk;
//! one beyond reach walks first, and its hand's contact needs the thing within reach when the walk ends: a walk that
//! stops short, or an approach that finds no way, ends `out-of-reach` with nothing taken.

use std::collections::BTreeMap;

use replica::effects::{Change, Event, Refusal};
use replica::encode::Name;
use replica::host::{Answer, Ask, Host, Progress, Seen, WalkPlan};
use replica::ids::Id;
use replica::pose::{ControllerInput, Vec3, fixture};
use replica::rules::json::parse;
use replica::time::Micros;

use super::{Args, Limits, Next, Runner, Step, Woke, bind_with, out_of_ride};

const ENTRY: &str = r#"{"format": "souls-entry/1", "kind": "test:jug", "owner": "thing",
  "forms": {"take": {"who": "anyone", "starts": "act", "steps": [{"step": "take"}],
    "effects": [{"change": "reparent", "what": "this", "into": "actor_hand", "event": "taken"}]}}}"#;

/// A world where the thing stands 5 m off on a ground (another node), and says whether the body is within reach.
struct World {
    reach: Option<bool>,
    /// The world finds no way to the thing.
    no_way: bool,
    next: u64,
}

impl Host for World {
    fn now(&self) -> Micros {
        0
    }
    fn body(&self) -> Id {
        fixture(1)
    }
    fn read(&self, n: Id) -> Option<Seen> {
        Some(Seen {
            id: n,
            kind: Name::new("test:jug").expect("a name"),
            parent: Some(fixture(3)),
            position: Vec3::new(5_000_000, 0, 0),
            fields: BTreeMap::new(),
        })
    }
    fn ask(&self, _: &Ask) -> Option<Answer> {
        None
    }
    fn within_reach(&self, _: Id) -> Option<bool> {
        self.reach
    }
    /// No way is answered as the world answers it (#7192): with the planner's words.
    fn plan_walk(&self, _: usize, _: Id, at: Vec3, _: i64) -> WalkPlan {
        match self.no_way {
            true => WalkPlan::NoWay("no place to stand within 600 mm of it; try ...".into()),
            false => WalkPlan::Legs(vec![(at, None)]),
        }
    }
    fn set_timer(&mut self, _: Micros, _: Name) -> Id {
        self.next += 1;
        fixture(100 + self.next)
    }
    fn clear_timer(&mut self, _: Id) {}
    fn draw(&mut self) -> u64 {
        0
    }
    fn control(&mut self, _: ControllerInput) {}
    fn cross(&mut self, _: Id, _: i64) {}
    fn emit(&mut self, _: Vec<Change>, _: Option<Event>) -> Result<(), Refusal> {
        Ok(())
    }
}

fn ended(next: &Next, how: &str) -> bool {
    matches!(next, Next::End(n) if n.as_str() == how)
}

#[test]
fn w10_a_bare_take_walks_to_its_thing_first_and_takes_only_within_reach() {
    let take = bind_with(&parse(ENTRY).expect("JSON"), "take", &Args::new()).expect("binds");
    assert!(
        matches!(
            &take[..],
            [Step::WalkTo { approach: true, at, on: None, .. }, Step::Hand] if *at == Vec3::ZERO
        ),
        "an approach to the thing's own place, then the hand step: {take:?}"
    );
    let world = |reach, no_way| World {
        reach: Some(reach),
        no_way,
        next: 0,
    };
    let run = || Runner::new(take.clone(), fixture(2), Limits::default());
    // Within reach: taken at once, with no walk.
    let (mut h, mut r) = (world(true, false), run());
    assert!(ended(&r.wake(&mut h, Woke::Start), "done"), "no walk");
    assert!(r.take_effect(), "taken");
    // Beyond reach: the body walks to the thing first, and takes it there.
    let (mut h, mut r) = (world(false, false), run());
    assert!(
        matches!(r.wake(&mut h, Woke::Start), Next::Walk(_)),
        "walks to the thing"
    );
    assert!(!r.take_effect(), "nothing taken before the walk ends");
    h.reach = Some(true);
    assert!(ended(&r.wake(&mut h, Woke::Walked(Progress::Done)), "done"));
    assert!(r.take_effect(), "taken once there");
    // The walk ended and the thing is still beyond reach (it stopped short, or the thing was moved): nothing taken.
    let (mut h, mut r) = (world(false, false), run());
    assert!(matches!(r.wake(&mut h, Woke::Start), Next::Walk(_)));
    assert!(ended(
        &r.wake(&mut h, Woke::Walked(Progress::Done)),
        "out-of-reach"
    ));
    assert!(!r.take_effect(), "nothing taken from afar");
    // The approach finds no way (the hand is tried from where the body stands, not ended `souls:no-way`): still
    // nothing taken from afar.
    let (mut h, mut r) = (world(false, true), run());
    assert!(ended(&r.wake(&mut h, Woke::Start), "out-of-reach"));
    assert_eq!(r.words(&Name::new("souls:no-way").expect("a name")), None);
    assert!(!r.take_effect(), "nothing taken from afar");
}

/// #5796: a move at a point of the thing binds an approach walk before it, unless the step is written
/// `"from": "here"`: then the move alone, made from where the body is (out of reach, the move refuses at its start).
/// Any other `from` is refused by name.
#[test]
fn a_move_written_from_here_binds_no_approach_walk() {
    let entry = |from: &str| {
        parse(&format!(
            r#"{{"format": "souls-entry/1", "kind": "test:stand", "owner": "thing",
              "points": {{"face": {{"role": "contact", "at_mm": [0, 920, 60]}}}},
              "forms": {{"post": {{"who": "anyone", "starts": "act",
                "steps": [{{"step": "move", "move": "point", "at": "face"{from}}}], "effects": []}}}}}}"#
        ))
        .expect("JSON")
    };
    let walks = bind_with(&entry(""), "post", &Args::new()).expect("bound");
    assert!(
        matches!(
            walks.as_slice(),
            [Step::WalkTo { approach: true, .. }, Step::Move { .. }]
        ),
        "an approach, then the move: {walks:?}"
    );
    let here = bind_with(&entry(r#", "from": "here""#), "post", &Args::new()).expect("bound");
    assert!(
        matches!(here.as_slice(), [Step::Move { at: Some(_), .. }]),
        "the move alone: {here:?}"
    );
    let bad = bind_with(&entry(r#", "from": "there""#), "post", &Args::new());
    assert_eq!(bad.map_err(|r| r.name), Err("step-malformed"));
}

/// #7914: a role's join is done from within the role's own `within_mm` when its places are near the thing in no slot
/// and the form walks and sits nowhere itself; a role with places of the thing's own, one that sits, or a form that
/// walks says where the body goes by its own steps.
#[test]
fn i7914_a_roles_join_reach_is_its_within_when_it_walks_nowhere() {
    use super::role_reach;
    let entry = |places: &str, steps: &str| {
        parse(&format!(
            r#"{{"format": "souls-entry/1", "kind": "test:ensemble", "owner": "thing",
              "roles": {{"member": {{"need": "optional", "places": {places}}}}},
              "forms": {{"join_member": {{"who": "anyone", "starts": "act", "needs": [], "steps": {steps},
                "effects": [{{"change": "link", "link": "member", "from": "actor"}}]}},
                "wave": {{"who": "anyone", "starts": "act", "needs": [], "steps": [], "effects": []}}}}}}"#
        ))
        .expect("parses")
    };
    let here = r#"{"in": "here", "within_mm": 12000}"#;
    assert_eq!(
        role_reach(&entry(here, "[]"), "join_member"),
        Some(12_000_000)
    );
    assert_eq!(
        role_reach(&entry(here, "[]"), "wave"),
        None,
        "links no role"
    );
    assert_eq!(
        role_reach(
            &entry(here, r#"[{"step": "walk_to", "point": "front"}]"#),
            "join_member"
        ),
        None,
        "walks by its own step"
    );
    let seated = r#"{"in": "here", "posture": "sit", "within_mm": 12000}"#;
    assert_eq!(
        role_reach(
            &entry(seated, r#"[{"step": "sit", "slot": "place_1"}]"#),
            "join_member"
        ),
        None
    );
    let own = r#"{"in": "this", "slots": ["at_the_front"]}"#;
    assert_eq!(role_reach(&entry(own, "[]"), "join_member"), None);
    let spots = r#"{"in": "here", "within_mm": 5000, "slots": {"a": {"at_mm": [0, 0, 0]}}}"#;
    assert_eq!(role_reach(&entry(spots, "[]"), "join_member"), None);
}

/// #7914 review: the walk of a role's join goes after a rise the binder put first (a form that reparents the actor
/// `here`), so a body seated elsewhere is stood up before it walks, never walked on legs its seat holds.
#[test]
fn i7914_a_roles_join_walk_goes_after_a_leading_rise() {
    use super::to_role_place;
    let entry = parse(
        r#"{"format": "souls-entry/1", "kind": "test:ensemble", "owner": "thing",
          "roles": {"member": {"need": "optional", "places": {"in": "here", "within_mm": 3000}}},
          "forms": {"join_member": {"who": "anyone", "starts": "act", "needs": [], "steps": [],
            "effects": [{"change": "link", "link": "member", "from": "actor"},
              {"change": "reparent", "what": "actor", "into": "here"}]}}}"#,
    )
    .expect("parses");
    let mut steps = bind_with(&entry, "join_member", &Args::new()).expect("binds");
    assert_eq!(
        steps,
        vec![Step::Rise],
        "the binder's rise for the reparent here"
    );
    to_role_place(&mut steps, None);
    assert!(
        matches!(
            steps.as_slice(),
            [Step::Rise, Step::WalkTo { approach: true, .. }]
        ),
        "{steps:?}"
    );
    let mut none = Vec::new();
    to_role_place(&mut none, None);
    assert!(matches!(none.as_slice(), [Step::WalkTo { .. }]), "{none:?}");
}

/// #8860: a world that measures the arm. The thing's hold is 5 m east of the origin, `up` µm above the ground; the
/// body stands at `at`. A place's height is its own (`from.y`): a deck's is the deck's. The world answers each plan
/// asked with the next of `ends` (none: no way), keeps the reach each was asked with, and counts the takes it let
/// through beyond the arm.
struct Arm {
    at: Vec3,
    up: i64,
    /// Kept from the Soul: the arm is not measured.
    hidden: bool,
    ends: std::cell::RefCell<std::collections::VecDeque<Option<Vec3>>>,
    asked: std::cell::RefCell<Vec<i64>>,
    arm_asked: std::cell::Cell<u32>,
    beyond: std::cell::Cell<u32>,
    next: u64,
}

const HOLD_X: i64 = 5_000_000;

impl Arm {
    fn new(at: Vec3, up: i64, ends: &[Option<Vec3>]) -> Arm {
        Arm {
            at,
            up,
            hidden: false,
            ends: std::cell::RefCell::new(ends.iter().copied().collect()),
            asked: std::cell::RefCell::default(),
            arm_asked: std::cell::Cell::new(0),
            beyond: std::cell::Cell::new(0),
            next: 0,
        }
    }
}

impl Host for Arm {
    fn now(&self) -> Micros {
        0
    }
    fn body(&self) -> Id {
        fixture(1)
    }
    fn read(&self, n: Id) -> Option<Seen> {
        Some(Seen {
            id: n,
            kind: Name::new("test:jug").expect("a name"),
            parent: Some(fixture(3)),
            position: Vec3::new(HOLD_X, 0, 0),
            fields: BTreeMap::new(),
        })
    }
    fn ask(&self, _: &Ask) -> Option<Answer> {
        None
    }
    /// The wide limit of before: 1.5 m across the ground.
    fn within_reach(&self, _: Id) -> Option<bool> {
        Some(HOLD_X - self.at.x <= 1_500_000)
    }
    /// The standard body's arm: 950 mm from a shoulder 700 to 1,450 mm over the feet.
    fn hand_reach(
        &self,
        _: Id,
        from: Option<Vec3>,
        _: replica::host::Held,
    ) -> Option<replica::host::HandReach> {
        self.arm_asked.set(self.arm_asked.get() + 1);
        if self.hidden {
            return None;
        }
        let feet = from.unwrap_or(self.at);
        let up = self.up - feet.y;
        let v = i128::from((700_000 - up).max(up - 1_450_000).max(0));
        let d = i128::from(HOLD_X - feet.x);
        let arm = 950_000_i128;
        Some(replica::host::HandReach {
            gap: i64::try_from((d * d + v * v).isqrt()).expect("a distance"),
            arm: 950_000,
            across: (v <= arm)
                .then(|| i64::try_from((arm * arm - v * v).isqrt()).expect("a distance")),
            off: 0,
            hold: Vec3::new(HOLD_X, self.up, 0),
        })
    }
    fn stand_told(&self, at: Vec3) -> Option<replica::host::Stand> {
        Some(replica::host::Stand {
            node: fixture(3),
            at,
            plan: [at.x, at.z],
        })
    }
    fn took_beyond_arm(&self) {
        self.beyond.set(self.beyond.get() + 1);
    }
    fn plan_walk(&self, _: usize, _: Id, _: Vec3, reach: i64) -> WalkPlan {
        self.asked.borrow_mut().push(reach);
        match self.ends.borrow_mut().pop_front().flatten() {
            Some(end) => WalkPlan::Legs(vec![(end, None)]),
            None => WalkPlan::NoWay("no place to stand within reach of it".into()),
        }
    }
    fn set_timer(&mut self, _: Micros, _: Name) -> Id {
        self.next += 1;
        fixture(100 + self.next)
    }
    fn clear_timer(&mut self, _: Id) {}
    fn draw(&mut self) -> u64 {
        0
    }
    fn control(&mut self, _: ControllerInput) {}
    fn cross(&mut self, _: Id, _: i64) {}
    fn emit(&mut self, _: Vec<Change>, _: Option<Event>) -> Result<(), Refusal> {
        Ok(())
    }
}

/// A run of the bare take, told its effects: it takes its own thing.
fn taking() -> Runner {
    let entry = parse(ENTRY).expect("JSON");
    let take = bind_with(&entry, "take", &Args::new()).expect("binds");
    let mut r = Runner::new(take, fixture(2), Limits::default());
    r.puts(&[super::Effect::Take {
        what: super::Of::This,
    }]);
    r
}

fn east(x: i64, y: i64) -> Vec3 {
    Vec3::new(x, y, 0)
}

/// #8860: a thing is taken from where an arm of the body reaches it. Within the arm there is no walk. From 966 mm
/// off a hold 795 mm up (inside the old 1.5 m, where nothing walked before), the body walks to a place the world's
/// plan gives within the arm's distance less where a walk ends, and takes it there; nothing is counted.
#[test]
fn i8860_a_take_from_beyond_the_arm_walks_to_where_the_arm_reaches() {
    let (mut h, mut r) = (Arm::new(east(4_100_000, 0), 795_000, &[]), taking());
    assert!(
        ended(&r.wake(&mut h, Woke::Start), "done"),
        "within the arm"
    );
    assert!(r.take_effect());
    assert!(h.asked.borrow().is_empty(), "no walk planned");

    let end = east(4_500_000, 0);
    let (mut h, mut r) = (
        Arm::new(east(4_034_000, 0), 795_000, &[Some(end)]),
        taking(),
    );
    assert!(
        matches!(r.wake(&mut h, Woke::Start), Next::Walk(_)),
        "walks"
    );
    assert_eq!(*h.asked.borrow(), [900_000], "the arm's 950 mm less 50 mm");
    h.at = end;
    assert!(ended(&r.wake(&mut h, Woke::Walked(Progress::Done)), "done"));
    assert!(r.take_effect());
    assert_eq!(h.beyond.get(), 0);
}

/// #8860 (amendment 1): the walk ended short of the place the plan found (somebody stands there), still inside the
/// old 1.5 m. The take is refused `out-of-reach`, nothing is taken or counted, and the words name that place as the
/// next step, by the measure that refused it.
#[test]
fn i8860_a_walk_that_ends_short_of_the_place_found_is_refused_with_that_place() {
    let end = east(4_500_000, 0);
    let (mut h, mut r) = (
        Arm::new(east(4_034_000, 0), 795_000, &[Some(end)]),
        taking(),
    );
    assert!(matches!(r.wake(&mut h, Woke::Start), Next::Walk(_)));
    let how = Name::new("out-of-reach").expect("a name");
    assert!(ended(
        &r.wake(&mut h, Woke::Walked(Progress::Done)),
        "out-of-reach"
    ));
    assert!(!r.take_effect(), "nothing taken with a leap");
    assert_eq!(h.beyond.get(), 0, "refused, not counted");
    assert_eq!(
        r.words(&how),
        Some(
            format!(
                "966 mm from the shoulder to {} from where the body stands, an arm reaches 950 mm; a body of this \
                 size reaches it from (4500, 0) mm; next: stand there, then ask again",
                replica::world_model::show(fixture(2))
            )
            .as_str()
        )
    );
}

/// #8860 (amendment 2): the plan's place is judged at its own height. A hold 0.4 m up is reached from 901 mm by a
/// body on the ground; the plan ends on a deck 0.4 m up, 700 mm from it, where the hold is at the feet and a crouched
/// body reaches 642 mm. The plan is asked once more by that distance, and the body takes from the place it gives.
#[test]
fn i8860_a_place_on_another_level_is_judged_at_its_own_height() {
    let (first, second) = (east(4_300_000, 400_000), east(4_500_000, 400_000));
    let mut h = Arm::new(east(3_700_000, 0), 400_000, &[Some(first), Some(second)]);
    let mut r = taking();
    assert!(matches!(r.wake(&mut h, Woke::Start), Next::Walk(_)));
    assert_eq!(*h.asked.borrow(), [851_387, 592_261]);
    h.at = second;
    assert!(ended(&r.wake(&mut h, Woke::Walked(Progress::Done)), "done"));
    assert!(r.take_effect());
    assert_eq!(h.beyond.get(), 0);
}

/// #8860: no place reaches (the middle of a wide top). The plan by the arm ends 1 m off; asked within half the
/// distance there is no way; so the approach is planned as before (900 mm), the take is done from where that walk
/// ends, inside the old limit, and counted once. Nothing became untakeable.
#[test]
fn i8860_with_no_place_that_reaches_the_take_is_done_as_before_and_counted() {
    let off = east(4_000_000, 0);
    let mut h = Arm::new(east(3_800_000, 0), 0, &[Some(off), None, Some(off)]);
    let mut r = taking();
    assert!(matches!(r.wake(&mut h, Woke::Start), Next::Walk(_)));
    assert_eq!(*h.asked.borrow(), [592_261, 296_130, super::HAND_REACH]);
    h.at = off;
    assert!(ended(&r.wake(&mut h, Woke::Walked(Progress::Done)), "done"));
    assert!(r.take_effect(), "taken as before");
    assert_eq!(h.beyond.get(), 1, "counted once, at the hand step");
}

/// #8860: where the world does not measure the arm (a thing kept from the Soul in a closed container), and for a
/// hand step that takes nothing (a put), all is as before: inside the old limit nothing walks, nothing is counted.
#[test]
fn i8860_an_arm_not_measured_and_a_put_are_as_before() {
    let mut h = Arm::new(east(3_800_000, 0), 0, &[]);
    h.hidden = true;
    let mut r = taking();
    assert!(ended(&r.wake(&mut h, Woke::Start), "done"));
    assert!(r.take_effect());
    assert_eq!((h.asked.borrow().len(), h.beyond.get()), (0, 0));

    let mut h = Arm::new(east(3_800_000, 0), 0, &[]);
    let entry = parse(ENTRY).expect("JSON");
    let steps = bind_with(&entry, "take", &Args::new()).expect("binds");
    let mut r = Runner::new(steps, fixture(2), Limits::default());
    r.puts(&[super::Effect::Put {
        what: super::Of::This,
        slot: 1,
        on: None,
    }]);
    assert!(ended(&r.wake(&mut h, Woke::Start), "done"));
    assert_eq!(h.arm_asked.get(), 0, "a put never asks the arm");
    assert_eq!((h.asked.borrow().len(), h.beyond.get()), (0, 0));
}

/// #8915: a body a moving thing carries ([`Held::Riding`]) walks nowhere. A take of a thing beyond reach, or one the
/// world does not measure, ends `out-of-reach` with a rider's next step and no walk; nothing is named where the world
/// does not say how far the thing is (`reach_told`, `None` here). A thing within reach is taken from where it rides.
/// A form that rises first is no longer riding when it walks: its walk is made.
#[test]
fn i8915_a_rider_walks_nowhere_and_is_told_to_get_off() {
    use replica::host::Held;
    let take = bind_with(&parse(ENTRY).expect("JSON"), "take", &Args::new()).expect("binds");
    let world = |reach| World {
        reach,
        no_way: false,
        next: 0,
    };
    let riding = |steps: Vec<Step>| {
        let mut r = Runner::new(steps, fixture(2), Limits::default());
        r.held(Held::Riding);
        r
    };
    let refused = |reach| {
        let (mut h, mut r) = (world(reach), riding(take.clone()));
        let how = Name::new("out-of-reach").expect("a name");
        assert!(
            ended(&r.wake(&mut h, Woke::Start), "out-of-reach"),
            "{reach:?}: no walk"
        );
        assert!(!r.take_effect(), "{reach:?}: nothing taken");
        assert_eq!(
            r.words(&how),
            Some("not within reach of the place the body rides in; next: get off, then ask again"),
            "{reach:?}"
        );
    };
    refused(Some(false));
    // Not measured: never a walk its place's legs would refuse.
    refused(None);
    // Within reach: taken from where it rides.
    let (mut h, mut r) = (world(Some(true)), riding(take.clone()));
    assert!(ended(&r.wake(&mut h, Woke::Start), "done"));
    assert!(r.take_effect(), "taken");
    // A rise first: then it walks.
    let mut rises = vec![Step::Rise];
    rises.extend(take.iter().cloned());
    let (mut h, mut r) = (world(Some(false)), riding(rises));
    assert!(matches!(r.wake(&mut h, Woke::Start), Next::Rise));
    assert!(
        matches!(
            r.wake(&mut h, Woke::Moved(Name::new("done").expect("a name"))),
            Next::Walk(_)
        ),
        "risen, it walks to the thing"
    );
}

/// #8917: where the world tells how far the thing is from where the rider is now, the rider's refusal names the thing,
/// the distance and the reach, and its next step is to wait for a stop where the thing is within reach, or get off.
#[test]
fn i8917_a_rider_told_how_far_may_wait_for_a_stop() {
    let thing = Id::new(replica::ids::Scope([1; 16]), 8917).expect("an id");
    assert_eq!(
        out_of_ride(thing, Some((4_123_400, 1_500_000))),
        format!(
            "4124 mm to {} from the place the body rides in, reach 1500 mm; next: wait for a stop where it is within \
             reach, or get off, then ask again",
            replica::world_model::show(thing)
        )
    );
    assert_eq!(
        out_of_ride(thing, None),
        "not within reach of the place the body rides in; next: get off, then ask again"
    );
}

/// #8971: a rider's hand step (no walk before it) that the world says is out of reach ends `out-of-reach` with a
/// rider's words, never a standing body's ("from where the body stands") or none.
#[test]
fn i8971_a_rider_s_hand_step_out_of_reach_gets_rider_words() {
    use replica::host::Held;
    let mut h = World {
        reach: Some(false),
        no_way: false,
        next: 0,
    };
    let mut r = Runner::new(vec![Step::Hand], fixture(2), Limits::default());
    r.held(Held::Riding);
    assert!(ended(&r.wake(&mut h, Woke::Start), "out-of-reach"));
    assert_eq!(
        r.words(&Name::new("out-of-reach").expect("a name")),
        Some("not within reach of the place the body rides in; next: get off, then ask again")
    );
}
