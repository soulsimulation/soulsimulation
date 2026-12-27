//! #11383: a gate opens for whoever walks through it before that one is where its leaf sweeps, stays open while anybody is
//! in it or on the way to it, and shuts behind the last one: all of it in the world's record.

use super::borders::{MIDDLE, OUTSIDE, RING};
use super::*;
use crate::passing::{PATIENCE, Passing};
use crate::swing::{Swung, Turning, swung_by};
use replica::kinds::defined::entry_named;
use sim::host::Runner;
use sim::links::F_IN_PASSING;

pub(super) const OPENS: u64 = 28;
pub(super) const LOCKED: u64 = 29;
/// How often it was rung ([`gate_of`]).
pub(super) const RUNG: u64 = 30;
/// In the ring's side toward z = 64 m. Its leaf turns outward, toward +z.
pub(super) const IN_SIDE: [i64; 2] = [-60_000, 64_000];
/// Straight before it: outside, and inside.
pub(super) const BEFORE: [i64; 2] = [-60_000, 70_000];
/// Beside it, where its leaf turns to: whoever walks through it passes there and touches nobody.
const ASIDE: [i64; 2] = [-60_700, 64_900];
pub(super) const TICK: i64 = 50_000;
/// How long its leaf is drawn turning.
const OVER: i64 = 900_000;

fn walker() -> Family {
    Family {
        name: Name::new("souls:humanoid").unwrap(),
        resources: vec![Resource {
            name: Name::new("souls:legs").unwrap(),
            class: Class::Locomotion,
            slot: None,
        }],
    }
}

fn gate() -> Vec<u8> {
    gate_with("", "")
}

