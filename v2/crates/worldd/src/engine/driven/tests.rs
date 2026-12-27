//! #4932: a load beside a ride is judged by every box it has, at the clock as where it is written; and what a driven
//! thing does that the world did not take is tried again, said once, counted, and ends with the thing put down.

use replica::bodies::{Class, SkillShape, Want};
use replica::effects::{ChangeRec, Envelope, Rest};
use replica::encode::Name;
use replica::pose::{Frame, Mode, Pose as Place, Quat, Support};
use replica::world_model::Audience;
use sim::activity::carry::HOIST_TICK;
use sim::controller::Part;
use sim::ground::scene::F_SOLIDS;
use sim::slots::hands::transfer_at;

use super::super::turning::support_tests::{BOARD, board_fixture, mint_id, n, part, town};
use super::*;

const M: i64 = 1_000_000;

/// A driver waits for those on their way in for ten seconds in all, however many come one after the other; one told to wait
/// long ago waits anew.
#[test]
fn a_driver_waits_ten_seconds_in_all_for_those_on_their_way_in() {
    let mut since = 5 * M;
    let waits = [5, 9, 15, 16, 40, 65].map(|s| waits_on_for(&mut since, s * M));
    assert_eq!(waits, [true, true, true, false, false, false]);
    assert!(waits_on_for(&mut since, 66 * M));
    assert_eq!(since, 66 * M);
}

/// One who is on the way in, breaks off and starts again, over and over, holds a thing for those ten seconds and no longer.
#[test]
fn whoever_breaks_off_and_starts_again_holds_it_no_longer() {
    let at = Vec3::new(5_650_000, 0, -8 * M);
    let (mut e, _, c, _, thing) = on_its_way_past(Some(at));
    e.road.on.remove(&thing);
    let b = c.bodies().find(|b| b.pose.position == at).expect("them");
    let (who, (ground, there)) = (b.id, sim::index::place_of(b));
    let mut waits = |s: i64| {
        let comes = if s % 3 == 2 { vec![] } else { vec![who] };
        e.steer_leaves(thing, comes);
        let waits = e.still_comes(&c, (thing, there, ground), thing, (5 + s) * M);
        waits.is_some()
    };
    let held: Vec<i64> = (0..=30).filter(|s| waits(*s)).collect();
    assert_eq!(held, [0, 1, 3, 4, 6, 7, 9, 10]);
}

/// What the engine wrote is taken by the world.
fn taken(e: &Engine, tree: &mut Tree, mut out: Vec<Effect>) {
    for (e, n) in out.iter_mut().zip(tree.next()..) {
        e.envelope.sequence = n;
    }
    let part = part(&e.header, &out);
    tree.commit(&e.header, &part, &e.rules).expect("written");
}

/// `change` of `node`, by the world at `at`.
fn does(node: Id, at: Micros, change: Change) -> Effect {
    let rest = Rest::new();
    writes(node, at, Body::Changes(vec![ChangeRec { change, rest }]))
}

/// `body`, written by `node` for the world at `at`.
fn writes(node: Id, at: Micros, body: Body) -> Effect {
    Effect {
        envelope: Envelope {
            sequence: 0,
            at,
            cause: Cause::World,
            actor: Actor::World,
            audience: Audience::Everyone,
            node,
        },
        body,
        events: None,
        rest: Rest::new(),
    }
}

fn stands_at(ground: Id, position: Vec3, orientation: Quat) -> Place {
    Place {
        frame: Frame {
            node: ground,
            slot: None,
        },
        position,
        orientation,
        support: Support::Surface {
            surface: ground,
            height: 0,
        },
    }
}

/// A new thing `id` on the ground at `at`.
fn put(e: &Engine, tree: &mut Tree, (id, ground): (Id, Id), at: Vec3) {
    let new = Change::Create {
        node: id,
        kind: n(BOARD),
        pose: stands_at(ground, at, Quat::IDENTITY),
        audience: Audience::Everyone,
        fields: BTreeMap::new(),
    };
    taken(e, tree, vec![does(ground, 5_500_000, new)]);
}

/// Boxes of a thing, each `[x, z, half across, half along, turn, from, to]`, mm.
fn boxes(rows: &[[i64; 7]]) -> Value {
    let row = |r: &[i64; 7]| Value::Array(r.map(int).to_vec());
    Value::Array(rows.iter().map(row).collect())
}

/// Half a metre wide and nearly two long, with a place beside it to step off to.
fn make() -> Make {
    Make::new(
        &[about([275_000, 900_000])],
        vec![[-600_000, 0]],
        None,
        5 * M,
    )
    .expect("its size")
}

