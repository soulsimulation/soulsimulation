//! #6188: one make-way. A form's stalled walk (a sit's, a use's, a take's approach) has the still bodies on its line
//! stepped aside by `Bodies::make_way`, which `crate::acts` calls once when that walk stalls. It is now the ladder's own
//! make-way (`sim::unstick::Ladder::make_way_for`): its steps are guarded each tick, and it keeps clear of the places
//! granted to walkers still on their way. Both tests drive the bodies directly, so the make-way is asked at a chosen
//! tick: the first walker, ringed in, stalls behind a still body in the ring's only gap, east.

use super::*;
use replica::kinds::sizes::Size;
use sim::unstick::{APART, Unstick};
use worldd::bodies::{Ask, Asked};

/// The still body in the ring's gap.
fn still() -> Id {
    id(80)
}

/// Where the still body stands: in the ring's gap, 0.6 m east of the first walker.
fn gap() -> Vec3 {
    Vec3::new(at1().x + 600_000, 0, at1().z)
}

/// Where the first walker is sent: 5 m east, through the gap.
fn out() -> Vec3 {
    Vec3::new(at1().x + 5_000_000, 0, at1().z)
}

/// The first walker ringed 0.6 m round by bodies staying by their own orders (ids 81 to 87), every way but east;
/// east, the still body stands in the gap, with no order of its own. The second body stands at `third`.
fn ringed_south(third: Vec3) -> Bodies {
    let (town, ground) = town();
    let frame = Frame {
        node: ground,
        slot: None,
    };
    let place = |who: Id, at: Vec3| {
        town.surfaces[&ground]
            .place(who, frame, at, Quat::IDENTITY)
            .expect("on the ground")
    };
    let mut placed = vec![
        (w1(), place(w1(), at1())),
        (w2(), place(w2(), third)),
        (still(), place(still(), gap())),
    ];
    let ring = [
        (424_264, 424_264),
        (0, 600_000),
        (-424_264, 424_264),
        (-600_000, 0),
        (-424_264, -424_264),
        (0, -600_000),
        (424_264, -424_264),
    ];
    let mut staying = Vec::new();
    for (k, (dx, dz)) in ring.into_iter().enumerate() {
        let who = id(81 + k as u64);
        placed.push((who, place(who, Vec3::new(at1().x + dx, 0, at1().z + dz))));
        staying.push(who);
    }
    let mut b = Bodies::new(town, 50_000).expect("the bodies");
    for (_, p) in placed {
        b.add_body(humanoid(), p).expect("a body");
    }
    b.runner.staying.extend(staying);
    b
}

/// Sends `who` walking to `to` under intent `intent`.
fn send(b: &mut Bodies, who: Id, intent: Id, to: Vec3) {
    let started = b.start(vec![(
        intent,
        Asked {
            body: who,
            actor: Actor::Soul(who),
            ask: Ask::Walk {
                node: ground(),
                point: Some(to),
                gait: None,
            },
            fallbacks: Vec::new(),
        },
    )]);
    assert!(started.iter().all(|(_, r)| r.is_ok()), "{started:?}");
}

/// One tick of the bodies: the intents whose moves ended, and the world's own entries written.
fn tick(b: &mut Bodies, ended: &mut Vec<Ended>, entries: &mut Vec<Effect>) {
    let now = b.runner.now + b.runner.tick;
    ended.extend(b.step(now));
    entries.extend(std::mem::take(&mut b.wind_log));
    // A sit's reach is answered off the clock: it starts once answered.
    let started = b.start(Vec::new());
    assert!(started.iter().all(|(_, r)| r.is_ok()), "{started:?}");
}

fn place(b: &Bodies, who: Id) -> Vec3 {
    b.runner.controller.body(who).expect("a body").pose.position
}

fn gap_of(p: Vec3, q: Vec3) -> i64 {
    (i128::from(p.x - q.x).pow(2) + i128::from(p.z - q.z).pow(2)).isqrt() as i64
}

/// An intent whose move ended, and how.
type Ended = (Id, Result<(), String>);

/// A seat `thing` whose body stands at `at` (no glide: it sits where it stands).
fn seat(b: &mut Bodies, thing: Id, at: Vec3) {
    b.add_place(sim::slots::PlaceAt {
        thing,
        place: replica::moves::Place {
            slot: 1,
            height: 450_000,
            stand: [0, 0],
        },
        point: Vec3::new(at.x, 450_000, at.z),
        facing: Quat::IDENTITY,
        floor: ground(),
        more: Vec::new(),
        turns: Vec::new(),
        yaw: 0,
    })
    .expect("a seat");
}

/// Asks `who` to sit on `thing` under intent `intent`.
fn sit(b: &mut Bodies, who: Id, intent: Id, thing: Id) {
    let started = b.start(vec![(
        intent,
        Asked {
            body: who,
            actor: Actor::Soul(who),
            ask: Ask::Sit { thing },
            fallbacks: Vec::new(),
        },
    )]);
    assert!(started.iter().all(|(_, r)| r.is_ok()), "{started:?}");
}

/// The first walker's walk as a form's own: a walk run on the body with its one leg east through the gap, started as a
/// form starts its walk (no order sent, so no place asked and none granted). The ladder keeps no such walk: the make-way
/// finds no order or speed of its for it and takes the walker's own and a walk's.
fn form_walk(b: &mut Bodies) {
    let legs = vec![skills::route::Leg {
        to: out(),
        link: None,
    }];
    let tick = b.runner.tick;
    b.runner
        .start(
            w1(),
            Box::new(skills::route::Route::new(legs, worldd::bodies::WALK, tick)),
        )
        .expect("the form's walk runs");
}

/// The first walker's walk, sent, stalled behind the still body; the second body sent walking to `sent` with it, if
/// anywhere.
fn stalled(third: Vec3, sent: Option<Vec3>) -> (Bodies, Vec<Ended>, Vec<Effect>) {
    stalled_by(third, sent, |b| send(b, w1(), id(6188), out()))
}

