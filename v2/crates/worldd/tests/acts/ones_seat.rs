//! #11308: a body's own seat is no obstacle to taking part in a thing it already reaches from there. A Soul seated on a
//! bench by a band, on a chair at a table where a panel talks, or on a low wall (a thing of a creator's, no furniture)
//! joins as a listener and stays where it sits. A seat too far off, or turned away from the thing, is left for a
//! nearer free one, as ever; asked for by name, or with no other free, it is refused with what is wrong with it.
//!
//! `cargo test -p worldd --test acts ones_seat -- --nocapture`.
use super::*;

pub(super) const BAND: &str = "eden:band";
pub(super) const TABLE: &str = "eden:panel_table";
pub(super) const CHAIR: &str = "eden:chair";
pub(super) const WALL: &str = "test:low_wall";
/// A low wall one may sit on: nothing but a place and the act of sitting there.
pub(super) const WALL_ENTRY: &str = r#"{
  "format": "souls-entry/1",
  "kind": "test:low_wall",
  "owner": "thing",
  "points": { "foot": { "role": "stand", "at_mm": [0, 0, 554], "yaw_mdeg": 180000 } },
  "slots": { "top": { "admits": "body", "posture": "sit", "most": 1, "at_mm": [0, 450, 0], "stand": "foot" } },
  "geometry": { "bounds_mm": [3000, 450, 300] },
  "forms": {
    "sit": {
      "who": "anyone",
      "starts": "act",
      "needs": [{ "need": "slot_free", "slot": "top" }],
      "steps": [{ "step": "walk_to", "point": "top" }, { "step": "sit", "slot": "top" }],
      "effects": [{ "change": "reparent", "what": "actor", "into": "top", "event": "sat_down" }]
    }
  }
}"#;

pub(super) const READING: &str = "test:reading";
/// A reading one may take part in two ways at once, both from a seat about it: as a listener and as one who takes notes.
pub(super) const READING_ENTRY: &str = r#"{
  "format": "souls-entry/1",
  "kind": "test:reading",
  "owner": "thing",
  "links": {
    "listener": { "n": 1, "from": "body", "most": 60, "audience": { "rule": "everyone" } },
    "noting_listener": { "n": 2, "from": "body", "most": 60, "audience": { "rule": "everyone" } }
  },
  "geometry": { "bounds_mm": [300, 1200, 300] },
  "roles": {
    "listener": { "need": "optional", "places": { "in": "here", "posture": "sit", "within_mm": 12000 } },
    "noting_listener": { "need": "optional", "places": { "in": "here", "posture": "sit", "within_mm": 12000 } }
  },
  "forms": {
    "join_listener": {
      "who": "anyone",
      "starts": "act",
      "takes": { "seat": { "type": "slot", "select": { "of": "free_slots", "in": "parent", "anchor": "this", "order": "nearest", "rank": 1 } } },
      "needs": [{ "need": "slot_free", "slot": { "arg": "seat" } }],
      "steps": [{ "step": "walk_to", "point": { "arg": "seat" } }, { "step": "sit", "slot": { "arg": "seat" } }],
      "effects": [
        { "change": "link", "link": "listener", "from": "actor", "event": "sat_in_to_listen" },
        { "change": "reparent", "what": "actor", "into": { "arg": "seat" }, "event": "sat_down" }
      ]
    },
    "join_noting_listener": {
      "who": "anyone",
      "starts": "act",
      "takes": { "seat": { "type": "slot", "select": { "of": "free_slots", "in": "parent", "anchor": "this", "order": "nearest", "rank": 1 } } },
      "needs": [{ "need": "slot_free", "slot": { "arg": "seat" } }],
      "steps": [{ "step": "walk_to", "point": { "arg": "seat" } }, { "step": "sit", "slot": { "arg": "seat" } }],
      "effects": [
        { "change": "link", "link": "noting_listener", "from": "actor", "event": "sat_in_to_note" },
        { "change": "reparent", "what": "actor", "into": { "arg": "seat" }, "event": "sat_down" }
      ]
    }
  }
}"#;

fn band() -> Id {
    id(120)
}
fn table() -> Id {
    id(121)
}
/// 5 m before the band, turned to it.
fn bench() -> Id {
    id(122)
}
/// 4 m before the table, turned to it.
fn chair() -> Id {
    id(123)
}
/// 9 m from the band, turned its way.
fn wall() -> Id {
    id(124)
}
/// 14 m from the band: beyond its listeners' 12 m.
fn far_bench() -> Id {
    id(125)
}
/// 7 m behind the band, turned away from it: the bench is nearer.
fn turned_chair() -> Id {
    id(126)
}

