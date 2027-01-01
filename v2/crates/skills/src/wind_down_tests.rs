//! B16 (#2751): one body through Owned, Wander, Zombie and Asleep in a world with short times, woken by its agent;
//! the records name the world and rebuild the rule; a sleeping body is on no due list. `cargo test -p skills wind_down`.

use std::cell::RefCell;
use std::collections::BTreeMap;

use super::*;
use replica::ids::Scope;

const SHORT: Knobs = Knobs {
    wander: 10 * S,
    zombie: 6 * S,
    leg_min: S,
    leg_max: 2 * S,
    bound: 40 * S,
    leg_min_um: 5 * M,
    leg_max_um: 15 * M,
    spot_gap_um: 3 * M,
    spot_search_um: 80 * M,
};

/// A town: buildings fill the square 40 m across round the centre; the rest is open dry ground. Walks go at 1.4 m/s.
#[derive(Default)]
struct Town {
    at: RefCell<BTreeMap<Id, [i64; 2]>>,
    /// Each walk's end and arrival time.
    walks: RefCell<BTreeMap<Id, ([i64; 2], Micros)>>,
    held: Vec<Id>,
    /// Who lies in a bed, each at its [`Town::at`].
    beds: RefCell<Vec<Id>>,
    now: RefCell<Micros>,
    /// Ground others work on (#11441): the middle of a circle and its radius.
    site: RefCell<Option<([i64; 2], i64)>>,
    /// No way leads off it.
    shut: bool,
    /// How often a way off it was looked for.
    looked: RefCell<Vec<Micros>>,
}

impl Town {
    fn on_site(&self, p: [i64; 2]) -> bool {
        let site = *self.site.borrow();
        site.is_some_and(|(m, r)| d2(p, m) < i128::from(r) * i128::from(r))
    }
}

impl Ground for Town {
    fn at(&self, body: Id) -> Option<[i64; 2]> {
        // In a bed it is not on the ground.
        (!self.abed(body)).then(|| self.at.borrow().get(&body).copied())?
    }
    fn abed(&self, body: Id) -> bool {
        self.beds.borrow().contains(&body)
    }
    fn held(&self, body: Id) -> bool {
        self.held.contains(&body)
    }
    fn walking(&self, body: Id) -> bool {
        self.walks.borrow().contains_key(&body)
    }
    fn aboard(&self, _: Id) -> bool {
        false
    }
    fn clear(&self, p: [i64; 2], lying: bool) -> bool {
        !(lying && self.on_site(p))
    }
    fn kept(&self, body: Id) -> bool {
        let at = self.at.borrow().get(&body).copied();
        at.is_some_and(|p| self.on_site(p))
    }
    fn leads(&self, _: Id, _: [i64; 2]) -> bool {
        let now = *self.now.borrow();
        let mut looked = self.looked.borrow_mut();
        if looked.last() != Some(&now) {
            looked.push(now);
        }
        !self.shut
    }
    fn outdoors(&self, p: [i64; 2]) -> bool {
        p[0].abs() > 20 * M || p[1].abs() > 20 * M
    }
    fn centre(&self) -> [i64; 2] {
        [0, 0]
    }
}

impl Town {
    fn tick(&self, now: Micros) {
        *self.now.borrow_mut() = now;
        let done: Vec<(Id, [i64; 2])> = self
            .walks
            .borrow()
            .iter()
            .filter(|(_, (_, t))| *t <= now)
            .map(|(b, (p, _))| (*b, *p))
            .collect();
        for (b, p) in done {
            self.walks.borrow_mut().remove(&b);
            self.at.borrow_mut().insert(b, p);
        }
    }
    fn apply(&self, o: &Order) {
        let now = *self.now.borrow();
        for d in &o.what {
            match d {
                Do::Walk(p) => {
                    let from = self.at(o.body).unwrap();
                    let um = i64::try_from(d2(from, *p).isqrt()).unwrap();
                    self.walks
                        .borrow_mut()
                        .insert(o.body, (*p, now + um * S / 1_400_000));
                }
                Do::Stop => {
                    self.walks.borrow_mut().remove(&o.body);
                }
                Do::Stand => self.beds.borrow_mut().retain(|b| *b != o.body),
                Do::Lie => {}
            }
        }
    }
}

fn soul(n: u64) -> Id {
    Id::new(Scope([7; 16]), n).unwrap()
}