/// [`stalled`], the first walker's walk started by `walk`.
fn stalled_by(
    third: Vec3,
    sent: Option<Vec3>,
    walk: impl FnOnce(&mut Bodies),
) -> (Bodies, Vec<Ended>, Vec<Effect>) {
    let mut b = ringed_south(third);
    let (mut ended, mut entries) = (Vec::new(), Vec::new());
    walk(&mut b);
    if let Some(to) = sent {
        send(&mut b, w2(), id(6189), to);
    }
    // Held behind the still body, its line aimed at its goal through the gap: where a form's stall watch finds it
    // making no progress (it rocks there, its line at times aimed back behind it to make room).
    let mut was = place(&b, w1());
    loop {
        tick(&mut b, &mut ended, &mut entries);
        let p = place(&b, w1());
        let aimed = b
            .town
            .next_corner_toward(w1())
            .is_some_and(|(_, c, _)| c == [out().x, out().z]);
        if aimed && gap_of(p, was) < 2_000 && gap_of(p, at1()) > 200_000 {
            break;
        }
        was = p;
        assert!(
            b.runner.now < 4_000_000,
            "the walk stalls behind the still body"
        );
    }
    assert!(ended.is_empty(), "the walk is held, not ended: {ended:?}");
    (b, ended, entries)
}

/// A1 (#6188, #6241): while the still body steps aside for the first walker's form walk, the second body walks into its
/// way, head on. The step is guarded as the ladder's are: it is cut short, on legal ground, and the world's entry for
/// it names where the body really stopped. No two bodies come within two bodies' room ([`APART`]) of each other, and
/// the first walker's walk ends, done or by name. On main the form's make-way was a copy nothing guarded: the still
/// body walked on into the second body.
#[test]
fn a1_6188_a_step_aside_for_a_form_walk_is_cut_when_a_body_walks_into_its_way() {
    let (kept, walked) =
        cut_when_a_body_walks_into_its_way("A1", &|b| send(b, w1(), id(6188), out()));
    assert!(kept.is_some(), "the ladder keeps a sent walk");
    assert!(walked > 0, "the first walker's walk ends, done or by name");
}

/// A1 for a walk the ladder does not keep (#6188): the first walker's walk is a form's own ([`form_walk`]), with no
/// order the ladder keeps, so the make-way takes the walker's own order and a walk's speed, and the guard that cuts the
/// step reads them back. The same scene and the same asserts as A1: the step is cut short on legal ground, the
/// world's entry names where it stopped, no two bodies come within [`APART`], and the walk ends.
#[test]
fn a1_6188_form_walk_a_step_aside_for_a_walk_the_ladder_does_not_keep_is_cut() {
    let (kept, walked) = cut_when_a_body_walks_into_its_way("A1 form walk", &form_walk);
    assert_eq!(kept, None, "the ladder keeps no form's walk");
    assert!(walked > 0, "the form's walk ends, done or by name");
}

/// A1's scene, the first walker's walk started by `walk`: the order the ladder keeps that walk for, if any, and when it
/// ended (an intent's answer, or a form's walk run no more; 0 if it did not), after every other assert held.
fn cut_when_a_body_walks_into_its_way(
    label: &str,
    walk: &dyn Fn(&mut Bodies),
) -> (Option<Id>, replica::time::Micros) {
    // Where the step aside goes with nobody in its way: the same ring, the second body far off.
    let far = Vec3::new(at1().x - 10_000_000, 0, at1().z - 3_000_000);
    let (mut b, _, _) = stalled_by(far, None, walk);
    let [(s, from, to)] = b.make_way(w1())[..] else {
        panic!("one body stepped aside")
    };
    assert_eq!((s, from), (still(), gap()), "the still body steps aside");
    // The second body stands 0.6 m on past where that step ends, still: the step aside is planned round it. As the
    // step begins, it is sent to where the step ends, and is there first.
    let (dx, dz) = (to.x - from.x, to.z - from.z);
    let d = gap_of(from, to).max(1);
    let third = Vec3::new(to.x + dx * 600_000 / d, 0, to.z + dz * 600_000 / d);
    let (mut b, mut ended, mut entries) = stalled_by(third, None, walk);
    let kept = b.unstuck.ladder.order(w1());
    println!("{label} #6188: the ladder keeps the first walk for {kept:?}");
    let [(s, from, to)] = b.make_way(w1())[..] else {
        panic!("one body stepped aside, the second body standing by")
    };
    assert_eq!((s, from), (still(), gap()), "the still body steps aside");
    send(&mut b, w2(), id(6189), to);
    println!(
        "{label} #6188: the still body steps aside from {from:?} to {to:?}; the second body walks there from {third:?}"
    );
    let ids: Vec<Id> = [w1(), w2(), still()]
        .into_iter()
        .chain((81..88).map(id))
        .collect();
    let mut closest = (i64::MAX, w1(), w1(), 0);
    let mut walked = 0;
    // `MAKE_WAY_TRACE=1`: every body's place each tick, relative to the first walker's start, for a drawing of it.
    let trace = std::env::var_os("MAKE_WAY_TRACE").is_some();
    for _ in 0..600 {
        tick(&mut b, &mut ended, &mut entries);
        if trace {
            let row: Vec<String> = ids
                .iter()
                .map(|&n| {
                    let p = place(&b, n);
                    format!("{},{}", p.x - at1().x, p.z - at1().z)
                })
                .collect();
            println!("TRACE {} {}", b.runner.now, row.join(" "));
        }
        for (i, &p) in ids.iter().enumerate() {
            for &q in &ids[i + 1..] {
                let g = gap_of(place(&b, p), place(&b, q));
                if g < closest.0 && (p == still() || q == still() || p == w2() || q == w2()) {
                    closest = (g, p, q, b.runner.now);
                }
            }
        }
        let done = ended.iter().any(|(i, _)| *i == id(6188))
            || (kept.is_none() && !b.runner.running(w1()));
        if done && walked == 0 {
            walked = b.runner.now;
        }
    }
    let stood = place(&b, still());
    let cut: Vec<Vec3> = entries
        .iter()
        .flat_map(|e| e.events.iter().flatten())
        .filter(|v| {
            v.name.as_str() == "souls:step-aside" && v.fields.get(&3) == Some(&still().to_value())
        })
        .filter_map(|v| v.fields.get(&5).cloned())
        .map(|v| {
            let Value::Array(a) = v else {
                panic!("a point")
            };
            let n = |v: &Value| match v {
                Value::Uint(n) => *n as i64,
                Value::Nint(n) => -(*n as i64) - 1,
                _ => panic!("a number"),
            };
            Vec3::new(n(&a[0]), n(&a[1]), n(&a[2]))
        })
        .collect();
    println!(
        "{label} #6188: the still body stands at {stood:?} ({} um short of {to:?}); entries naming it {cut:?}; \
         closest {closest:?}; the first walk ended {:?} (its run's end {:?}) at {walked} us; first walker at {:?}",
        gap_of(stood, to),
        ended,
        b.runner.ended.get(&w1()),
        place(&b, w1())
    );
    assert!(gap_of(stood, to) > 0, "the step aside was cut short");
    assert!(
        b.town.legal(ground(), stood),
        "cut on legal ground: {stood:?}"
    );
    assert!(
        cut.first().is_some_and(|&c| gap_of(c, stood) == 0),
        "the world's entry names where it stopped: {cut:?}, it stands at {stood:?}"
    );
    assert!(
        closest.0 >= APART,
        "no two bodies within two bodies' room: {closest:?}"
    );
    (kept, walked)
}