/// The open ground of `town` is what the things on it are driven over.
fn over(e: &mut Engine, town: &Town) {
    let (surface, tops) = town.open_ground().expect("a ground");
    e.road.ground = Some((town.ground, 0, surface, tops));
}

/// One that stands under a roof, a post of it close by, has only the post beside it: it has room there, and is told of no
/// box that hangs over it.
#[test]
fn i4932_a_roof_over_it_is_not_beside_it() {
    let (e, mut tree, _c, act) = board_fixture(None, 400_000, 0, 0, true, false);
    let ground = e.carries[&act.target.unwrap()].ground;
    let (thing, roof) = (mint_id(700), mint_id(701));
    let at = [0, 2_500_000];
    for (id, has) in [
        (thing, &[[0, 0, 175, 850, 0, 0, 900]][..]),
        (
            roof,
            &[
                [0, 0, 1_000, 1_500, 0, 2_500, 2_600],
                [700, 0, 50, 50, 0, 0, 2_500],
            ],
        ),
    ] {
        put(&e, &mut tree, (id, ground), Vec3::new(at[0], 0, at[1]));
        let solids = Change::Set {
            node: id,
            field: F_SOLIDS,
            to: boxes(has),
            by: None,
        };
        taken(&e, &mut tree, vec![does(id, 5_500_000, solids)]);
    }
    let town = town(&e, &tree, &act);
    let from = Pose { at, yaw: 0 };
    let ground = e.ground_for(&town, thing, &make(), from).unwrap();
    assert_eq!(ground.own.len(), 1);
    assert!(ground.near.iter().any(|b| b.y0 == 0), "the post");
    assert!(ground.near.iter().all(|b| b.y0 < 2 * M), "not the roof");
    assert!(ground.clear(&make(), from));
}

/// Two let go of a load that has a second box 1.5 m beside what they hold; a thing was put down just beyond that one.
/// They keep holding it and are told why, once, whether its landing goes through the walkers' maps or, as one that
/// could not be prepared, on the clock; once the thing has gone it goes down.
#[test]
fn i4932_a_load_waits_by_every_box_it_has() {
    for mapped in [true, false] {
        let (mut e, mut tree, mut c, act) = board_fixture(None, 400_000, 0, 0, true, false);
        let key = act.target.unwrap();
        let (load, ground) = (e.carries[&key].board, e.carries[&key].ground);
        let solids = Change::Set {
            node: load,
            field: F_SOLIDS,
            to: boxes(&[[0, 0, 1200, 100, 0, 0, 40], [0, 1500, 100, 100, 0, 0, 900]]),
            by: None,
        };
        taken(&e, &mut tree, vec![does(load, 5_500_000, solids)]);
        let town = town(&e, &tree, &act);
        let mut held = e.carries.remove(&key).unwrap();
        // On no map yet, so it stays booked till it goes.
        let thing = mint_id(700);
        put(&e, &mut tree, (thing, ground), Vec3::new(0, 0, 2_500_000));
        over(&mut e, &town);
        let at = Pose {
            at: [0, 2_500_000],
            yaw: 0,
        };
        e.road.parked.insert(thing, Swept::standing(&make(), at));
        let (_, end) = (held.release(&tree, 6_000_000, ground, None, "souls:partner-left"))
            .unwrap()
            .unwrap();
        let down = held.lower(&mut tree, end - HOIST_TICK, || unreachable!());
        assert!(!down.unwrap());
        held.log.parts.clear();
        let h = held.hoist.unwrap();
        e.carries.insert(key, held);
        if !mapped {
            e.landing_unmapped(key);
        }
        e.activities.next = tree.next();
        e.activities.stream.clear();
        let mut slots = Slots::new();
        for k in 0..3 {
            e.tick(&tree, &mut c, &mut slots, &town, end + k * HOIST_TICK);
            let kept = e.carries.get(&key).and_then(|k| k.hoist);
            let kept = kept.expect("SETUP or the box was not asked: still held");
            assert_eq!(kept.at, h.at, "mapped {mapped}, tick {k}");
            assert!(e.carry_ready.is_empty(), "no map is prepared meanwhile");
        }
        let told: Vec<_> = (e.out.iter())
            .flat_map(|e| e.events.iter().flatten())
            .filter(|e| e.name.as_str() == "souls:set-down-waiting")
            .map(|e| e.fields.get(&3).cloned())
            .collect();
        let why = Value::Bytes(GROUND_IN_USE.as_bytes().to_vec());
        assert_eq!(told, [Some(why)], "mapped {mapped}");
        e.road.parked.clear();
        let gone = |e: &Engine| match mapped {
            true => !e.carry_ready.is_empty(),
            false => !e.carries.contains_key(&key),
        };
        let lands = (3..40).any(|k| {
            e.tick(&tree, &mut c, &mut slots, &town, end + k * HOIST_TICK);
            gone(&e)
        });
        assert!(
            lands,
            "mapped {mapped}: it goes down once the thing has gone"
        );
    }
}