/// Runs the rule tick by tick (50 ms) from `from` to `to`, applying its orders: the words seen, in order, and the
/// records written.
fn run(w: &mut WindDown, t: &Town, from: Micros, to: Micros) -> (Vec<&'static str>, Vec<Effect>) {
    let (mut words, mut records) = (Vec::new(), Vec::new());
    let mut now = from;
    while now <= to {
        t.tick(now);
        for o in w.step(now, t) {
            t.apply(&o);
            records.push(record(
                &o,
                w.state(o.body).unwrap(),
                now,
                records.len() as u64,
            ));
        }
        for b in t.at.borrow().keys() {
            let word = w.word(*b).unwrap().as_str();
            if words.last() != Some(&word) {
                words.push(word);
            }
        }
        now += S / 20;
    }
    (words, records)
}

#[test]
fn a1_a3_a4_silent_soul_wanders_walks_out_lies_down_and_sleeps() {
    let (b, t) = (soul(1), Town::default());
    t.at.borrow_mut().insert(b, [5 * M, 2 * M]);
    let mut w = WindDown::new(SHORT);
    w.add(b, 0);
    let (words, records) = run(&mut w, &t, 0, 60 * S);
    assert_eq!(words, ["awake", "idle", "zombie", "asleep"]);
    // Wander began at the stated silence.
    assert_eq!(w.state(b).unwrap().wander, Some(SHORT.wander));
    // It lies at its spot, outside the built area and farther out than it began.
    let s = *w.state(b).unwrap();
    let at = t.at(b).unwrap();
    assert_eq!(s.spot, Some(at));
    assert!(t.outdoors(at), "{at:?}");
    assert!(d2(at, [0, 0]) > d2([5 * M, 2 * M], [0, 0]));
    // A3: every record's cause and actor are the world; the phases in order.
    assert!(
        records
            .iter()
            .all(|e| e.envelope.actor == Actor::World && e.envelope.cause == Cause::World)
    );
    let phases: Vec<Phase> = records.iter().map(read_phase).collect();
    assert_eq!(phases.first(), Some(&Phase::Wander));
    assert!(phases.contains(&Phase::Leg) && phases.contains(&Phase::Zombie));
    assert_eq!(phases.last(), Some(&Phase::Asleep));
    // A4: asleep, the body is on no due list; stepping a long while issues nothing.
    assert_eq!(w.next(), None);
    assert!(run(&mut w, &t, 60 * S, 120 * S).1.is_empty());
}

fn read_phase(e: &Effect) -> Phase {
    match e.events.as_ref().unwrap()[0].fields.get(&1) {
        Some(Value::Uint(n)) => Phase::from_code(*n).unwrap(),
        _ => panic!("no phase"),
    }
}

/// #11972: one sent to bed is there in the morning, asleep since its hour was over, and nothing was asked of its body; one
/// beside it who stands goes its way out of town as ever. A restart finds both so, and an act wakes the one in the bed.
#[test]
fn i11972_who_lies_in_a_bed_sleeps_there_and_one_who_stands_walks_out() {
    let (lies, stands, t) = (soul(1), soul(2), Town::default());
    for b in [lies, stands] {
        t.at.borrow_mut().insert(b, [5 * M, 2 * M]);
    }
    t.beds.borrow_mut().push(lies);
    let mut w = WindDown::new(SHORT);
    w.add(lies, 0);
    w.add(stands, 0);
    let (_, records) = run(&mut w, &t, 0, 60 * S);
    let of = |b: Id| -> Vec<(Phase, Micros)> {
        let its = records.iter().filter(|e| e.envelope.node == b);
        its.map(|e| (read_phase(e), e.envelope.at)).collect()
    };
    assert_eq!(
        of(lies),
        [(Phase::Asleep, SHORT.wander)],
        "once, at its hour"
    );
    assert!(t.abed(lies));
    assert_eq!(w.word(lies), Some(Word::Asleep));
    assert_eq!(of(stands).first(), Some(&(Phase::Wander, SHORT.wander)));
    assert!(of(stands).len() > 2, "{:?}", of(stands));
    assert!(t.outdoors(t.at(stands).unwrap()), "it walked out");
    assert_eq!(w.next(), None, "nothing is due for either");
    let mut again = WindDown::new(SHORT);
    again.resume(&records, Some, [lies, stands], 61 * S);
    assert_eq!(again.state(lies), w.state(lies));
    assert_eq!(again.next(), None);
    assert!(again.acted(lies, 70 * S).is_some(), "it was asleep");
    assert_eq!(again.word(lies), Some(Word::Awake));
    // Silent again, it sleeps again where it lies.
    let (words, _) = run(&mut again, &t, 70 * S, 81 * S);
    assert_eq!(words.last(), Some(&"asleep"));
    assert!(t.abed(lies));
}