/// A2 (#6188): a body stepped aside for a form's walk never lands on a place granted to a walker still on its way. The
/// second body is sent from 10 m off to the very point the still body's step aside goes to with nobody granted it;
/// while it is on its way, the make-way steps the still body aside elsewhere, both bodies' radii from that place. On
/// main the form's make-way read the bodies where they stood, not the places granted, and put it on that place.
#[test]
fn a2_6188_a_step_aside_for_a_form_walk_never_lands_on_a_granted_place() {
    let far = Vec3::new(at1().x - 10_000_000, 0, at1().z - 3_000_000);
    let (mut b, _, _) = stalled(far, None);
    let [(_, _, to)] = b.make_way(w1())[..] else {
        panic!("one body stepped aside")
    };
    let (mut b, _, _) = stalled(far, Some(to));
    assert!(
        b.runner.granted.contains_key(&w2()),
        "the second body's place is granted"
    );
    let granted = b.runner.granted[&w2()];
    let aside = b.make_way(w1());
    println!(
        "A2 #6188: alone the still body steps to {to:?}; the second body is granted {granted:?}, 10 m off at \
         {:?}; stepped aside {aside:?}",
        place(&b, w2())
    );
    let apart = Size::Standard.apart_mm(Size::Standard) * 1000;
    assert!(
        gap_of(place(&b, w2()), granted) > 5_000_000,
        "the second body is still on its way"
    );
    assert!(
        !aside.is_empty(),
        "the still body is stepped aside elsewhere"
    );
    for (s, _, end) in &aside {
        assert!(
            gap_of(*end, granted) >= apart,
            "{s:?} steps aside to {end:?}, {} um from the place granted at {granted:?}",
            gap_of(*end, granted)
        );
    }
}

/// #6188 review: a body sitting down (its sit begun, its seat held, not yet on it: no glide, it sits where it stands)
/// is never stepped aside for a form's walk: carried off and then seated at contact would be a jump. The host keeps it
/// in place ([`sim::host::Runner::in_place`]) whether or not a skill is moving it that tick.
#[test]
fn b1_6188_a_sitter_mid_sit_is_never_stepped_aside_for_a_form_walk() {
    let far = Vec3::new(at1().x - 10_000_000, 0, at1().z - 3_000_000);
    let (mut b, mut ended, mut entries) = stalled(far, None);
    seat(&mut b, id(6191), gap());
    sit(&mut b, still(), id(6192), id(6191));
    let mut asked = 0;
    for _ in 0..200 {
        let body = *b.runner.controller.body(still()).expect("the sitter");
        if body.pose.support == Support::Slot {
            break;
        }
        if b.slots.held_by(still()).is_some() {
            let aside = b.make_way(w1());
            assert!(
                aside.iter().all(|(s, _, _)| *s != still()),
                "the sitter is stepped aside mid-sit at {}: {aside:?}",
                b.runner.now
            );
            assert!(
                !b.runner.controller.carried(still()),
                "the world carries the sitter off mid-sit at {}",
                b.runner.now
            );
            asked += 1;
        }
        tick(&mut b, &mut ended, &mut entries);
    }
    println!("B1 #6188: the make-way asked {asked} times while the sitter held its seat");
    assert!(
        asked > 0,
        "the make-way was asked while the sitter sat down"
    );
}

/// #6188 review: a form's make-way is asked after the tick's guard ran, so each step it starts is guarded before its
/// first tick, as every later one is. The second body is crossing the step's path as the make-way is asked: it stands
/// on the path, 340 or 360 mm ahead of the still body, carried by the world sideways across it. The step aside is
/// planned round where it lands, so only the guard sees where it is: the step is cut before its first tick, and after
/// one tick no two bodies are within two bodies' room ([`APART`]). Without the guard on the make-way's own steps the
/// still body's first tick closes on it, inside that room.
#[test]
fn c1_6188_a_step_asides_first_tick_is_guarded() {
    let far = Vec3::new(at1().x - 10_000_000, 0, at1().z - 3_000_000);
    let (mut b, _, _) = stalled(far, None);
    let [(_, from, to)] = b.make_way(w1())[..] else {
        panic!("one body stepped aside")
    };
    let (dx, dz) = (to.x - from.x, to.z - from.z);
    let d = gap_of(from, to).max(1);
    let mut cut_at_once = 0;
    for ahead in [340_000, 360_000] {
        let on = Vec3::new(from.x + dx * ahead / d, 0, from.z + dz * ahead / d);
        let (mut b, mut ended, mut entries) = stalled(on, None);
        // Carried slowly across the path, to 1 m off it.
        let side = Vec3::new(on.x - dz * 1_000_000 / d, 0, on.z + dx * 1_000_000 / d);
        b.runner
            .controller
            .carry(
                w2(),
                sim::controller::Track {
                    link: None,
                    line: vec![side],
                    speed: 100_000,
                    to: ground(),
                    arrive: None,
                    hold: false,
                },
            )
            .expect("the second body carried across");
        let aside = b.make_way(w1());
        let stands = place(&b, still());
        if aside.iter().any(|(s, _, _)| *s == still())
            && b.runner
                .controller
                .track_line(still())
                .is_some_and(|l| l.iter().all(|&q| gap_of(q, stands) == 0))
        {
            cut_at_once += 1;
        }
        tick(&mut b, &mut ended, &mut entries);
        let g = gap_of(place(&b, still()), place(&b, w2()));
        println!(
            "C1 #6188: the second body {ahead} um ahead; stepped {aside:?}; after a tick {g} um apart"
        );
        assert!(
            g >= APART,
            "{ahead} um ahead: {g} um apart after the first tick"
        );
    }
    println!("C1 #6188: {cut_at_once} step(s) cut before their first tick");
    assert!(
        cut_at_once >= 1,
        "a step aside is cut before its first tick"
    );
}