/// What the clock says of a load that waits is what the write says of it: with a thing on it, level, turned and tilted,
/// with something driven at many places about it.
#[test]
fn i4932_the_clock_and_the_write_judge_a_load_alike() {
    let (mut e, mut tree, _, act) = board_fixture(None, 400_000, 0, 0, true, false);
    let key = act.target.unwrap();
    let (load, ground) = (e.carries[&key].board, e.carries[&key].ground);
    // A post at one end of it, and a thing on it with a box of its own beside.
    let on_it = mint_id(701);
    let post = Change::Set {
        node: load,
        field: F_SOLIDS,
        to: boxes(&[[0, 0, 1200, 100, 0, 0, 40], [1100, 0, 50, 50, 0, 0, 1600]]),
        by: None,
    };
    let mut rules = e.rules.clone();
    let children = &mut rules.kinds.get_mut(BOARD).unwrap().children;
    children.insert(BOARD.split('@').next().unwrap().to_owned());
    e.rules = rules;
    let new = Change::Create {
        node: on_it,
        kind: n(BOARD),
        pose: stands_at(load, Vec3::new(-900_000, 40_000, 0), Quat::IDENTITY),
        audience: Audience::Everyone,
        fields: BTreeMap::from([(F_SOLIDS, boxes(&[[0, 700, 100, 100, 0, 0, 800]]))]),
    };
    let all = vec![does(load, 5_500_000, post), does(load, 5_500_000, new)];
    taken(&e, &mut tree, all);
    let town = town(&e, &tree, &act);
    over(&mut e, &town);
    let mut held = e.carries.remove(&key).unwrap();
    let thing = mint_id(702);
    let down = held.release(&tree, 6_000_000, ground, None, "souls:partner-left");
    down.unwrap().unwrap();
    // Leaning over by 53 degrees about its length's level cross axis: the post lies out beyond its end.
    let tilt = Quat::new(960_383_883, 0, 0, -480_191_942).expect("a turn");
    let turns = [Quat::IDENTITY, Quat::from_yaw_mdeg(37_000).unwrap(), tilt];
    let mut said = [0; 2];
    for turn in turns {
        let at = Vec3::new(0, 0, 0);
        held.hoist.as_mut().unwrap().rest = (ground, at, turn);
        let mut preview = tree.frozen();
        let there = stands_at(ground, at, turn);
        let goes = transfer_at(&e.header, load, Audience::Everyone, there, mint_id(704));
        let goes = goes.map(|(node, _, body)| writes(node, 6_000_000, body));
        taken(&e, &mut preview, goes.into());
        let [handle, on] = [load, ground].map(|id| tree.handle(id).unwrap());
        let there = solids_there(&tree, handle, (on, at, turn), on).unwrap();
        let written = boxes_on(&preview, ground, load);
        let keys =
            |all: &[Solid]| -> BTreeSet<_> { all.iter().map(|b| (b.ring, b.y0, b.y1)).collect() };
        assert!(written.len() >= 3, "SETUP: its own two and the other's");
        assert_eq!(keys(&there), keys(&written), "{turn:?}");
        // The outline alone may say no where the boxes do not: it is asked apart.
        let (ring, band) = held.lowering_outline(held.hoist.unwrap().to, 0).unwrap();
        let outline = Solid {
            y0: band[0],
            y1: band[1],
            ..about([0, 0])
        };
        let outline = Solid { ring, ..outline };
        for (x, z) in (-12..=12).flat_map(|x| (-12..=12).map(move |z| (x, z))) {
            let at = Pose {
                at: [x * 300_000, z * 300_000],
                yaw: 20_000,
            };
            let swept = Swept::standing(&make(), at);
            e.road.parked = BTreeMap::from([(thing, swept.clone())]);
            let clock = e.leaves_driven_room(&tree, &held, 6_000_000).is_ok();
            let write = e
                .clear_of_driven(&tree, &preview, &[load], 6_000_000)
                .is_ok();
            let outlined = in_the_way(&outline, None) && swept.needs(&outline.ring);
            assert_eq!(clock, write && !outlined, "{turn:?}, ({x}, {z})");
            said[usize::from(write)] += 1;
        }
    }
    println!("#4932 judged alike: {} no, {} yes", said[0], said[1]);
    assert!(said.iter().all(|n| *n > 100), "SETUP: {said:?}");
}