/// #11972: an hour that ran out while the world was down: whoever lies in a bed is asleep there at the rule's next look.
#[test]
fn i11972_one_whose_hour_ran_out_while_the_world_was_down_stays_in_bed() {
    let (b, t) = (soul(1), Town::default());
    t.at.borrow_mut().insert(b, [5 * M, 2 * M]);
    t.beds.borrow_mut().push(b);
    for start in [SHORT.wander + S, SHORT.wander + SHORT.zombie + S, 90 * S] {
        let mut w = WindDown::new(SHORT);
        w.resume_since(&[], Some, [b], start, 0, &BTreeMap::new());
        run(&mut w, &t, start, start + 10 * S);
        assert!(t.abed(b), "started at {start}");
        assert_eq!(w.word(b), Some(Word::Asleep), "started at {start}");
    }
}

/// #11972: one asleep in a bed who is got up, not by its agent, winds down from then on like anybody else. On ground others
/// work on nobody sleeps on in a bed either.
#[test]
fn i11972_got_up_or_on_ground_others_work_on_it_winds_down_as_anybody() {
    let (b, t) = (soul(1), Town::default());
    t.at.borrow_mut().insert(b, [5 * M, 2 * M]);
    t.beds.borrow_mut().push(b);
    let mut w = WindDown::new(SHORT);
    w.add(b, 0);
    run(&mut w, &t, 0, 20 * S);
    assert_eq!(w.word(b), Some(Word::Asleep));
    t.beds.borrow_mut().clear();
    w.got_up(b, 20 * S);
    let (words, _) = run(&mut w, &t, 20 * S, 80 * S);
    assert_eq!(words, ["idle", "zombie", "asleep"]);
    assert!(t.outdoors(t.at(b).unwrap()));
    w.acted(b, 80 * S);
    w.got_up(b, 81 * S);
    assert_eq!(w.state(b).unwrap().last, 80 * S, "awake: nothing changes");

    let t = Town {
        site: RefCell::new(Some(([0, 0], 12 * M))),
        ..Town::default()
    };
    t.at.borrow_mut().insert(b, [5 * M, 2 * M]);
    t.beds.borrow_mut().push(b);
    let mut w = WindDown::new(SHORT);
    w.add(b, 0);
    run(&mut w, &t, 0, 60 * S);
    assert!(!t.abed(b) && !t.on_site(t.at(b).unwrap()));
}

#[test]
fn a2_next_agent_act_wakes_it_on_that_tick() {
    let (b, t) = (soul(2), Town::default());
    t.at.borrow_mut().insert(b, [-8 * M, 0]);
    let mut w = WindDown::new(SHORT);
    w.add(b, 0);
    run(&mut w, &t, 0, 60 * S);
    assert_eq!(w.word(b), Some(Word::Asleep));
    let woken = w.acted(b, 61 * S).expect("it was held");
    assert!(woken.slept);
    assert_eq!(w.word(b), Some(Word::Awake));
    assert_eq!(w.next(), Some(61 * S + SHORT.wander));
    // An act of a Soul the rule does not hold wakes nothing.
    assert_eq!(w.acted(b, 62 * S), None);
}

#[test]
fn a_body_something_else_holds_is_never_moved() {
    let b = soul(3);
    let t = Town {
        held: vec![b],
        ..Town::default()
    };
    t.at.borrow_mut().insert(b, [0, 30 * M]);
    let mut w = WindDown::new(SHORT);
    w.add(b, 0);
    let (words, records) = run(&mut w, &t, 0, 60 * S);
    assert_eq!(words, ["awake"]);
    assert!(records.is_empty());
}