/// #6940: a body holding a claimed part is never stepped aside, and a walk sent to where it stands takes the nearest
/// other place. Not a rack: a crew's member standing on the open ground with a hand on what its crew holds (a claim of
/// one hand, as any carry or hold keeps its grip). The first walker is sent to the very point it stands on. Its walk
/// ends done, at least two bodies' room ([`APART`]) from the holder, which never moves, and nobody is stepped aside.
/// Before, the spot tables gave the walker the holder's own point (a crew's member kept no room), and the ladder
/// stepped the holder aside, off its grip.
#[test]
fn a3_6940_a_walk_to_where_a_holder_stands_takes_another_place() {
    use replica::bodies::{SkillShape, Want};
    let (town, ground) = town();
    let frame = Frame {
        node: ground,
        slot: None,
    };
    let held_at = Vec3::new(at1().x + 3_000_000, 0, at1().z);
    let p1 = town.surfaces[&ground]
        .place(w1(), frame, at1(), Quat::IDENTITY)
        .expect("on the ground");
    let ph = town.surfaces[&ground]
        .place(still(), frame, held_at, Quat::IDENTITY)
        .expect("on the ground");
    let mut b = Bodies::new(town, 50_000).expect("the bodies");
    b.add_body(humanoid(), p1).expect("a body");
    b.add_body(humanoid(), ph).expect("a body");
    b.runner.crews(BTreeSet::from([still()]));
    b.runner
        .controller
        .claim(
            still(),
            &SkillShape {
                name: name("test:hold"),
                claims: vec![Want::One(Class::Manipulator)],
                blocks: Vec::new(),
                cancelled_by: Vec::new(),
            },
        )
        .expect("its hand holds");
    let (mut ended, mut entries) = (Vec::new(), Vec::new());
    send(&mut b, w1(), id(6940), held_at);
    let mut moved = 0;
    for _ in 0..400 {
        tick(&mut b, &mut ended, &mut entries);
        moved = moved.max(gap_of(place(&b, still()), held_at));
        if ended.iter().any(|(i, _)| *i == id(6940)) {
            break;
        }
    }
    let end = place(&b, w1());
    let aside = entries
        .iter()
        .flat_map(|e| e.events.iter().flatten())
        .filter(|v| v.name.as_str() == "souls:step-aside")
        .count();
    println!(
        "A3 #6940: the walk ended {ended:?} at {} us, {} um from the holder; the holder moved {moved} um; step asides \
         {aside}",
        b.runner.now,
        gap_of(end, held_at)
    );
    assert_eq!(moved, 0, "the holder never moves");
    assert_eq!(aside, 0, "nobody is stepped aside");
    assert_eq!(
        ended,
        vec![(id(6940), Ok(()))],
        "the walk ends done, at another place"
    );
    assert!(
        gap_of(end, held_at) >= APART,
        "it stands clear of the holder: {} um",
        gap_of(end, held_at)
    );
}

/// #7773, the read of cut 2f: [`a3_6940_a_walk_to_where_a_holder_stands_takes_another_place`] with a holder whose claim
/// does not run, as a crew restored after a restart without its claims: the world's contacts say it holds
/// ([`sim::host::Runner::holders`]), so it keeps the same room.
#[test]
fn i7773_a_walk_to_where_a_holder_with_no_claim_stands_takes_another_place() {
    let (town, ground) = town();
    let frame = Frame {
        node: ground,
        slot: None,
    };
    let held_at = Vec3::new(at1().x + 3_000_000, 0, at1().z);
    let p1 = town.surfaces[&ground]
        .place(w1(), frame, at1(), Quat::IDENTITY)
        .expect("on the ground");
    let ph = town.surfaces[&ground]
        .place(still(), frame, held_at, Quat::IDENTITY)
        .expect("on the ground");
    let mut b = Bodies::new(town, 50_000).expect("the bodies");
    b.add_body(humanoid(), p1).expect("a body");
    b.add_body(humanoid(), ph).expect("a body");
    b.runner.crews(BTreeSet::from([still()]));
    b.runner.holders(BTreeSet::from([still()]));
    assert!(
        b.runner
            .controller
            .claims(still())
            .is_some_and(|k| k.running().is_empty()),
        "no claim of the holder's runs"
    );
    let (mut ended, mut entries) = (Vec::new(), Vec::new());
    send(&mut b, w1(), id(6940), held_at);
    let mut moved = 0;
    for _ in 0..400 {
        tick(&mut b, &mut ended, &mut entries);
        moved = moved.max(gap_of(place(&b, still()), held_at));
        if ended.iter().any(|(i, _)| *i == id(6940)) {
            break;
        }
    }
    let end = place(&b, w1());
    let aside = entries
        .iter()
        .flat_map(|e| e.events.iter().flatten())
        .filter(|v| v.name.as_str() == "souls:step-aside")
        .count();
    println!(
        "i7773: the walk ended {ended:?} at {} us, {} um from the holder; the holder moved {moved} um; step asides \
         {aside}",
        b.runner.now,
        gap_of(end, held_at)
    );
    assert_eq!(moved, 0, "the holder never moves");
    assert_eq!(aside, 0, "nobody is stepped aside");
    assert_eq!(
        ended,
        vec![(id(6940), Ok(()))],
        "the walk ends done, at another place"
    );
    assert!(
        gap_of(end, held_at) >= APART,
        "it stands clear of the holder: {} um",
        gap_of(end, held_at)
    );
}