/// A thing on its way over the ground, with nothing written of it yet.
fn on_its_way() -> (Engine, Tree, Controller, Town, Id) {
    on_its_way_past(None)
}

/// [`on_its_way`], with somebody who stands at `third`.
fn on_its_way_past(third: Option<Vec3>) -> (Engine, Tree, Controller, Town, Id) {
    let (mut e, mut tree, c, act) = board_fixture(third, 400_000, 0, 0, true, false);
    let ground = e.carries[&act.target.unwrap()].ground;
    let thing = mint_id(703);
    put(&e, &mut tree, (thing, ground), Vec3::new(5 * M, 0, -8 * M));
    let town = town(&e, &tree, &act);
    over(&mut e, &town);
    let [from, to] = [-8 * M, 8 * M].map(|z| Pose {
        at: [5 * M, z],
        yaw: 0,
    });
    let course = way::course(&[from, to], &make(), |_| 0, 6_000_000).expect("a way");
    let table = course.load().expect("it loads");
    let ground = e.ground_for(&town, thing, &make(), from).expect("a ground");
    let order = Order {
        by: act.body,
        to: to.at,
        does: Does::Goes,
        ways: 0,
        near: 0,
        stands: None,
    };
    let going = Moving {
        make: make(),
        table,
        placed: 0,
    };
    let drive = Drive {
        going,
        course,
        order,
        ground,
        judged: (0, 0),
        looks: Looks::No,
        unwritten: true,
        ends: false,
    };
    e.road.on.insert(thing, drive);
    (e, tree, c, town, thing)
}

/// Where `out` puts a thing down.
fn put_at(out: &[Effect]) -> Option<Vec3> {
    out.iter().find_map(|e| match &e.body {
        Body::Transfer(TransferRec::Leave { pose, .. }) => Some(pose.position),
        _ => None,
    })
}

/// What the world writes of one thing on its way stands or falls by itself: all that puts it down together, apart from
/// another's and from anything else of that tick.
#[test]
fn i4932_what_is_written_of_each_on_its_way_stands_or_falls_by_itself() {
    let (mut e, mut tree, c, town, thing) = on_its_way();
    let mut slots = Slots::new();
    e.drives_tick(&tree, &c, &mut slots, &town, 6_050_000);
    let out = std::mem::take(&mut e.out);
    assert_eq!(e.each_on_its_way(&out), vec![Some(thing); out.len()]);
    taken(&e, &mut tree, out);
    e.road.on.get_mut(&thing).unwrap().ends = true;
    e.drives_tick(&tree, &c, &mut slots, &town, 6_100_000);
    let mut out = std::mem::take(&mut e.out);
    let its = out.len();
    assert!(
        its >= 3 && put_at(&out).is_some(),
        "a leave, an arrive, its fields"
    );
    // Something else on the same ground, and a change of two things at once, one of them this.
    let other = mint_id(705);
    let new = Change::Create {
        node: other,
        kind: n(BOARD),
        pose: stands_at(town.ground, Vec3::new(20 * M, 0, 0), Quat::IDENTITY),
        audience: Audience::Everyone,
        fields: BTreeMap::new(),
    };
    out.push(does(town.ground, 6_100_000, new));
    out.push(does(thing, 6_100_000, Change::Remove { node: other }));
    let whose = e.each_on_its_way(&out);
    assert_eq!(whose[..its], vec![Some(thing); its]);
    assert_eq!(whose[its..], [None, None]);
    // By itself the world takes it.
    out.truncate(its);
    taken(&e, &mut tree, out);
    assert_eq!(order_in(&tree, thing), None, "it stands");
}

fn order_in(tree: &Tree, thing: Id) -> Option<Order> {
    order_of(tree.node(tree.handle(thing)?)?.fields())
}