/// The gate's record with `sections` before its forms, and with the forms `locks` too.
pub(super) fn gate_with(sections: &str, locks: &str) -> Vec<u8> {
    let state = |n: u64| {
        format!(r#"{{"n":{n},"type":"bool","default":false,"audience":{{"rule":"everyone"}}}}"#)
    };
    let form = |from: bool, more: &str| {
        let to = !from;
        format!(
            r#"{{"who":"anyone","starts":"act","needs":[{{"need":"state","field":"open","is":{from}}}{more}],"effects":[{{"change":"set","field":"open","to":{to},"event":"turned"}}]}}"#
        )
    };
    let unlocked = r#",{"need":"state","field":"bolted","is":false,"says":"is_locked"}"#;
    let text = format!(
        r#"{{"format":"souls-entry/1","kind":"way:gate","owner":"thing","state":{{"open":{},"bolted":{}}},"geometry":{{"bounds_mm":[1460,1320,160],"doorway":"open","parts":{{"door":{{"field":"open","axis":"y","pivot_mm":[-560,0,0],"edge_mm":[575,0,0],"turn_mdeg":{{"true":-90000,"false":0}}}}}}}},{sections}"text":{{"is_locked":"Knock, or ask its owner."}},"forms":{{"open":{},"close":{}{locks}}},"looks":{{"model":"look:gate","table":[{{"part":"door","field":"open","do":"rotate","axis":"y","at":{{"true":-90000,"false":0}},"over_us":{OVER}}}]}}}}"#,
        state(OPENS),
        state(LOCKED),
        form(false, unlocked),
        form(true, "")
    );
    let read = defined::read(text.as_bytes(), &|_| false);
    read.expect("a gate's record").bytes
}

/// A gate of these `forms`, that counts how often it is `rung`, with its owner and whoever holds it open.
pub(super) fn gate_of(forms: &str) -> Vec<u8> {
    let state = |n: u64, of: &str| format!(r#"{{"n":{n},{of},"audience":{{"rule":"everyone"}}}}"#);
    let link =
        |n: u64| format!(r#"{{"n":{n},"from":"soul","most":1,"audience":{{"rule":"everyone"}}}}"#);
    let text = format!(
        r#"{{"format":"souls-entry/1","kind":"way:gate","owner":"thing","state":{{"open":{},"rung":{}}},"links":{{"owner":{},"holder":{}}},"geometry":{{"bounds_mm":[1460,1320,160],"doorway":"open","parts":{{"door":{{"field":"open","axis":"y","pivot_mm":[-560,0,0],"edge_mm":[575,0,0],"turn_mdeg":{{"true":-90000,"false":0}}}}}}}},"text":{{"by_bells":"Ring the three bells, low to high."}},"forms":{{{forms}}},"looks":{{"model":"look:gate","table":[{{"part":"door","field":"open","do":"rotate","axis":"y","at":{{"true":-90000,"false":0}},"over_us":{OVER}}}]}}}}"#,
        state(OPENS, r#""type":"bool","default":false"#),
        state(
            RUNG,
            r#""type":"int","unit":"count","default":0,"min":0,"max":9"#
        ),
        link(1),
        link(2),
    );
    let read = defined::read(text.as_bytes(), &|_| false);
    read.expect("a gate's record").bytes
}

/// A served world's walkers and their gate, a tick at a time.
pub(super) struct Walk {
    pub(super) w: W,
    pub(super) gate: Id,
    pub(super) t: Town,
    pub(super) r: Runner,
    passing: Option<Passing>,
    turning: Turning,
    leaf: Swung,
    /// When the gate was opened and shut, in the world's record.
    pub(super) turns: Vec<(i64, bool)>,
    /// Somebody's act that is going on will open it or shut it.
    acted: bool,
}

impl Walk {
    fn new() -> Walk {
        Walk::with(gate())
    }

    /// The ring with a gate of this record in its side.
    pub(super) fn with(gate: Vec<u8>) -> Walk {
        let mut w = W::new();
        let kind = w.define_as(gate);
        let mut stands = w.place((2, w.ground), &kind, BTreeMap::new());
        if let Op::Place { at, .. } = &mut stands {
            at.position = Vec3::new(IN_SIDE[0] * 1000, 0, IN_SIDE[1] * 1000);
        }
        let ring = w.lay(&w.hedged, &RING);
        let gate = w.edit(vec![ring, stands]).unwrap()[&2];
        Walk::of(w, gate)
    }

    /// As the world starts.
    pub(super) fn of(w: W, gate: Id) -> Walk {
        let tree = w.live.tree();
        let n = tree.handle(gate).and_then(|h| tree.node(h)).unwrap();
        let entry = entry_named(tree, n.kind().as_str()).expect("a creator's own");
        let to = |v: u64| move |k: u64| (k == OPENS).then_some(Value::Uint(v));
        let leaf = swung_by(&entry, tree, gate, &to(0), &to(1)).expect("a leaf that turns");
        Walk {
            t: w.town(),
            w,
            gate,
            r: Runner::new(TICK),
            passing: Some(Passing::default()),
            turning: Turning::default(),
            leaf,
            turns: Vec::new(),
            acted: false,
        }
    }

    pub(super) fn who(n: u64) -> Id {
        Id::new(Scope([0x5e; 16]), n).unwrap()
    }

    /// Soul `n` is sent to `to`, mm; one not there yet stands at `from` first.
    pub(super) fn send(&mut self, n: u64, from: [i64; 2], to: [i64; 2]) {
        self.try_send(n, from, to).expect("a way");
    }

    /// As [`Walk::send`]; the refusal where there is no way.
    pub(super) fn try_send(&mut self, n: u64, from: [i64; 2], to: [i64; 2]) -> Result<(), Refusal> {
        let at = |p: [i64; 2]| Vec3::new(p[0] * 1000, 0, p[1] * 1000);
        let (who, ground) = (Walk::who(n), self.w.ground);
        let frame = replica::pose::Frame {
            node: ground,
            slot: None,
        };
        let there = self.r.controller.body(who).copied();
        let new = there.is_none();
        let place = || self.t.surfaces[&ground].place(who, frame, at(from), Quat::IDENTITY);
        let body = there.unwrap_or_else(|| place().expect("it stands"));
        let legs = self.t.plan(&body, ground, at(to))?;
        let legs = legs.iter().map(|l| skills::route::Leg {
            to: l.to,
            link: l.link,
        });
        let walk = Box::new(skills::route::Route::new(legs.collect(), 1_400_000, TICK));
        if !new {
            self.r.start(who, walk).unwrap();
        } else {
            self.r.add(walker(), body, walk).unwrap();
        }
        Ok(())
    }

    /// The way Soul `n` would have from `from` to `to`, mm; nobody is put there.
    pub(super) fn plan_of(&mut self, n: u64, from: [i64; 2], to: [i64; 2]) -> Result<(), Refusal> {
        let at = |p: [i64; 2]| Vec3::new(p[0] * 1000, 0, p[1] * 1000);
        let ground = self.w.ground;
        let frame = replica::pose::Frame {
            node: ground,
            slot: None,
        };
        let surface = &self.t.surfaces[&ground];
        let body = surface.place(Walk::who(n), frame, at(from), Quat::IDENTITY);
        let way = self.t.plan(&body.expect("it stands"), ground, at(to));
        way.map(|_| ())
    }

    pub(super) fn at(&self, n: u64) -> [i64; 2] {
        let p = self.r.controller.body(Walk::who(n)).unwrap().pose.position;
        [p.x / 1000, p.z / 1000]
    }

    pub(super) fn says(&self, field: u64) -> bool {
        self.w.field_of(self.gate, field) == Some(Value::Uint(1))
    }

    /// Whether somebody is where the leaf sweeps.
    fn in_the_way(&self) -> bool {
        let c = &self.r.controller;
        let (tree, ground) = (self.w.live.tree(), self.w.ground);
        c.bodies().any(|m| {
            let p = m.pose.position;
            self.leaf.holds(tree, ground, p, 280_000, 1_700_000)
        })
    }

    /// Somebody's `changes` of the gate.
    pub(super) fn change(&mut self, changes: Vec<Change>) {
        let tree = self.w.live.tree();
        let on = match changes.first() {
            Some(Change::Set { node, .. }) => *node,
            _ => self.gate,
        };
        let one = crate::carrier::entry(
            tree,
            on,
            changes,
            self.r.now,
            Cause::World,
            Actor::World,
        );
        self.write(vec![one.unwrap()]);
    }

    /// Its `field` set to `to`.
    pub(super) fn set(&mut self, field: u64, to: u64) {
        self.change(vec![Change::Set {
            node: self.gate,
            field,
            to: Value::Uint(to),
            by: None,
        }]);
    }

    fn write(&mut self, out: Vec<Effect>) {
        for one in out {
            let part = part_of(self.w.live.tree(), &self.w.live.header().clone(), vec![one]);
            let part = part.unwrap();
            self.w.live.apply(&part).unwrap();
            let entries = Arc::clone(&self.w.entries);
            let tree = self.w.live.tree();
            self.turning
                .committed(&entries, tree, &part.effects, self.r.now);
            if let Some(p) = &mut self.passing {
                p.locking.committed(tree, &part.effects);
                p.committed(&part.effects);
            }
        }
    }

    pub(super) fn step(&mut self) {
        self.r.tick(&mut self.t).unwrap();
        let (now, was) = (self.r.now, self.says(OPENS));
        self.turning.expire(now);
        if let Some(p) = &mut self.passing {
            let world = (
                self.w.live.tree(),
                &*self.w.entries,
                &self.turning.drawn[..],
            );
            let acted = |door, field| self.acted && (door, field) == (self.gate, OPENS);
            let out = p.tick(world, &mut self.t, &self.r, &acted, now);
            self.write(out);
        }
        if self.says(OPENS) != was {
            self.turns.push((now, !was));
            assert!(!self.in_the_way(), "it turns through nobody");
        }
        let marked = self.says(F_IN_PASSING);
        assert!(!marked || self.says(OPENS), "a mark on a shut gate");
    }

    /// Until nobody walks, and `more` µs beyond it: how long they walked, `each` tick looked at.
    pub(super) fn go(&mut self, more: i64, mut each: impl FnMut(&Walk)) -> i64 {
        let from = self.r.now;
        let mut last = from;
        while self.r.now - last < more.max(TICK) {
            assert!(self.r.now - from < 60_000_000, "it goes on for ever");
            self.step();
            each(self);
            if (1..9).any(|n| self.r.running(Walk::who(n))) {
                last = self.r.now;
            }
        }
        last - from
    }

    /// Drawn open since its last turn: open, and its leaf no longer turning.
    fn drawn_open(&self) -> bool {
        self.turns
            .last()
            .is_some_and(|(at, open)| *open && self.r.now - at >= OVER)
    }
}

impl W {
    fn field_of(&self, node: Id, field: u64) -> Option<Value> {
        let tree = self.live.tree();
        let n = tree.handle(node).and_then(|h| tree.node(h));
        n.expect("there").fields().get(&field).cloned()
    }
}

/// Whoever is in the gate's way finds it drawn open.
fn never_through_a_leaf(w: &Walk) {
    let open = w.drawn_open();
    assert!(open || !w.in_the_way(), "{:?} at {}", w.turns, w.r.now);
}

/// One Soul, in and out: open before it is there, shut behind it, and it walks as fast as it did.
#[test]
fn it_opens_before_one_is_there_and_shuts_behind() {
    let took = |record: bool| {
        let mut w = Walk::new();
        if !record {
            w.passing = None;
        }
        let mut took = Vec::new();
        for (from, to) in [(BEFORE, MIDDLE), (MIDDLE, OUTSIDE)] {
            w.turns.clear();
            w.send(1, from, to);
            took.push(w.go(4_000_000, |w| {
                if record {
                    never_through_a_leaf(w);
                }
            }));
            let turns: Vec<bool> = w.turns.iter().map(|t| t.1).collect();
            assert_eq!(turns, if record { vec![true, false] } else { vec![] });
            assert!(!w.says(OPENS) && !w.says(F_IN_PASSING));
        }
        took
    };
    assert_eq!(took(true), took(false), "nobody waits at it");
}

/// Two, the second a step behind: one opening, one shutting.
#[test]
fn it_stays_open_between_two_who_are_close() {
    let mut w = Walk::new();
    w.send(1, BEFORE, MIDDLE);
    w.send(2, [BEFORE[0], BEFORE[1] + 1_100], [-61_500, 60_000]);
    w.go(4_000_000, never_through_a_leaf);
    let turns: Vec<bool> = w.turns.iter().map(|t| t.1).collect();
    assert_eq!(turns, [true, false], "{:?}", w.turns);
    let [_, z] = w.at(2);
    assert!(z < 62_000, "the second is in: {z}");
}

/// One that turns back in front of it, once it stands open: it shuts again, and through nobody.
#[test]
fn it_shuts_when_one_turns_back() {
    let mut w = Walk::new();
    w.send(1, BEFORE, MIDDLE);
    while !w.says(OPENS) {
        w.step();
    }
    let [_, z] = w.at(1);
    assert!(z > 65_000, "it is not there yet: {z}");
    w.send(1, BEFORE, BEFORE);
    w.go(4_000_000, never_through_a_leaf);
    let turns: Vec<bool> = w.turns.iter().map(|t| t.1).collect();
    assert_eq!(turns, [true, false], "{:?}", w.turns);
    assert!(!w.says(F_IN_PASSING));
}

/// One that stops where its leaf turns: it stays open for as long as that one stands there, and shuts once it has gone.
#[test]
fn it_never_shuts_on_somebody_in_it() {
    let mut w = Walk::new();
    w.send(1, MIDDLE, [-60_000, 64_950]);
    w.go(8_000_000, never_through_a_leaf);
    assert!(w.in_the_way(), "it stands in it: {:?}", w.at(1));
    assert!(w.says(OPENS) && w.turns.len() == 1, "{:?}", w.turns);
    w.send(1, MIDDLE, OUTSIDE);
    w.go(4_000_000, never_through_a_leaf);
    assert!(!w.says(OPENS) && w.turns.len() == 2, "{:?}", w.turns);
}

/// One that sets out right before it stands there until it is drawn open, and no longer.
#[test]
fn whoever_sets_out_beside_it_waits_for_the_leaf() {
    let mut w = Walk::new();
    // Inside, where the leaf never sweeps.
    w.send(1, [-60_000, 63_100], OUTSIDE);
    let mut went = None;
    w.go(4_000_000, |w| {
        if went.is_none() && w.at(1)[1] > 63_750 {
            went = Some(w.r.now);
            assert!(w.drawn_open(), "{:?} at {}", w.turns, w.r.now);
        }
    });
    let went = went.expect("it goes through");
    assert!(went <= OVER + 10 * TICK, "it stood until {went}");
}

/// What somebody opened stays open, and one shut behind a walker's back is open for the next.
#[test]
fn what_somebody_did_to_it_counts() {
    let mut w = Walk::new();
    w.set(OPENS, 1);
    w.send(1, BEFORE, MIDDLE);
    w.go(4_000_000, |_| ());
    assert!(w.says(OPENS) && w.turns.is_empty(), "it stays open");
    w.set(OPENS, 0);
    w.send(1, MIDDLE, BEFORE);
    w.go(4_000_000, |_| ());
    // Shut by somebody while it stands open in passing: the mark goes too.
    w.send(1, BEFORE, MIDDLE);
    let mut told = false;
    while w.r.running(Walk::who(1)) {
        w.step();
        if !told && w.at(1)[1] < 63_300 {
            told = true;
            assert!(w.says(OPENS));
            w.set(OPENS, 0);
        }
    }
    w.go(4_000_000, |_| ());
    assert!(told && !w.says(OPENS) && !w.says(F_IN_PASSING));
}

/// While it stands open in passing: opened by somebody it stays open, and for as long as an act on it goes on it doesn't
/// shut before that act is done.
#[test]
fn whoever_acts_on_it_has_the_last_word() {
    let mut w = Walk::new();
    w.send(1, BEFORE, MIDDLE);
    while !w.says(OPENS) {
        w.step();
    }
    w.acted = true;
    w.go(6_000_000, never_through_a_leaf);
    assert!(
        w.says(OPENS) && w.says(F_IN_PASSING),
        "it waits for the act"
    );
    let one = crate::carrier::entry(
        w.w.live.tree(),
        w.gate,
        vec![Change::Set {
            node: w.gate,
            field: OPENS,
            to: Value::Uint(1),
            by: None,
        }],
        w.r.now,
        Cause::World,
        Actor::World,
    );
    w.write(vec![one.unwrap()]);
    w.acted = false;
    w.go(6_000_000, never_through_a_leaf);
    assert!(w.says(OPENS) && !w.says(F_IN_PASSING), "it stays open");
    assert_eq!(w.turns.len(), 1, "{:?}", w.turns);
}

/// A world that stops while it stands open in passing shuts it after its next start.
#[test]
fn a_start_shuts_what_stood_open_in_passing() {
    let mut w = Walk::new();
    w.send(1, BEFORE, MIDDLE);
    while !w.says(OPENS) {
        w.step();
    }
    let Walk { w, gate, .. } = w;
    let mut w = Walk::of(w, gate);
    assert!(w.says(OPENS) && w.says(F_IN_PASSING));
    w.go(4_000_000, |_| ());
    assert!(!w.says(OPENS) && !w.says(F_IN_PASSING));
}

/// It turns through nobody: while somebody else stands where its leaf would go it stays shut, and whoever walks goes
/// through after a while.
#[test]
fn it_opens_through_nobody_and_holds_nobody_up() {
    let mut w = Walk::new();
    // One stands in the leaf's way and stays there.
    w.send(2, ASIDE, ASIDE);
    w.go(0, |_| ());
    w.send(1, MIDDLE, [-63_000, 70_000]);
    let took = w.go(4_000_000, |_| ());
    assert!(w.turns.is_empty(), "{:?}", w.turns);
    assert!(w.at(1)[1] > 69_000, "it came through: {:?}", w.at(1));
    // Ten metres at a walk, and the wait.
    assert!(took < 14_000_000 + OVER + PATIENCE, "{took}");
}

/// Four, one behind the other, past somebody who stands where its leaf would go: they lose less than two waits together,
/// not one each.
#[test]
fn a_queue_at_a_leaf_that_cannot_turn_waits_once() {
    let took = |record: bool| {
        let mut w = Walk::new();
        if !record {
            w.passing = None;
        }
        w.send(9, ASIDE, ASIDE);
        w.go(0, |_| ());
        for n in 1..=4 {
            let (row, step) = (1_000 * n as i64, 1_200 * n as i64);
            w.send(n, [-60_000, 63_000 - row], [-64_000 - step, 74_000 - row]);
        }
        let took = w.go(0, |_| ());
        assert!(w.turns.is_empty(), "{:?}", w.turns);
        for n in 1..=4 {
            assert!(w.at(n)[1] > 69_000, "{n} came through: {:?}", w.at(n));
        }
        took
    };
    let (as_before, now) = (took(false), took(true));
    let twice = 2 * (OVER + PATIENCE);
    assert!(now < as_before + twice, "{now} beside {as_before}");
}

/// Somebody on a seat where its leaf would go is in its way as one who stands there is, though the pose of one in a place
/// names the seat and not the ground.
#[test]
fn it_opens_through_nobody_on_a_seat() {
    let mut w = W::new();
    let stool = r#"{"format":"souls-entry/1","kind":"way:stool","owner":"thing","geometry":{"bounds_mm":[300,450,300]}}"#;
    let stool = defined::read(stool.as_bytes(), &|_| false).expect("a stool's record");
    let (kind, stool) = (w.define_as(gate()), w.define_as(stool.bytes));
    let put = |w: &W, n: u64, kind: &str, to: [i64; 2]| {
        let mut op = w.place((n, w.ground), kind, BTreeMap::new());
        if let Op::Place { at, .. } = &mut op {
            at.position = Vec3::new(to[0] * 1000, 0, to[1] * 1000);
        }
        op
    };
    let ops = vec![
        w.lay(&w.hedged, &RING),
        put(&w, 2, &kind, IN_SIDE),
        put(&w, 3, &stool, ASIDE),
    ];
    let made = w.edit(ops).unwrap();
    let (gate, stool) = (made[&2], made[&3]);
    let mut w = Walk::of(w, gate);
    // One sits on it, 0.45 m up.
    let at = Vec3::new(0, 450_000, 0);
    w.r.slot_points = Some(Arc::new(move |_, thing, slot| {
        (thing == stool && slot == 1).then_some(sim::setdown::Given { at, stand: at })
    }));
    let ground = w.w.ground;
    let on = |node, slot| replica::pose::Frame { node, slot };
    let stands = Vec3::new(BEFORE[0] * 1000, 0, BEFORE[1] * 1000);
    let there = w.t.surfaces[&ground]
        .place(Walk::who(9), on(ground, None), stands, Quat::IDENTITY)
        .expect("it stands");
    w.r.add_body(walker(), there).unwrap();
    // As the world seats a body: handed into the place, no more among those that walk.
    let c = &mut w.r.controller;
    let sit = replica::bodies::SkillShape {
        name: Name::new("way:sit").unwrap(),
        claims: vec![replica::bodies::Want::All(Class::Locomotion)],
        blocks: vec![],
        cancelled_by: vec![],
    };
    let driver = c.claim(Walk::who(9), &sit).unwrap();
    c.slot_in(Walk::who(9), driver, on(stool, Some(1)), 0)
        .unwrap();
    w.send(1, MIDDLE, [-63_000, 70_000]);
    w.go(4_000_000, |_| ());
    assert!(w.turns.is_empty(), "{:?}", w.turns);
    assert!(w.at(1)[1] > 69_000, "it came through: {:?}", w.at(1));
}

/// Its entry is read once for all who are on the way to it, however far off, and let go when nobody is.
#[test]
fn its_entry_is_kept_while_somebody_is_on_the_way() {
    let mut w = Walk::new();
    let held = |w: &Walk| w.passing.as_ref().map(Passing::held);
    w.step();
    assert_eq!(held(&w), Some(0));
    w.send(1, [-60_000, 90_000], MIDDLE);
    for _ in 0..40 {
        w.step();
    }
    assert!(w.turns.is_empty(), "26 m off: {:?}", w.at(1));
    assert_eq!(held(&w), Some(1));
    w.go(4_000_000, never_through_a_leaf);
    assert_eq!(held(&w), Some(0));
}

/// Taken away while it stands open in passing and brought back by an undo, as it was: it shuts.
#[test]
fn one_that_an_undo_brings_back_open_shuts() {
    let mut w = Walk::new();
    w.send(1, BEFORE, MIDDLE);
    while !w.says(OPENS) {
        w.step();
    }
    let now = w.r.now;
    let Walk {
        mut w,
        gate,
        passing,
        ..
    } = w;
    let mut passing = passing.unwrap();
    w.edit(vec![Op::Remove {
        node: Ref::Node(gate),
    }])
    .unwrap();
    // The world's map says anew where its doorways are at each edit of them.
    let mut t = w.town();
    t.versions.bump([&gate]);
    let world = (w.live.tree(), &*w.entries, &[][..]);
    let out = passing.tick(world, &mut t, &Runner::new(TICK), &|_, _| false, now + TICK);
    assert!(out.is_empty(), "nothing is said of what is gone");
    w.undo(false);
    let mut w = Walk::of(w, gate);
    assert!(w.says(OPENS) && w.says(F_IN_PASSING), "as it was");
    w.passing = Some(passing);
    w.r.now = now + 2 * TICK;
    w.t.versions.bump([&gate, &gate]);
    w.go(4_000_000, |_| ());
    assert!(!w.says(OPENS) && !w.says(F_IN_PASSING));
}

/// Somebody stands where its leaf would go for as long as it takes: only the first who comes waits at it.
#[test]
fn only_the_first_waits_at_a_leaf_that_is_held() {
    let took = |record: bool| {
        let mut w = Walk::new();
        if !record {
            w.passing = None;
        }
        w.send(9, ASIDE, ASIDE);
        w.go(0, |_| ());
        [1, 2].map(|n| {
            w.send(n, MIDDLE, [-63_000 - 2_000 * n as i64, 70_000]);
            let took = w.go(5_000_000, |_| ());
            assert!(w.at(n)[1] > 69_000, "{n} came through: {:?}", w.at(n));
            took
        })
    };
    let (as_before, now) = (took(false), took(true));
    assert!(now[0] > as_before[0], "the first waits");
    assert_eq!(now[1], as_before[1], "the second doesn't");
}

/// Whoever sets out beside it in the very tick it shuts waits for the leaf as at any other time.
#[test]
fn nobody_slips_through_as_it_shuts() {
    let mut w = Walk::new();
    w.send(1, BEFORE, MIDDLE);
    while w.turns.len() < 2 {
        w.step();
    }
    assert!(!w.says(OPENS));
    let ready = w.t.doors.ready.as_ref().expect("a served world's");
    assert!(!ready.contains_key(&w.gate), "nobody may go through it now");
    w.send(2, [-60_000, 63_100], OUTSIDE);
    let mut went = false;
    w.go(4_000_000, |w| {
        if !went && w.at(2)[1] > 63_750 {
            went = true;
            assert!(w.drawn_open(), "{:?} at {}", w.turns, w.r.now);
        }
    });
    assert!(went, "it goes through");
}