/// #6940's co-member scene, not a rack: the ringed walker's walk is stalled behind the still body in the gap, its only
/// way ([`stalled`]). The two are members of one started activity, both in its crew, and the still body then takes a
/// hold with one hand. With `shares`, the two hold each other ([`sim::host::Runner::holding_each_other`]). The world
/// makes way for the walker, then the clock runs until its walk ends. Returns the bodies the make-way stepped aside,
/// the ended walks, how far the holder moved (um) and the count of `souls:step-aside`.
fn stalled_behind_a_co_member_holder(shares: bool) -> (usize, Vec<Ended>, i64, usize) {
    use replica::bodies::{SkillShape, Want};
    let far = Vec3::new(at1().x - 10_000_000, 0, at1().z - 3_000_000);
    let (mut b, mut ended, mut entries) = stalled(far, None);
    let activity = BTreeSet::from([id(6941)]);
    b.runner.crews(BTreeSet::from([still(), w1()]));
    b.runner.activity_memberships(BTreeMap::from([
        (still(), activity.clone()),
        (w1(), activity),
    ]));
    if shares {
        b.runner.holding_each_other([(still(), w1())]);
    }
    b.runner
        .controller
        .claim(
            still(),
            &SkillShape {
                name: name("test:hold"),
                claims: vec![Want::One(Class::Manipulator)],
                blocks: Vec::new(),
                cancelled_by: Vec::new(),
            },
        )
        .expect("its hand holds");
    let made = b.make_way(w1()).len();
    let mut moved = 0;
    for _ in 0..1_200 {
        tick(&mut b, &mut ended, &mut entries);
        moved = moved.max(gap_of(place(&b, still()), gap()));
        if ended.iter().any(|(i, _)| *i == id(6188)) {
            break;
        }
    }
    let aside = entries
        .iter()
        .flat_map(|e| e.events.iter().flatten())
        .filter(|v| v.name.as_str() == "souls:step-aside")
        .count();
    println!(
        "A4 #6940 (shares the claim: {shares}): the make-way stepped {made} aside; the walk ended {ended:?} at {} us, \
         {} um from its goal; the holder moved {moved} um; step asides {aside}",
        b.runner.now,
        gap_of(place(&b, w1()), out())
    );
    (made, ended, moved, aside)
}

/// #6940: one shared activity is not a shared claim. A walker stalled behind a holder of its own activity, holding
/// nothing of its, does not move it: the make-way steps nobody aside, the holder never moves, and the walk ends by
/// name. Only the one it holds, or a carrier of its own load, moves a holder ([`sim::host::Runner::shares_claim`]).
#[test]
fn a4_6940_a_holder_is_not_moved_for_a_walker_of_its_own_activity() {
    let (made, ended, moved, aside) = stalled_behind_a_co_member_holder(false);
    assert_eq!(made, 0, "the make-way steps nobody aside");
    assert_eq!(moved, 0, "the holder never moves");
    assert_eq!(aside, 0, "nobody is stepped aside");
    assert!(
        ended.iter().any(|(i, _)| *i == id(6188)),
        "the walk ended: {ended:?}"
    );
}

/// A4's twin: the same scene, but the two hold each other. The holder is stepped aside, as any still body, and the
/// walk ends. The step is read from the make-way's own answer and the holder's place: the `souls:step-aside` entry
/// for a step asked this way is written by the world from that answer, not by the bodies.
#[test]
fn a4_6940_a_holder_is_stepped_aside_for_the_one_it_holds() {
    let (made, ended, moved, _) = stalled_behind_a_co_member_holder(true);
    assert_eq!(made, 1, "the make-way steps the holder aside");
    assert!(moved > 0, "the holder is stepped aside: {moved} um");
    assert!(
        ended.iter().any(|(i, _)| *i == id(6188)),
        "the walk ended: {ended:?}"
    );
}

/// #7756: a holder whose claim does not run (a crew restored after a restart without its claims still holds its part)
/// is never stepped aside for a form's stalled walk (`Ladder::make_way_for`): the world's contacts say it holds
/// ([`sim::host::Runner::holders`]). The ringed walker is stalled behind the still body in the gap ([`stalled`]), which
/// holds no claim. Held by the contacts, the make-way steps nobody aside and it never moves, and the walk ends; not
/// held, it is stepped aside as any still body.
#[test]
fn a_holder_with_no_running_claim_is_not_stepped_aside_for_a_form_walk() {
    for holding in [true, false] {
        let far = Vec3::new(at1().x - 10_000_000, 0, at1().z - 3_000_000);
        let (mut b, mut ended, mut entries) = stalled(far, None);
        assert!(
            b.runner
                .controller
                .claims(still())
                .is_some_and(|k| k.running().is_empty()),
            "no claim of the still body's runs"
        );
        if holding {
            b.runner.holders(BTreeSet::from([still()]));
        }
        let made = b.make_way(w1()).len();
        let mut moved = 0;
        for _ in 0..1_200 {
            tick(&mut b, &mut ended, &mut entries);
            moved = moved.max(gap_of(place(&b, still()), gap()));
            if ended.iter().any(|(i, _)| *i == id(6188)) {
                break;
            }
        }
        println!(
            "#7756 (held by its contacts: {holding}): stepped {made} aside, moved {moved} um, {ended:?}"
        );
        if holding {
            assert_eq!(made, 0, "the make-way steps nobody aside");
            assert_eq!(moved, 0, "the holder never moves");
            assert!(
                ended.iter().any(|(i, _)| *i == id(6188)),
                "the walk ended: {ended:?}"
            );
        } else {
            assert_eq!(made, 1, "a still body holding nothing is stepped aside");
        }
    }
}