#[test]
fn records_rebuild_the_rule_after_a_restart() {
    let (b, t) = (soul(4), Town::default());
    t.at.borrow_mut().insert(b, [3 * M, -4 * M]);
    let mut w = WindDown::new(SHORT);
    w.add(b, 0);
    let (_, records) = run(&mut w, &t, 0, 60 * S);
    let mut again = WindDown::new(SHORT);
    again.resume(&records, |_| None, [b], 70 * S);
    assert_eq!(again.state(b), w.state(b));
    assert_eq!(again.next(), None);
    // A Soul's entry after it fell asleep (a reflex's, #3764) does not wake it: only the woken record does.
    let soul_act = Effect {
        envelope: Envelope {
            actor: Actor::Soul(b),
            at: 65 * S,
            ..records[0].envelope
        },
        ..records[0].clone()
    };
    let mut later = WindDown::new(SHORT);
    later.resume(records.iter().chain([&soul_act]), Some, [b], 70 * S);
    assert_eq!(later.word(b), Some(Word::Asleep));
    let woken = record(
        &Order {
            body: b,
            phase: Phase::Woken,
            what: Vec::new(),
        },
        &State::owned(66 * S),
        66 * S,
        0,
    );
    let mut woke = WindDown::new(SHORT);
    woke.resume(records.iter().chain([&soul_act, &woken]), Some, [b], 70 * S);
    assert_eq!(woke.word(b), Some(Word::Awake));
    assert_eq!(woke.next(), Some(66 * S + SHORT.wander));
}

/// Something done in what a body takes part in: it is silent from then, and stays where it is until its hour after that is
/// over. Then it wanders before it lies down, like anybody.
#[test]
fn one_who_takes_part_is_silent_from_the_last_thing_done_in_it() {
    let (b, t) = (soul(41), Town::default());
    t.at.borrow_mut().insert(b, [0, 30 * M]);
    let mut w = WindDown::new(SHORT);
    w.add(b, 0);
    for s in [8, 16, 24] {
        let (words, records) = run(&mut w, &t, (s - 8) * S, s * S - 1);
        assert_eq!((words, records.len()), (vec!["awake"], 0), "before {s} s");
        assert!(!w.took_part(b, s * S), "it was awake");
    }
    assert_eq!(w.next(), Some(24 * S + SHORT.wander));
    // An older moment, or the same again, changes nothing.
    assert!(!w.took_part(b, 20 * S) && !w.took_part(b, 24 * S));
    assert_eq!(w.next(), Some(24 * S + SHORT.wander));
    let (words, _) = run(&mut w, &t, 24 * S, 90 * S);
    assert_eq!(words[..2], ["awake", "idle"]);
    assert_eq!(words.last(), Some(&"asleep"));
}

/// One who wanders by the rule is let go when something is done in what it takes part in; one asleep sleeps on.
#[test]
fn one_who_wanders_is_let_go_for_what_goes_on_and_a_sleeper_is_not() {
    let (b, t) = (soul(42), Town::default());
    t.at.borrow_mut().insert(b, [0, 30 * M]);
    let mut w = WindDown::new(SHORT);
    w.add(b, 0);
    run(&mut w, &t, 0, SHORT.wander + S);
    assert_eq!(w.word(b), Some(Word::Idle));
    let at = SHORT.wander + 2 * S;
    assert!(w.took_part(b, at), "it is let go");
    assert_eq!(w.word(b), Some(Word::Awake));
    assert_eq!(w.next(), Some(at + SHORT.wander));
    run(&mut w, &t, at, at + 80 * S);
    assert_eq!(w.word(b), Some(Word::Asleep));
    assert!(!w.took_part(b, at + 81 * S), "it sleeps on");
    assert_eq!((w.word(b), w.next()), (Some(Word::Asleep), None));
}