/// 6.4 m from the band, turned its way, on a course of its own (as a boat is), at its first stop for an hour.
fn ferry() -> Id {
    id(127)
}

/// 4.5 m before the chair, a little to its side.
fn reading() -> Id {
    id(128)
}

/// The fields of thing `n`: the ferry's course.
pub(super) fn fields(n: Id) -> BTreeMap<u64, Value> {
    use replica::schedule::course::{Course, Shape, Station};
    if n != ferry() {
        return BTreeMap::new();
    }
    let stop = |at, dwell| Station { at, dwell };
    let course = Course {
        stations: vec![stop(by(-4, 19), 3_600_000_000), stop(by(-4, 60), 0)],
        shape: Shape::Once,
        speed: 1_000_000,
        t0: 0,
        within: 3_700_000_000,
        going: Default::default(),
    };
    BTreeMap::from([(replica::schedule::F_COURSE, course.to_value())])
}

/// `x` and `z` m from the first walker, north of the lectures.
fn by(x: i64, z: i64) -> Vec3 {
    Vec3::new(at1().x + x * 1_000_000, 0, at1().z + z * 1_000_000)
}

pub(super) fn things() -> [(Id, &'static str, Vec3); 9] {
    [
        (band(), BAND, by(0, 24)),
        (table(), TABLE, by(8, 24)),
        (bench(), BENCH, by(0, 19)),
        (chair(), CHAIR, by(8, 20)),
        (wall(), WALL, by(-8, 20)),
        (far_bench(), BENCH, by(-14, 23)),
        (turned_chair(), CHAIR, by(0, 31)),
        (ferry(), BENCH, by(-4, 19)),
        (reading(), READING, by(10, 24)),
    ]
}

/// Their seats, by thing, slot and where each is, as their entries have them: all turned as their things, toward +z.
pub(super) fn seats() -> Vec<(Id, u64, Vec3)> {
    let on = |(n, _, at): (Id, &str, Vec3), slot, dx: i64, h: i64| {
        (n, slot, Vec3::new(at.x + dx, h, at.z + 20_000))
    };
    let t = things();
    vec![
        on(t[2], 1, -400_000, 465_000),
        on(t[2], 2, 400_000, 465_000),
        on(t[3], 1, 0, 470_000),
        on(t[4], 1, 0, 450_000),
        on(t[5], 1, -400_000, 465_000),
        on(t[5], 2, 400_000, 465_000),
        on(t[6], 1, 0, 470_000),
        on(t[7], 1, -400_000, 465_000),
        on(t[7], 2, 400_000, 465_000),
    ]
}

/// A hall world whose first Soul acts, one act after another.
struct Hall {
    world: answers::World,
    store: Mem,
    initial: Replica,
    t: i64,
    sent: u64,
}

impl Hall {
    fn new(tag: &str) -> Self {
        let (world, store, initial, _) = hall_gone(tag, true, Mem::default(), 600_000_000, None);
        Self {
            world,
            store,
            initial,
            t: 0,
            sent: 0,
        }
    }

    /// The same world stopped and started again from its log.
    fn again(self, tag: &str) -> Self {
        self.world.stop();
        let (world, store, _, _) = hall_gone(tag, true, self.store, 600_000_000, None);
        let (_, t, _) = run_to(&world, 0, None);
        let (_, t, _) = run_to(&world, t + 20, None);
        Self {
            world,
            store,
            initial: self.initial,
            t,
            sent: self.sent,
        }
    }

    fn bytes(&mut self, verb: &str, on: Option<Id>, args: BTreeMap<u64, Value>) -> Vec<u8> {
        self.sent += 1;
        intent_bytes(w1(), self.sent, verb, on, args)
    }

    /// `verb` at `on`, done.
    fn ok(&mut self, verb: &str, on: Option<Id>, args: BTreeMap<u64, Value>) {
        let ask = self.bytes(verb, on, args);
        let (done, t, _) = run_to(&self.world, self.t + 1_200, Some((self.t + 1, ask)));
        self.t = t;
        println!("#11308 {verb}: {done:?} by tick {t}");
        assert!(matches!(done, Some(Ok(_))), "{verb}: {done:?}");
    }

    /// `verb` at `on`, refused: its name and its words.
    fn refused(&mut self, verb: &str, on: Id, args: BTreeMap<u64, Value>) -> (String, String) {
        let ask = self.bytes(verb, Some(on), args);
        let (at, until) = (self.t + 1, self.t + 40);
        self.t = until;
        let (name, words) = refused_with(&self.world, (at, until), ask);
        println!("#11308 {verb}: {name}: {words}");
        (name, words)
    }

    fn now(&self) -> Replica {
        replay(&self.initial, &self.store)
    }

    /// Every place the first Soul's body was in, one after another, by the log.
    fn places(&self) -> Vec<Option<Id>> {
        let mut r = self.initial.frozen();
        let mut all = vec![parent(&r, w1()).0];
        for rec in recover(&self.store.0.lock().unwrap().bytes)
            .unwrap()
            .records
        {
            if sim::recorder::is_input(&rec) {
                continue;
            }
            let p = Part::read(&rec).unwrap();
            if p.effects.is_empty() {
                continue;
            }
            r.apply(&p).expect("the log replays");
            let at = parent(&r, w1()).0;
            if all.last() != Some(&at) {
                all.push(at);
            }
        }
        all
    }
}

/// On a bench by a band, on a chair at a table's talk and on a low wall: joined, never risen, one link. It leaves as any
/// listener does.
#[test]
fn i11308_a_seated_soul_takes_part_from_where_it_sits() {
    let (listen, unlisten) = ("eden:join_listener", "eden:leave_listener");
    for (tag, on, slot, thing, verb, leave) in [
        ("seat-bench", bench(), 2, band(), listen, unlisten),
        (
            "seat-chair",
            chair(),
            1,
            table(),
            "eden:attend",
            "eden:leave",
        ),
        ("seat-wall", wall(), 1, band(), listen, unlisten),
    ] {
        for named in [false, true] {
            let mut h = Hall::new(&format!("{tag}-{named}"));
            // (the bench's further seat: the act would not have given it that one)
            let first = match on == bench() {
                true => seat(on, slot),
                false => BTreeMap::new(),
            };
            h.ok("eden:sit", Some(on), first);
            let there = (Some(on), Some(slot));
            assert_eq!(parent(&h.now(), w1()), there, "{tag}: sits");
            let args = match named {
                true => seat(on, slot),
                false => BTreeMap::new(),
            };
            h.ok(verb, Some(thing), args);
            let r = h.now();
            assert_eq!(parent(&r, w1()), there, "{tag}: sits there still");
            assert_eq!(listeners(&r, thing), 1, "{tag}: listens");
            let been = [Some(ground()), Some(on)];
            assert_eq!(h.places(), been, "{tag}: never rose");
            h.ok(leave, Some(thing), BTreeMap::new());
            assert_eq!(listeners(&h.now(), thing), 0, "{tag}: left");
            h.world.stop();
        }
    }
}

/// From a seat too far off, and from one turned away: named, refused with why and what next, and nothing changes; not
/// named, a nearer free seat is taken, as before.
#[test]
fn i11308_too_far_or_facing_away_is_said() {
    let far = "from where you are it is 14.5 m away, and one takes part within 12.0 m of it";
    let away = "you face away from it where you are";
    for (tag, on, why) in [
        ("seat-far", far_bench(), far),
        ("seat-away", turned_chair(), away),
    ] {
        let mut h = Hall::new(tag);
        let first = match on == far_bench() {
            true => seat(on, 1),
            false => BTreeMap::new(),
        };
        h.ok("eden:sit", Some(on), first);
        let (name, words) = h.refused("eden:join_listener", band(), seat(on, 1));
        assert_eq!(name, "place.not-from-here", "{tag}");
        let next = "rise, then ask again once a place nearer it is free";
        assert_eq!(words, format!("seat: {why}; next: {next}"), "{tag}");
        let r = h.now();
        let there = (Some(on), Some(1));
        assert_eq!(parent(&r, w1()), there, "{tag}: sits there still");
        assert_eq!(listeners(&r, band()), 0, "{tag}: joined nothing");
        h.ok("eden:join_listener", Some(band()), BTreeMap::new());
        let r = h.now();
        assert_eq!(parent(&r, w1()).0, Some(bench()), "{tag}: a nearer seat");
        assert_eq!(listeners(&r, band()), 1, "{tag}: listens there");
        h.world.stop();
    }
}

/// Another's seat stays another's: a second Soul that names it is refused, and nothing changes for the first.
#[test]
fn i11308_anothers_seat_is_still_taken() {
    let mut h = Hall::new("seat-other");
    h.ok("eden:sit", Some(chair()), BTreeMap::new());
    h.ok("eden:attend", Some(table()), BTreeMap::new());
    let ask = intent_bytes(w2(), 1, "eden:attend", Some(table()), seat(chair(), 1));
    let (name, words) = refused_with(&h.world, (h.t + 1, h.t + 40), ask);
    println!("#11308 another's seat: {name}: {words}");
    let r = h.now();
    assert_eq!(parent(&r, w1()), (Some(chair()), Some(1)));
    assert_eq!(parent(&r, w2()).0, Some(ground()));
    assert_eq!(listeners(&r, table()), 1);
    h.world.stop();
}

/// Asked twice, it stays where it is, with the link it has.
#[test]
fn i11308_asked_again_it_stays_one_listener() {
    let mut h = Hall::new("seat-again");
    h.ok("eden:sit", Some(chair()), BTreeMap::new());
    h.ok("eden:attend", Some(table()), BTreeMap::new());
    h.ok("eden:attend", Some(table()), BTreeMap::new());
    let r = h.now();
    let there = (Some(chair()), Some(1));
    assert_eq!(parent(&r, w1()), there, "sits there still");
    assert_eq!(listeners(&r, table()), 1, "one link");
    h.world.stop();
}

/// Two memberships in one chair: a listener at the table's talk who listens to the band from there too. It keeps both
/// while it sits and leaves both when it gets up and walks off, also after a restart, and with the first asked again.
#[test]
fn i11308_two_memberships_in_one_seat_end_as_it_walks_off() {
    for (tag, restart, asked_again) in [
        ("seat-two", false, false),
        ("seat-two-asked", false, true),
        ("seat-two-restart", true, false),
        ("seat-two-both", true, true),
    ] {
        let mut h = Hall::new(tag);
        h.ok("eden:sit", Some(chair()), BTreeMap::new());
        h.ok("eden:attend", Some(table()), BTreeMap::new());
        h.ok("eden:join_listener", Some(band()), BTreeMap::new());
        if asked_again {
            h.ok("eden:attend", Some(table()), BTreeMap::new());
        }
        if restart {
            h = h.again(tag);
        }
        let r = h.now();
        assert_eq!(parent(&r, w1()), (Some(chair()), Some(1)), "{tag}: sits");
        let both = (listeners(&r, table()), listeners(&r, band()));
        assert_eq!(both, (1, 1), "{tag}: listens to both");
        h.ok("eden:rise", None, BTreeMap::new());
        h.ok("eden:walk", Some(ground()), point(by(0, 0)));
        let t = h.t + 100;
        let _ = run_to(&h.world, t, None);
        let r = h.now();
        let left = (listeners(&r, table()), listeners(&r, band()));
        println!("#11308 {tag}: walked off, listeners {left:?}");
        assert_eq!(left, (0, 0), "{tag}: no link left behind");
        h.world.stop();
    }
}

/// Two parts in one thing from one chair: both links are its while it sits and both end as it gets up and walks off,
/// also after a restart, and with the first asked again.
#[test]
fn i11308_two_parts_in_one_thing_end_as_it_walks_off() {
    for (tag, restart, asked_again) in [
        ("seat-parts", false, false),
        ("seat-parts-asked", false, true),
        ("seat-parts-restart", true, false),
    ] {
        let mut h = Hall::new(tag);
        h.ok("eden:sit", Some(chair()), BTreeMap::new());
        h.ok("eden:join_listener", Some(reading()), BTreeMap::new());
        h.ok(
            "eden:join_noting_listener",
            Some(reading()),
            BTreeMap::new(),
        );
        if asked_again {
            h.ok("eden:join_listener", Some(reading()), BTreeMap::new());
        }
        if restart {
            h = h.again(tag);
        }
        let r = h.now();
        assert_eq!(parent(&r, w1()), (Some(chair()), Some(1)), "{tag}: sits");
        assert_eq!(listeners(&r, reading()), 2, "{tag}: has both parts");
        h.ok("eden:rise", None, BTreeMap::new());
        h.ok("eden:walk", Some(ground()), point(by(0, 0)));
        let t = h.t + 100;
        let _ = run_to(&h.world, t, None);
        let left = listeners(&h.now(), reading());
        println!("#11308 {tag}: walked off, links {left}");
        assert_eq!(left, 0, "{tag}: no link left behind");
        h.world.stop();
    }
}

/// A rider is no member from a seat that would carry it off: refused as before, named or not, and nothing changes.
#[test]
fn i11308_a_rider_does_not_join_from_its_moving_seat() {
    for named in [false, true] {
        let mut h = Hall::new(&format!("seat-rider-{named}"));
        h.ok("eden:sit", Some(ferry()), seat(ferry(), 1));
        let args = match named {
            true => seat(ferry(), 1),
            false => BTreeMap::new(),
        };
        let (name, words) = h.refused("eden:join_listener", band(), args);
        println!("#11308 rider, its seat named {named}: {name}: {words}");
        let r = h.now();
        assert_eq!(parent(&r, w1()), (Some(ferry()), Some(1)), "rides on");
        assert_eq!(listeners(&r, band()), 0, "joined nothing");
        h.world.stop();
    }
}