/// Material held in somebody's hands, as the controller asks after it: `who` takes no step past the plane `past` µm from
/// `from` toward `to`, until `open`. Any other step is free.
struct Material {
    who: Id,
    from: Vec3,
    to: Vec3,
    past: i64,
    open: replica::time::Micros,
    now: replica::time::Micros,
}

impl Material {
    /// How far `p` is toward the material, µm.
    fn toward(&self, p: Vec3) -> i64 {
        let (dx, dz) = (self.to.x - self.from.x, self.to.z - self.from.z);
        let dot = i128::from(p.x - self.from.x) * i128::from(dx)
            + i128::from(p.z - self.from.z) * i128::from(dz);
        (dot / i128::from(gap_of(self.from, self.to).max(1))) as i64
    }
}

impl sim::controller::Joint for Material {
    fn crews(&mut self, _: replica::time::Micros) -> Vec<(Id, Vec<Id>)> {
        Vec::new()
    }
    fn has_obstacles(&self) -> bool {
        true
    }
    fn passes(&self, _: &sim::controller::Controller, step: [sim::mover::Body; 2]) -> bool {
        let [was, will] = step.map(|b| self.toward(b.pose.position));
        step[0].id != self.who || self.now >= self.open || will <= self.past || will <= was
    }
    fn admit(
        &mut self,
        _: Id,
        _: replica::time::Micros,
        _: &sim::controller::Controller,
        _: &dyn Fn(Id) -> Option<[sim::mover::Body; 2]>,
    ) -> bool {
        true
    }
}

/// [`tick`] beside `held`.
fn tick_beside(
    b: &mut Bodies,
    held: &mut Material,
    ended: &mut Vec<Ended>,
    entries: &mut Vec<Effect>,
) {
    let now = b.runner.now + b.runner.tick;
    held.now = now;
    ended.extend(b.step_jointly(now, held));
    entries.extend(std::mem::take(&mut b.wind_log));
    let started = b.start(Vec::new());
    assert!(started.iter().all(|(_, r)| r.is_ok()), "{started:?}");
}

/// A place 3 m from where `held`'s body began, along the material and away from the ring, 0.3 m back from it.
fn along_it(held: &Material) -> Vec3 {
    let (dx, dz) = (held.to.x - held.from.x, held.to.z - held.from.z);
    let d = gap_of(held.from, held.to).max(1);
    let out = i128::from(dz) * i128::from(held.from.x - at1().x)
        - i128::from(dx) * i128::from(held.from.z - at1().z);
    let side = if out < 0 { -3_000_000 } else { 3_000_000 };
    Vec3::new(
        held.from.x + (dz * (side / 1000) - dx * 300) / d * 1000,
        0,
        held.from.z + (-dx * (side / 1000) - dz * 300) / d * 1000,
    )
}

fn steps_named(entries: &[Effect], who: Id) -> usize {
    entries
        .iter()
        .flat_map(|e| e.events.iter().flatten())
        .filter(|v| {
            v.name.as_str() == "souls:step-aside" && v.fields.get(&3) == Some(&who.to_value())
        })
        .count()
}

/// #9409: the world steps `who` (aside for a walker, or back out of another's room), and material in somebody's hands
/// refuses the step part way. The walk `who` is asked for meanwhile is kept, and goes once the step has ended, a second
/// after it last moved: it arrives. The body never passes the material, and the step's entry names where it stopped.
/// Before, the step stayed in force for good, and that walk and every later one stood where it began.
#[test]
fn i9409_a_step_held_off_by_material_ends_and_the_next_walk_goes() {
    let far = Vec3::new(at1().x - 10_000_000, 0, at1().z - 3_000_000);
    // Inside the room of the ring's west body, from outside.
    let beside = Vec3::new(at1().x - 1_000_000, 0, at1().z);
    for own in [false, true] {
        let who = if own { w2() } else { still() };
        let (mut b, mut ended, mut entries) = stalled(if own { beside } else { far }, None);
        if own {
            assert!(matches!(
                b.stand_apart(who, None),
                sim::unstick::Rest::Stepping
            ));
        } else {
            assert_eq!(b.make_way(w1()).len(), 1, "stepped aside");
        }
        let from = place(&b, who);
        let to = *b
            .runner
            .controller
            .track_line(who)
            .and_then(<[Vec3]>::last)
            .expect("the world steps it");
        let mut held = Material {
            who,
            from,
            to,
            past: gap_of(from, to) / 4,
            open: i64::MAX,
            now: 0,
        };
        let goal = along_it(&held);
        for _ in 0..10 {
            tick_beside(&mut b, &mut held, &mut ended, &mut entries);
        }
        let stood = place(&b, who);
        assert!(b.runner.controller.carried(who), "still in force");
        assert!(gap_of(stood, to) > 0, "refused part way");
        send(&mut b, who, id(9409), goal);
        for _ in 0..200 {
            tick_beside(&mut b, &mut held, &mut ended, &mut entries);
            assert!(
                held.toward(place(&b, who)) <= held.past,
                "never past the material"
            );
        }
        let end = place(&b, who);
        println!(
            "#9409 (its own step {own}): from {from:?} toward {to:?}, refused at {stood:?}; sent to {goal:?}, stands \
             at {end:?}; ended {ended:?}"
        );
        assert!(
            ended.contains(&(id(9409), Ok(()))),
            "the walk arrives: {ended:?}"
        );
        assert!(gap_of(end, goal) < 100_000, "{end:?}, sent to {goal:?}");
        // Its own step is named by the ladder as it begins, too; a make-way's by its caller.
        assert_eq!(
            steps_named(&entries, who),
            1 + usize::from(own),
            "the stop is named once"
        );
    }
}