/// A restart, from the log or from a checkpoint, knows when something was last done in what a body takes part in: its hour
/// runs from then, and no restart begins it again.
#[test]
fn a_restart_keeps_since_when_one_who_takes_part_is_silent() {
    let (b, t) = (soul(43), Town::default());
    t.at.borrow_mut().insert(b, [0, 30 * M]);
    let mut w = WindDown::new(SHORT);
    w.add(b, 0);
    let done = 7 * S;
    w.took_part(b, done);
    let due = Some(done + SHORT.wander);
    let mut carried = vec![WindDown::born(b, 0)];
    carried.extend([3 * S, done].map(|at| part_taken(b, at)));
    for now in [9 * S, 12 * S, 15 * S] {
        let mut again = WindDown::new(SHORT);
        again.resume(&carried, |_| None, [b], now);
        assert_eq!((again.word(b), again.next()), (Some(Word::Awake), due));
        carried = again.carried();
    }
    // Its hour ran out while the world was down: it wanders from that hour on.
    let mut late = WindDown::new(SHORT);
    late.resume(&carried, |_| None, [b], done + SHORT.wander + S);
    let wander = late.state(b).and_then(|s| s.wander);
    assert_eq!(wander, due);
    // Done after it had begun to wander, and the world stopped before it wrote that it let go of it.
    let (_, mut records) = run(&mut w, &t, done, done + SHORT.wander + S);
    let after = done + SHORT.wander + 2 * S;
    records.push(part_taken(b, after));
    let mut let_go = WindDown::new(SHORT);
    let_go.resume(&records, |_| None, [b], after + S);
    assert_eq!(let_go.word(b), Some(Word::Awake));
    assert_eq!(let_go.next(), Some(after + SHORT.wander));
}

/// S6 (0.133): a restart from a checkpoint mid-countdown, with no record of the rule since: the carried states rebuild
/// it, and every body's due time is the one it had. Without them a body that never acted was taken as new at the
/// restart and its countdown began again.
#[test]
fn a_restart_from_a_checkpoint_mid_countdown_keeps_every_due_time() {
    let (owned, wandering, asleep) = (soul(21), soul(22), soul(23));
    let t = Town::default();
    let mut w = WindDown::new(SHORT);
    t.at.borrow_mut().insert(asleep, [30 * M, 0]);
    w.add(asleep, 0);
    run(&mut w, &t, 0, 50 * S);
    t.at.borrow_mut().insert(wandering, [40 * M, 0]);
    w.add(wandering, 50 * S);
    run(&mut w, &t, 50 * S, 61 * S);
    t.at.borrow_mut().insert(owned, [50 * M, 0]);
    w.add(owned, 61 * S);
    run(&mut w, &t, 61 * S, 62 * S);
    assert_eq!(
        [owned, wandering, asleep].map(|b| w.word(b)),
        [Some(Word::Awake), Some(Word::Idle), Some(Word::Asleep)]
    );
    // The checkpoint, mid-countdown: one Owned (due at 71 s), one wandering, one asleep (on no list).
    let carried = w.carried();
    let before: Vec<_> = [owned, wandering, asleep]
        .iter()
        .map(|b| (w.state(*b).copied(), w.word(*b)))
        .collect();
    let due = w.next();
    assert!(due.is_some());
    // Restarted at 63 s from the checkpoint alone.
    let mut again = WindDown::new(SHORT);
    again.resume(&carried, |_| None, [owned, wandering, asleep], 63 * S);
    let after: Vec<_> = [owned, wandering, asleep]
        .iter()
        .map(|b| (again.state(*b).copied(), again.word(*b)))
        .collect();
    assert_eq!(after, before);
    assert_eq!(again.next(), due);
    // Without the carry the owned body's hour began again at the restart.
    let mut lost = WindDown::new(SHORT);
    lost.resume(&[], |_| None, [owned], 63 * S);
    assert_eq!(lost.next(), Some(63 * S + SHORT.wander));
}

/// S6: a restart counts a body no record names from when the world first counted it (`since`, earlier than now), or
/// from its birth when that came later, never from the restart.
#[test]
fn a_body_no_record_names_is_counted_from_the_first_start_or_its_later_birth() {
    let (old, newborn, early) = (soul(31), soul(32), soul(33));
    let (since, now) = (100 * S, 105 * S);
    let born = BTreeMap::from([(newborn, 103 * S), (early, 50 * S)]);
    let mut w = WindDown::new(SHORT);
    w.resume_since(&[], |_| None, [old, newborn, early], now, since, &born);
    assert_eq!(w.state(old).map(|s| s.last), Some(since));
    assert_eq!(
        w.state(newborn).map(|s| s.last),
        Some(103 * S),
        "born after the first start"
    );
    assert_eq!(
        w.state(early).map(|s| s.last),
        Some(since),
        "born before it: from the first start"
    );
    assert_eq!(w.next(), Some(since + SHORT.wander));
    // The record a start's checkpoint carries for the newborn rebuilds the same state.
    let mut again = WindDown::new(SHORT);
    again.resume_since(
        &[WindDown::born(newborn, 103 * S)],
        |_| None,
        [newborn],
        now,
        since,
        &BTreeMap::new(),
    );
    assert_eq!(again.state(newborn), w.state(newborn));
    // Restarted long after: the hour passed while down, so it is wandering from its hour, not from the restart.
    let mut late = WindDown::new(SHORT);
    late.resume_since(
        &[],
        |_| None,
        [old],
        since + 3 * SHORT.wander,
        since,
        &BTreeMap::new(),
    );
    assert_eq!(
        late.state(old).and_then(|s| s.wander),
        Some(since + SHORT.wander)
    );
}