/// The world does not take what a thing on its way does: it is written again at each tick, said once and counted; after
/// three times the thing is to be put down, and that is written until it is taken. Then nothing more is written.
#[test]
fn i4932_what_was_not_written_is_tried_again_and_ends_with_it_put_down() {
    let (mut e, mut tree, c, town, thing) = on_its_way();
    let mut slots = Slots::new();
    let why = refusal("test.not-taken", "the world did not take it");
    let mut now = 6_000_000;
    let mut tick = |e: &mut Engine, slots: &mut Slots, tree: &Tree| {
        now += HOIST_TICK;
        e.out.clear();
        e.drives_tick(tree, &c, slots, &town, now);
        std::mem::take(&mut e.out)
    };
    let leaves = |out: &[Effect]| put_at(out).is_some();
    let out = tick(&mut e, &mut slots, &tree);
    taken(&e, &mut tree, out);
    assert!(order_in(&tree, thing).is_some(), "SETUP: it goes");
    assert!(
        tick(&mut e, &mut slots, &tree).is_empty(),
        "nothing more to say"
    );

    let counted = UNWRITTEN.load(Ordering::Relaxed);
    let d = e.road.on.get_mut(&thing).unwrap();
    d.does(Does::Stops { on: None });
    // Refused three times: written again each time, still on its way.
    for k in 0..TRIES {
        let out = tick(&mut e, &mut slots, &tree);
        assert!(!out.is_empty() && !leaves(&out), "try {k}");
        assert_eq!(e.drives_unwritten(&out, &why), k > 0, "said once");
        assert!(e.driving());
    }
    // Then it is put down; that is refused twice too, and it stays on its course for the world until it is taken. It
    // stands from the first try on, and nobody gets off before the world has it there.
    let mut stands = None;
    for _ in 0..2 {
        let out = tick(&mut e, &mut slots, &tree);
        assert!(leaves(&out), "it is put down");
        let at = put_at(&out);
        assert_eq!(*stands.get_or_insert(at), at, "each time at the same place");
        assert!(e.puts_down(thing));
        assert!(slots.is_put_down(thing) && slots.leavable(thing, 7_000_000).is_err());
        assert!(e.drives_unwritten(&out, &why), "said already");
        assert!(order_in(&tree, thing).is_some());
    }
    let out = tick(&mut e, &mut slots, &tree);
    assert_eq!(Some(put_at(&out)), stands);
    let z = stands.flatten().expect("where it stands").z;
    assert!(
        z > -8 * M && z < 7 * M,
        "SETUP: it was on its way there: {z}"
    );
    // Something else in the same part: that is said, as it always was.
    let mut more = out.clone();
    more.push(does(town.ground, 7_000_000, Change::Remove { node: thing }));
    assert!(!e.drives_unwritten(&more, &why));
    let out = tick(&mut e, &mut slots, &tree);
    taken(&e, &mut tree, out);
    assert_eq!(order_in(&tree, thing), None, "it stands");
    assert!(tick(&mut e, &mut slots, &tree).is_empty());
    assert!(!e.driving() && e.road.tries.is_empty() && e.road.refused.is_empty());
    let n = UNWRITTEN.load(Ordering::Relaxed) - counted;
    assert!(n >= u64::from(TRIES) + 3, "each is counted: {n}");
    let mut health = String::new();
    json(&mut health);
    assert!(
        health.starts_with(",\"driven\":{\"unwritten\":"),
        "{health}"
    );
}

/// One whose setting off was not taken never went: it stands where it stood, and nobody walks into it there.
#[test]
fn i4932_one_whose_setting_off_was_not_written_stands_where_it_stood() {
    let (mut e, tree, c, town, thing) = on_its_way();
    let mut slots = Slots::new();
    let why = refusal("test.not-taken", "the world did not take it");
    e.drives_tick(&tree, &c, &mut slots, &town, 6_050_000);
    let out = std::mem::take(&mut e.out);
    assert!(!e.drives_unwritten(&out, &why));
    e.drives_tick(&tree, &c, &mut slots, &town, 6_100_000);
    assert!(e.out.is_empty() && !e.driving());
    assert_eq!(slots.driven_at(thing, 6_100_000), None);
}