/// #9409's controls. Material out of the way again within the second: the step goes on to its end, and nothing more is
/// written. A track an activity put in the step's place, refused as long: the ladder leaves it in force.
#[test]
fn i9409_a_step_held_off_for_a_moment_or_not_the_ladders_goes_on() {
    let far = Vec3::new(at1().x - 10_000_000, 0, at1().z - 3_000_000);
    for other in [false, true] {
        let (mut b, mut ended, mut entries) = stalled(far, None);
        let [(who, from, to)] = b.make_way(w1())[..] else {
            panic!("one body stepped aside")
        };
        let mut held = Material {
            who,
            from,
            to,
            past: gap_of(from, to) / 4,
            open: b.runner.now + 700_000,
            now: 0,
        };
        if other {
            let on = Vec3::new(2 * to.x - from.x, to.y, 2 * to.z - from.z);
            held.open = i64::MAX;
            b.runner
                .controller
                .carry_on(
                    who,
                    sim::controller::Track {
                        link: None,
                        line: vec![on],
                        speed: 1_400_000,
                        to: ground(),
                        arrive: None,
                        hold: false,
                    },
                )
                .expect("an activity's own track");
        }
        for _ in 0..60 {
            tick_beside(&mut b, &mut held, &mut ended, &mut entries);
        }
        assert_eq!(b.runner.controller.carried(who), other);
        if !other {
            assert_eq!(gap_of(place(&b, who), to), 0, "the step's end");
            assert_eq!(steps_named(&entries, who), 0, "nothing more is written");
        }
    }
}

/// Material across the way of two bodies at once.
struct Across([Material; 2]);

impl sim::controller::Joint for Across {
    fn crews(&mut self, _: replica::time::Micros) -> Vec<(Id, Vec<Id>)> {
        Vec::new()
    }
    fn has_obstacles(&self) -> bool {
        true
    }
    fn passes(&self, c: &sim::controller::Controller, step: [sim::mover::Body; 2]) -> bool {
        self.0.iter().all(|m| m.passes(c, step))
    }
    fn admit(
        &mut self,
        _: Id,
        _: replica::time::Micros,
        _: &sim::controller::Controller,
        _: &dyn Fn(Id) -> Option<[sim::mover::Body; 2]>,
    ) -> bool {
        true
    }
}

/// #9409, after the step ends: the stepped body gets no order, the material stays across the gap for 40 s, and it bars
/// the walker too, so the walker waits until its order ends. The body is free again, so the ladder could pick it round
/// after round for the same walker; it asks once a climb, so the step is written once and its stop once, and the
/// walker's order ends by the ladder's ordinary name.
#[test]
fn i9409_a_body_held_off_is_not_stepped_aside_again_and_again_for_one_walker() {
    let mut b = ringed_south(Vec3::new(at1().x - 10_000_000, 0, at1().z - 3_000_000));
    let (mut ended, mut entries) = (Vec::new(), Vec::new());
    send(&mut b, w1(), id(6188), out());
    let who = still();
    let never = |who, from, to, past| Material {
        who,
        from,
        to,
        past,
        open: i64::MAX,
        now: 0,
    };
    let mut across = Across([
        never(who, gap(), gap(), 0),
        never(w1(), at1(), out(), 200_000),
    ]);
    let (mut begun, mut over) = (Vec::new(), None);
    let mut was = false;
    for _ in 0..800 {
        let now = b.runner.now + b.runner.tick;
        ended.extend(b.step_jointly(now, &mut across));
        entries.extend(std::mem::take(&mut b.wind_log));
        let carried = b.runner.controller.carried(who);
        if carried && !was {
            begun.push(b.runner.now);
            let from = place(&b, who);
            let line = b.runner.controller.track_line(who);
            let to = *line.and_then(<[Vec3]>::last).expect("the ladder's step");
            across.0[0] = never(who, from, to, gap_of(from, to) / 4);
        }
        was = carried;
        if over.is_none() && !ended.is_empty() {
            over = Some(b.runner.now);
        }
    }
    println!(
        "#9409 again: steps begun {begun:?}, {} written; the walk over at {over:?}: {ended:?}; the body at {:?}",
        steps_named(&entries, who),
        place(&b, who)
    );
    assert_eq!(begun.len(), 1, "asked once a climb");
    assert_eq!(
        steps_named(&entries, who),
        2,
        "the step, and where it stopped"
    );
    assert!(!b.runner.controller.carried(who), "free again");
    assert!(
        matches!(&ended[..], [(i, Err(e))] if *i == id(6188) && e.contains("goal-unreachable")),
        "ended once, by the ordinary name: {ended:?}"
    );
}

/// #11082: farther than a step or two, or down from above, one is walked off for others' work as on an order of its own. One
/// who holds something is not, there as little as for a step aside.
#[test]
fn i11082_nobody_who_holds_something_is_walked_off() {
    let mut b = ringed_south(Vec3::new(gap().x, 0, gap().z + 1_400_000));
    let east = Vec3::new(gap().x + 1_000_000, 0, gap().z);
    let there = (b.town.ground, east);
    b.runner.holders(BTreeSet::from([still()]));
    assert!(!b.lead_off(still(), there), "it holds something");
    b.runner.holders(BTreeSet::new());
    assert!(b.lead_off(still(), there), "its hands are free");
    assert!(b.leads_off(still()));
}

/// #11082: one who was asked aside for others' work is led there by the world, straight and at a walk, and nobody else is:
/// not one who stays by its own order, not into another's place, and not one who is on its way somewhere.
#[test]
fn i11082_an_idle_body_is_led_aside_and_no_other() {
    let lead = |b: &mut Bodies, who: Id, to: Vec3| {
        let Bodies {
            unstuck,
            runner,
            town,
            ..
        } = b;
        let by = (w1(), id(9_000));
        unstuck.ladder.lead_aside(runner, town, by, (who, to))
    };
    let third = Vec3::new(gap().x, 0, gap().z + 1_400_000);
    let east = Vec3::new(gap().x + 1_000_000, 0, gap().z);
    let mut b = ringed_south(third);
    let out = Vec3::new(at1().x - 1_500_000, 0, at1().z);
    assert_eq!(lead(&mut b, id(84), out), None, "it stays by its own order");
    assert_eq!(lead(&mut b, still(), third), None, "another stands there");
    send(
        &mut b,
        w2(),
        id(9_001),
        Vec3::new(third.x, 0, third.z + 3_000_000),
    );
    let beside = Vec3::new(third.x + 800_000, 0, third.z);
    assert_eq!(lead(&mut b, w2(), beside), None, "it is on its own way");
    assert_eq!(lead(&mut b, still(), east), Some((gap(), east)));
    assert_eq!(lead(&mut b, still(), gap()), None, "it is led already");
    let (mut ended, mut entries) = (Vec::new(), Vec::new());
    for _ in 0..40 {
        tick(&mut b, &mut ended, &mut entries);
    }
    assert!(gap_of(place(&b, still()), east) <= 1_000, "it stands there");
}