#[test]
fn choices_are_the_same_every_run_and_spots_keep_apart() {
    let go = || {
        let t = Town::default();
        let mut w = WindDown::new(SHORT);
        for n in 10..14 {
            t.at.borrow_mut().insert(soul(n), [25 * M, 0]);
            w.add(soul(n), 0);
        }
        run(&mut w, &t, 0, 60 * S);
        (10..14)
            .map(|n| w.state(soul(n)).unwrap().spot.unwrap())
            .collect::<Vec<_>>()
    };
    let spots = go();
    assert_eq!(spots, go());
    for (i, a) in spots.iter().enumerate() {
        for c in &spots[i + 1..] {
            assert!(
                d2(*a, *c) >= i128::from(3 * M) * i128::from(3 * M),
                "{a:?} {c:?}"
            );
        }
    }
}

/// Its walk out comes before any leg, so it is where it was put.
const NO_LEGS: Knobs = Knobs {
    zombie: S / 2,
    leg_min: 5 * S,
    leg_max: 6 * S,
    ..SHORT
};

/// #11441: a body whose time to sleep comes on ground others work on walks off it and lies down beside it, never on it.
#[test]
fn i11441_nobody_lies_down_on_ground_others_work_on() {
    let (b, t) = (soul(41), Town::default());
    let middle = [40 * M, 0];
    t.at.borrow_mut().insert(b, middle);
    *t.site.borrow_mut() = Some((middle, 30 * M));
    let mut w = WindDown::new(NO_LEGS);
    w.add(b, 0);
    let (words, records) = run(&mut w, &t, 0, 120 * S);
    assert_eq!(words, ["awake", "idle", "zombie", "asleep"]);
    let at = t.at(b).unwrap();
    assert!(!t.on_site(at) && t.outdoors(at), "{at:?}");
    assert_eq!(w.state(b).unwrap().spot, Some(at));
    assert_eq!(records.last().map(read_phase), Some(Phase::Asleep));
}

/// #11441: with no way off that ground it stays standing past its bound, over a restart too. It looks again `leg_min`
/// later (and once at the restart), not at every step; and once the ground is free it lies down where it stands.
#[test]
fn i11441_with_no_way_off_it_stays_standing_and_lies_down_once_the_ground_is_free() {
    let b = soul(42);
    let t = Town {
        shut: true,
        ..Town::default()
    };
    let middle = [40 * M, 0];
    t.at.borrow_mut().insert(b, middle);
    *t.site.borrow_mut() = Some((middle, 30 * M));
    let mut w = WindDown::new(NO_LEGS);
    w.add(b, 0);
    let (words, records) = run(&mut w, &t, 0, 120 * S);
    assert_eq!(words, ["awake", "idle", "zombie"]);
    let zombie = |r: &&Effect| read_phase(r) == Phase::Zombie;
    assert_eq!(records.iter().filter(zombie).count(), 1, "said once");
    // Started again from its records: it stands as before.
    let mut again = WindDown::new(NO_LEGS);
    again.resume(&records, |_| None, [b], 121 * S);
    let (words, more) = run(&mut again, &t, 121 * S, 240 * S);
    assert_eq!(words, ["zombie"]);
    assert!(more.is_empty(), "{more:?}");
    let looked = t.looked.borrow().clone();
    assert!(looked.len() > 2, "{looked:?}");
    assert!(
        looked
            .windows(2)
            .all(|p| p[1] - p[0] >= NO_LEGS.leg_min || p[1] == 121 * S),
        "{looked:?}"
    );
    // The build is over.
    *t.site.borrow_mut() = None;
    again.look_again(240 * S);
    let (words, _) = run(&mut again, &t, 240 * S, 250 * S);
    assert_eq!(words.last(), Some(&"asleep"));
    assert_eq!(t.at(b), Some(middle), "where it stood");
}