/// Somebody wants to go on where a thing needs the ground that waits, and then looks for another way. They say until when
/// it waits, then that they wait still, with no end known, and nothing more however long it looks: their walk is as any
/// other that something is in the way of. Once it goes on an end is known again, and it is gone by then.
#[test]
fn i4932_whoever_waits_with_no_end_in_sight_says_so_once() {
    let at = Vec3::new(5_650_000, 0, -8 * M);
    let (mut e, tree, mut c, town, thing) = on_its_way_past(Some(at));
    let who = c.bodies().find(|b| b.pose.position == at).expect("them").id;
    let legs = SkillShape {
        name: Name::new("test:legs").expect("a name"),
        claims: vec![Want::All(Class::Locomotion)],
        blocks: Vec::new(),
        cancelled_by: Vec::new(),
    };
    let driver = c.claim(who, &legs).expect("their legs");
    let goes = Part::Velocity(Vec3::new(-1_000_000, 0, 0), Mode::Surface);
    c.set(who, driver, goes).expect("they want to go on");
    let mut slots = Slots::new();
    let start = 6_000_000;
    let until = start + WAITS;
    let d = e.road.on.get_mut(&thing).unwrap();
    d.clock(start, 0, 0);
    d.does(Does::Waits {
        since: start,
        until,
        on: None,
        round: true,
    });
    d.looks = Looks::Out(None);
    let mut now = start;
    // Each tick up to `to`, and at each of them whether their walk is held to be one that lets something by.
    let mut ticks = |e: &mut Engine, to: Micros| {
        let mut said = Vec::new();
        let mut stands = Vec::new();
        while now < to {
            now += HOIST_TICK;
            e.out.clear();
            e.drives_tick(&tree, &c, &mut slots, &town, now);
            stands.push((now, e.let_by().contains(&who)));
            for out in std::mem::take(&mut e.out) {
                let Body::Changes(cs) = out.body else {
                    continue;
                };
                for change in cs {
                    if let Change::Set {
                        node, field, to, ..
                    } = change.change
                        && (node, field) == (who, F_LETS_BY)
                        && let Value::Map(m) = to
                    {
                        let us = |k| m.get(&k).and_then(as_int);
                        said.push((now, m.get(&1).cloned(), us(2), us(3)));
                    }
                }
            }
        }
        (said, stands)
    };
    let (first, stands) = ticks(&mut e, until + 100 * HOIST_TICK);
    println!("#4932 while it looks they said: {first:?}");
    let by = Some(thing.to_value());
    let since = Some(start + HOIST_TICK);
    assert_eq!(
        first,
        [
            (start + HOIST_TICK + LOOKS, by.clone(), since, Some(until)),
            (until, by.clone(), since, None),
        ],
        "until when, and then that no end of it is known"
    );
    assert!(stands.iter().all(|&(t, lets)| lets == (t < until)));
    let from = until + 100 * HOIST_TICK;
    let d = e.road.on.get_mut(&thing).unwrap();
    d.looks = Looks::No;
    d.does(Does::Goes);
    d.clock(from, FULL_RATE, d.going.brakes());
    let (then, _) = ticks(&mut e, from + 6 * M);
    println!("#4932 and as it goes: {then:?}");
    let [(_, name, _, Some(end)), (gone, None, None, None)] = &then[..] else {
        panic!("until when, and that it has gone by: {then:?}")
    };
    assert!(name == &by && gone <= end, "{then:?}");
}

/// Beside the thing of [`on_its_way`] another that goes from `from` to `to`; both stand from `start` on and wait, each for
/// whom it finds in its way.
fn two_that_wait(from: Pose, to: Pose, start: Micros) -> (Engine, Tree, Controller, Town, [Id; 2]) {
    let (mut e, mut tree, c, town, one) = on_its_way();
    let two = mint_id(704);
    let at = Vec3::new(from.at[0], 0, from.at[1]);
    put(&e, &mut tree, (two, town.ground), at);
    let course = way::course(&[from, to], &make(), |_| 0, start).expect("a way");
    let d = Drive {
        going: Moving {
            make: make(),
            table: course.load().expect("it loads"),
            placed: from.yaw,
        },
        course,
        order: Order {
            to: to.at,
            ..e.road.on[&one].order
        },
        ground: e.ground_for(&town, two, &make(), from).expect("a ground"),
        judged: (0, 0),
        looks: Looks::No,
        unwritten: true,
        ends: false,
    };
    e.road.on.insert(two, d);
    for d in e.road.on.values_mut() {
        d.clock(start, 0, 0);
        d.does(Does::Waits {
            since: start,
            until: start + WAITS,
            on: None,
            round: false,
        });
    }
    (e, tree, c, town, [one, two])
}

/// Thing `id` looks whether it can go on at `now`: what it does then, and whether it looks for a way round.
fn looks_at(e: &mut Engine, tree: &Tree, c: &Controller, id: Id, now: Micros) -> (Does, bool) {
    let mut d = e.road.on.remove(&id).expect("on its way");
    let phase = d.going.span(now)[0];
    e.drive_waits(tree, c, id, &mut d, phase, now);
    let said = (d.order.does, d.looks == Looks::Ask((d.order.to, 0), None));
    e.road.on.insert(id, d);
    said
}