/// #11082: one who steps aside for a walker keeps the place its own finished walk was granted, as ever. For a walker who does
/// something with others, a builder say, it gives that place up: the next one sent there would stand beside it for good.
#[test]
fn i11082_one_stepped_aside_gives_its_place_up_only_for_who_does_something_with_others() {
    let far = Vec3::new(at1().x - 10_000_000, 0, at1().z - 3_000_000);
    for others in [false, true] {
        let (mut b, _, _) = stalled(far, None);
        b.runner.granted.insert(still(), gap());
        if others {
            let build = BTreeSet::from([id(9_100)]);
            b.runner
                .activity_memberships(BTreeMap::from([(w1(), build)]));
        }
        let [(s, ..)] = b.make_way(w1())[..] else {
            panic!("one body stepped aside")
        };
        assert_eq!(s, still(), "the still body steps aside");
        let keeps = b.runner.granted.contains_key(&still());
        assert_eq!(keeps, !others, "with others: {others}");
    }
}

/// How somebody is asked to make way.
type Asks<'a> = &'a dyn Fn(&mut Bodies);

/// #12167: whoever makes way for another gets up for it, whichever rule asks them: a form's walk, a walk the ladder keeps, or
/// others' work. So the world writes that they stand ([`Bodies::stepped`]), and nobody is slid along the ground as they sit
/// or lie.
#[test]
fn i12167_whoever_makes_way_gets_up_for_it() {
    let far = Vec3::new(at1().x - 10_000_000, 0, at1().z - 3_000_000);
    let east = Vec3::new(gap().x + 1_000_000, 0, gap().z);
    let form = |b: &mut Bodies| assert_eq!(b.make_way(w1()).len(), 1, "one makes way");
    let work = |b: &mut Bodies| {
        let ladder = &mut b.unstuck.ladder;
        let by = (w1(), id(9_000));
        let led = ladder.lead_aside(&mut b.runner, &b.town, by, (still(), east));
        assert_eq!(led, Some((gap(), east)));
    };
    let asks: [(&str, Asks); 3] = [
        ("a form's walk", &form),
        ("work", &work),
        ("a walk", &|_| {}),
    ];
    for (what, ask) in asks {
        let (mut b, mut ended, mut entries) = stalled(far, None);
        assert!(!b.stepped().contains(&still()), "{what}: it has not moved");
        ask(&mut b);
        let mut up = None;
        for k in 0..400 {
            tick(&mut b, &mut ended, &mut entries);
            let went = place(&b, still()) != gap();
            let stands = b.stepped().contains(&still());
            assert!(
                stands || !went || up.is_some(),
                "{what}: moved in tick {k} and is not up"
            );
            if stands {
                up = up.or(Some(k));
            }
        }
        println!(
            "#12167 for {what}: up in tick {up:?}, at {:?}",
            place(&b, still())
        );
        assert!(up.is_some(), "{what}: it makes way");
    }
}

/// #12167: whoever sleeps in the only gap of a wall is not woken by a passer-by and not moved. Whoever walks there is told
/// that somebody sleeps in the way, and their walk ends.
#[test]
fn i12167_whoever_sleeps_in_the_way_is_left_asleep_and_the_walker_is_told() {
    // A pen of 5 m, its gap 0.84 m wide in the east wall.
    let walls = [
        [-2_500, 0, 50, 2_550],
        [0, -2_500, 2_550, 50],
        [0, 2_500, 2_550, 50],
        [2_500, -1_485, 50, 1_065],
        [2_500, 1_485, 50, 1_065],
    ];
    let of = |x: i64| Vec3::new(sofa_at().x + x * 1000, 0, sofa_at().z);
    let who = [(w1(), of(5_000)), (w2(), of(2_500))];
    let pen = super::blocked_by_whom::town_walled(sofa_at(), &walls);
    let on = pen.1;
    let mut b = super::blocked_by_whom::standing(pen, &who, &[]).expect("they stand");
    let now = b.runner.now;
    let mut placed = b.placed();
    placed.get_mut(&w2()).expect("a body").1 = Some(sim::controller::Stance::Lie);
    b.wind_resume(
        &[] as &[Effect],
        |_| None,
        &placed,
        now,
        now,
        &BTreeMap::new(),
    );
    assert!(b.asleep(w2()));
    let world = world_of(zone_place(), built());
    let (mut ended, mut entries, mut told) = (Vec::new(), Vec::new(), BTreeSet::new());
    let ask = Ask::Walk {
        node: on,
        point: Some(of(0)),
        gait: None,
    };
    let asked = Asked {
        body: w1(),
        actor: Actor::Soul(w1()),
        ask,
        fallbacks: Vec::new(),
    };
    let started = b.start(vec![(id(6188), asked)]);
    assert!(started.iter().all(|(_, r)| r.is_ok()), "{started:?}");
    for k in 0..800 {
        tick(&mut b, &mut ended, &mut entries);
        if k % 20 == 0 && ended.is_empty() {
            told.extend(b.way_closed(world.tree(), w1()));
            assert_eq!(b.make_way(w1()), [], "nobody is asked");
        }
        assert_eq!(place(&b, w2()), of(2_500), "it lies where it lay");
        assert!(!b.stepped().contains(&w2()), "it is not up");
    }
    println!("#12167 asleep: the walk ended {ended:?}, told {told:?}");
    assert!(b.asleep(w2()), "it sleeps on");
    assert!(
        ended.iter().any(|(i, r)| *i == id(6188) && r.is_err()),
        "the walk ends by name: {ended:?}"
    );
    assert!(
        told.iter().any(|t| t.contains("asleep in the way")),
        "the walker is told: {told:?}"
    );
}