/// Another drives in the way of one that waits, and never gets out of it: that one waits 20 s in all, a look for a way
/// round that comes back meanwhile is none, and then it looks for one; where there is none it is put down, and says for
/// whom.
#[test]
fn i4932_a_wait_for_one_that_drives_by_ends_even_if_that_never_does() {
    let start = 6_000_000;
    let [from, to] = [5 * M, 11 * M].map(|x| Pose {
        at: [x, -6_650_000],
        yaw: 90_000,
    });
    let (mut e, tree, c, town, [one, two]) = two_that_wait(from, to, start);
    // It drives, so slowly that it is where it was all the time.
    let d = e.road.on.get_mut(&two).unwrap();
    d.clock(start, 1, 0);
    d.does(Does::Goes);
    let end = start + WAITS_BY;
    for now in (start + LOOKS..end).step_by(LOOKS as usize) {
        let (does, round) = looks_at(&mut e, &tree, &c, one, now);
        let Does::Waits {
            since, until, on, ..
        } = does
        else {
            panic!("{does:?} at {now}")
        };
        assert!(!round && since == start && on == Some(two), "{does:?}");
        assert!(until > now && until <= end, "{does:?} at {now}");
    }
    let mut slots = Slots::new();
    let mut back = |e: &mut Engine, now: Micros| {
        let d = e.road.on.get_mut(&one).unwrap();
        d.looks = Looks::Out(None);
        let (from, to) = (d.going.at(now), d.order.to);
        let none = (one, from, to, Found::None(None));
        e.way_round(&tree, &c, &mut slots, &town, none, now);
        let d = &e.road.on[&one];
        (d.order.does, d.order.ways)
    };
    e.road.on.get_mut(&one).unwrap().order.ways = 1;
    let (does, ways) = back(&mut e, end - LOOKS);
    assert!(matches!(does, Does::Waits { round: false, .. }), "{does:?}");
    assert_eq!(ways, 0, "that look was none");
    let (does, round) = looks_at(&mut e, &tree, &c, one, end);
    assert!(round, "it looks for a way round after all: {does:?}");
    assert_eq!(back(&mut e, end), (Does::Stops { on: Some(two) }, 1));
}

/// Two that stand in each other's way: the one with the lesser id looks for a way round, the other one waits for it, and
/// looks itself once it has waited 20 s in all.
#[test]
fn i4932_of_two_in_each_others_way_one_goes_first() {
    let start = 6_000_000;
    let [from, to] = [-5_900_000, -12 * M].map(|z| Pose {
        at: [5 * M, z],
        yaw: 180_000,
    });
    let (mut e, tree, c, _, both) = two_that_wait(from, to, start);
    let [first, then] = [both[0].min(both[1]), both[0].max(both[1])];
    let mut asks: BTreeMap<Id, Micros> = BTreeMap::new();
    for now in (start + LOOKS..=start + WAITS_BY).step_by(LOOKS as usize) {
        for id in both {
            if !asks.contains_key(&id) && looks_at(&mut e, &tree, &c, id, now).1 {
                asks.insert(id, now);
            }
        }
    }
    println!("#4932 they look for a way round at {asks:?}");
    let when = [(first, start + WAITS), (then, start + WAITS_BY)];
    assert_eq!(asks, BTreeMap::from(when));
}

/// How far from the point another place will do, in the tests of two steered to one.
const NEAR: i64 = 6 * M;

/// Two on their way to one point that let them stand near it: the first comes to stand at it, and the other looks for a
/// way round; with the way on from where that stands to `end`.
fn two_to_one(end: Pose) -> (Engine, Tree, Controller, Town, [Id; 2], (Pose, Found)) {
    let start = 6_000_000;
    let from = Pose {
        at: [8 * M, -8 * M],
        yaw: 0,
    };
    let (mut e, tree, c, town, [one, two]) = two_that_wait(from, end, start);
    for d in e.road.on.values_mut() {
        (d.order.to, d.order.near) = ([5 * M, 8 * M], NEAR);
    }
    let d = e.road.on.get_mut(&two).unwrap();
    d.looks = Looks::Out(None);
    let is = d.going.at(start + WAITS);
    (
        e,
        tree,
        c,
        town,
        [one, two],
        (is, Found::Way(vec![is, end])),
    )
}

/// A way that comes back to a place another comes to stand at by now is not gone: the next place is looked for, no more
/// often than any way round, and then it is put down. Whichever of the two came back first: of two that were searched at
/// once the first taken holds the place.
#[test]
fn i4932_a_place_taken_while_its_way_was_searched_is_not_gone_to() {
    let end = Pose {
        at: [5 * M, 8 * M],
        yaw: 0,
    };
    let (mut e, tree, c, town, [one, two], (from, found)) = two_to_one(end);
    let mut slots = Slots::new();
    let now = 6_000_000 + WAITS;
    let to = e.road.on[&two].order.to;
    let mut back = |e: &mut Engine, id: Id, from: Pose, found: &Found| {
        let d = e.road.on.get_mut(&id).unwrap();
        (d.looks, d.unwritten) = (Looks::Out(None), false);
        e.way_round(
            &tree,
            &c,
            &mut slots,
            &town,
            (id, from, to, found.clone()),
            now,
        );
        let d = &e.road.on[&id];
        assert!(d.unwritten, "a world started anew goes on from there");
        (d.looks, d.order.ways, d.order.does)
    };
    for ways in 1..=WAYS_MOST {
        let (looks, n, does) = back(&mut e, two, from, &found);
        assert_eq!((looks, n), (Looks::Ask((to, NEAR), None), ways), "{does:?}");
    }
    let (looks, _, does) = back(&mut e, two, from, &found);
    assert!(looks == Looks::No && matches!(does, Does::Stops { .. }));
    // The first is steered away, or is told to stop where it is: it comes to stand there no more.
    let (mut e, tree, c, town, [_, two], (from, found)) = two_to_one(end);
    e.road.on.get_mut(&one).unwrap().order.does = Does::Stops { on: None };
    let mut slots = Slots::new();
    e.way_round(&tree, &c, &mut slots, &town, (two, from, to, found), now);
    let d = &e.road.on[&two];
    assert!(d.order.does == Does::Goes && d.order.stands == Some(end.at));
    // Now the first's own way there comes back late: the other holds the place.
    let d = e.road.on.get_mut(&one).unwrap();
    d.does(Does::Waits {
        since: now - WAITS,
        until: now,
        on: None,
        round: true,
    });
    d.looks = Looks::Out(None);
    let from = d.going.at(now);
    let late = (one, from, to, Found::Way(vec![from, end]));
    e.way_round(&tree, &c, &mut slots, &town, late, now);
    let d = &e.road.on[&one];
    assert_eq!(d.looks, Looks::Ask((to, NEAR), None), "{:?}", d.order);
}

/// What comes to stand near a point: each on its way where that ends, or where it brakes to a stand; and never what only
/// goes by there.
#[test]
fn i4932_only_where_another_ends_is_kept_from_whoever_comes_to_stand() {
    let end = Pose {
        at: [8 * M, 20 * M],
        yaw: 0,
    };
    let (mut e, tree, _, town, [one, two], _) = two_to_one(end);
    let (slots, now) = (Slots::new(), 6_000_000);
    let to = [5 * M, 8 * M];
    let about = |e: &Engine, id: Id| -> Vec<Pose> {
        let all = e.parked_about(&tree, &slots, &town, (id, to), now);
        all.iter().map(|p| p.at).collect()
    };
    assert_eq!(about(&e, one), [end], "past there, not at it");
    let order = |e: &Engine, id: Id| e.road.on[&id].order;
    let poses = |x: i64| {
        [
            Pose {
                at: [x, -8 * M],
                yaw: 0,
            },
            Pose {
                at: [x, 8 * M],
                yaw: 0,
            },
        ]
    };
    let goes = |e: &Engine, x: i64, near: i64| {
        let order = Order {
            near,
            ..order(e, one)
        };
        e.leaves_room(&tree, &slots, &town, (one, &make(), order), &poses(x), now)
    };
    assert!(goes(&e, 8 * M, NEAR), "the other goes by there");
    e.road
        .on
        .get_mut(&two)
        .unwrap()
        .does(Does::Stops { on: None });
    let is = about(&e, one);
    assert_eq!(is, [e.road.on[&two].going.at(now)], "it stops where it is");
    // Put down and not on the walkers' map yet it holds its place, for whoever may stand elsewhere.
    let there = Pose {
        at: [5 * M, 8 * M],
        yaw: 0,
    };
    let d = e.road.on.remove(&two).unwrap();
    e.road
        .parked
        .insert(two, Swept::standing(&d.going.make, there));
    assert_eq!(about(&e, one), [there]);
    assert!(!goes(&e, 5 * M, NEAR) && goes(&e, 5 * M, 0) && goes(&e, 9 * M, NEAR));
}

/// What a steer lets the thing do is read again as it was written; one without another place is written as ever.
#[test]
fn i4932_how_near_will_do_is_kept_with_the_order() {
    let (e, _, _, _, thing) = on_its_way();
    let order = e.road.on[&thing].order;
    let Value::Map(m) = order.to_value() else {
        panic!("a map")
    };
    assert_eq!(m.keys().copied().collect::<Vec<_>>(), [1, 5, 6]);
    let near = Order {
        near: NEAR,
        stands: Some([4 * M, 3 * M]),
        ..order
    };
    for o in [order, near] {
        assert_eq!(Order::read(&o.to_value()), Some(o));
    }
    let far = |v: i64| super::near(&BTreeMap::from([(2, int(v))])).ok();
    assert_eq!(super::near(&BTreeMap::new()).ok(), Some(0));
    assert_eq!([far(-1), far(NEAR), far(9 * M)], [None, Some(NEAR), None]);
}
