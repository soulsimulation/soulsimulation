//! #8772: two bodies meet on a cottage's stair, at its foot and at its top, in each of Eden's eleven cottages whose stair
//! line turns clear of the wall. One goes up and one comes down, to where the other set out; the second sets out at ten
//! moments from before the first to after it. Both arrive, and neither comes nearer than the walk lets one pass a body
//! that gives way to it: one personal radius and the slack. Held head-on they do come that near, on the line before the
//! turn as on this one: no more often than on that line ([`CLOSE`]). The walk's way round is #8875's.
//!
//! `cargo test -p sim --release --test stair_meeting -- --ignored --nocapture`, with Eden's exported facts file.

mod common;

use common::{arrived, dist, humanoid, id, walk};
use import_eden::{F_DEF, F_LEVEL, FLOOR};
use replica::encode::Value;
use replica::host::{F_GIVES_WAY, F_SHOULDER};
use replica::ids::Id;
use replica::kinds::sizes::{Build, Size};
use replica::pose::{Frame, Quat, Vec3};
use replica::world_model::plain;
use sim::host::Runner;
use sim::unstick::Ladder;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};

const SPEED: i64 = 1_400_000; // µm a second
const TICK: i64 = 50_000; // µs
/// What the walk's guard keeps between two walking bodies, and what it keeps from one that gives way, each a millimetre off
/// for its rounding (`skills::route`).
const ROOM: i64 = 2 * skills::route::ROOM + skills::route::SLACK - 1_000;
const PASSING: i64 = skills::route::ROOM + skills::route::SLACK - 1_000;
/// How many of the 110 meetings of standard bodies came inside [`ROOM`] on the line before the turn. Not a goal: #8875 is
/// to bring it to none.
const CLOSE: usize = 71;
/// How near the replayed meeting may come, µm, and for how many ticks inside [`ROOM`] (#9192): the strip the two meet
/// on leaves their centres 318 mm, one on each edge, so the bar is what that ground allows, not the room.
const STRIP: i64 = 300_000;
const BRUSH: i64 = 5;
/// How many ticks after the one going up the one coming down sets out, every second: before it, so that they meet at the
/// foot, to after it, at the top.
const STARTS: [i64; 10] = [-80, -60, -40, -20, 0, 20, 40, 60, 80, 100];
/// The cottages: name, and where each stands (x, z; mm).
const COTTAGES: [(&str, i64, i64); 11] = [
    ("artists-studio-2", -60_915, -81_575),
    ("artists-studio-4", -87_904, -82_262),
    ("artists-studio-8", -66_317, -117_544),
    ("cliff-house-7", 263_188, 114_088),
    ("cliff-house-13", 269_069, 127_180),
    ("cliff-house-15", 277_211, 114_004),
    ("cliff-house-21", 291_267, 107_292),
    ("cliff-house-24", 297_918, 99_759),
    ("cliff-house-25", 298_582, 113_080),
    ("hillside-home-1", 181_517, -70_769),
    ("hillside-home-15", 251_929, -1_584),
];

fn frame(node: Id) -> Frame {
    Frame { node, slot: None }
}

/// Every meeting of two bodies of `size` in `cottage`, one for each of [`STARTS`] that `only` names (all of them when it
/// names none): what goes wrong. `close` counts those that come inside [`ROOM`]; `floor` is the nearest the two may come. One town for all
/// of them (loading Eden is most of a meeting's time): a meeting has a runner and two bodies of its own, and leaves
/// nothing in the town that a later one reads.
fn meetings(
    text: &str,
    (what, x, z): (&str, i64, i64),
    size: Size,
    close: &AtomicUsize,
    (only, floor): (Option<i64>, i64),
) -> Vec<String> {
    let mut out = Vec::new();
    // One meeting alone, its two bodies printed as they go: MEET="cliff-house-7 Medium 0".
    let alone = std::env::var("MEET").ok();
    let im = import_eden::load(text).expect("Eden loads");
    let ids: Vec<Id> = im.nodes.values().copied().collect();
    let (mut t, _) = common::town_of(im, b"souls/stair-meeting/1");
    t.prepare_classes([size]).unwrap();
    let h = (ids.iter())
        .filter_map(|&n| t.tree.handle(n))
        .find(|&h| {
            t.tree.node(h).is_some_and(|n| {
                matches!(n.fields().get(&F_DEF), Some(Value::Bytes(d)) if d.starts_with(b"core-cottage@"))
                    && n.place().is_some_and(|p| {
                        (p.position.x / 1000 - x).abs() < 50 && (p.position.z / 1000 - z).abs() < 50
                    })
            })
        })
        .unwrap_or_else(|| panic!("{what}"));
    let mut floors: BTreeMap<u64, Id> = BTreeMap::new();
    for &c in t.tree.children(h).unwrap() {
        let n = t.tree.node(c).unwrap();
        if let Some(Value::Uint(l)) = n.fields().get(&F_LEVEL)
            && plain(n.kind().as_str()) == FLOOR
        {
            floors.insert(*l, n.id());
        }
    }
    let (f0, f1) = (floors[&0], floors[&1]);
    // The place nearest the middle of a floor that its ground gives a body of this size, on a 50 mm lattice.
    let middle = |f: Id| -> Vec3 {
        let ground = &t.surfaces_for(size).unwrap()[&f];
        (-70..=70i64)
            .flat_map(|i| (-70..=70i64).map(move |j| Vec3::new(i * 50_000, 0, j * 50_000)))
            .filter(|p| ground.place(id(1), frame(f), *p, Quat::IDENTITY).is_ok())
            .min_by_key(|p| dist(*p, Vec3::ZERO))
            .unwrap_or_else(|| panic!("{what}: a standing point for {size:?}"))
    };
    let (low, high) = (middle(f0), middle(f1));
    for (n, start) in STARTS.into_iter().enumerate() {
        if only.is_some_and(|o| o != start)
            || alone
                .as_ref()
                .is_some_and(|m| *m != format!("{what} {size:?} {start}"))
        {
            continue;
        }
        let mut r = Runner::new(TICK);
        let mut ladder = Ladder::new();
        let build = Build {
            size,
            ..Build::STANDARD
        };
        let [up, down] = [(1, f0, low), (2, f1, high)].map(|(k, f, at)| {
            let body = t.surfaces_for(size).unwrap()[&f]
                .place_built(id(10 * n as u64 + k), frame(f), at, Quat::IDENTITY, build)
                .unwrap_or_else(|e| panic!("{what} {size:?}: {}: {}", e.name, e.detail));
            t.set_class(body.id, size);
            r.controller.add_built(humanoid(), body, build).unwrap();
            body
        });
        // A body the stair does not take is refused a way up by name: it meets nobody there.
        if let Err(e) = t.plan_with_metrics(&up, f1, high) {
            println!("REFUSED {what} {size:?}: {}: {}", e.name, e.detail);
            assert!(size > Size::Standard, "{what} {size:?}: {}", e.detail);
            return out;
        }
        let first = start.min(0);
        let mut asks = vec![(-first, up, f1, high), (start - first, down, f0, low)];
        let (mut ticks, mut met, mut inside, mut at_floor) = (0i64, i64::MAX, 0i64, None);
        while (!asks.is_empty() || !ladder.done(&r)) && ticks < 12_000 {
            while let Some(k) = asks.iter().position(|a| a.0 <= ticks) {
                let (_, body, f, goal) = asks.remove(k);
                let legs = walk(&mut r, &mut t, body, SPEED, f, goal).unwrap_or_else(|e| {
                    panic!("{what} {size:?}: no way: {}: {}", e.name, e.detail)
                });
                ladder.add(body.id, body.id, SPEED, f, goal, legs);
            }
            ladder
                .step(&mut r, &mut t)
                .unwrap_or_else(|e| panic!("{}: {}", e.name, e.detail));
            ticks += 1;
            let [a, b] = [up.id, down.id].map(|b| r.controller.body(b).unwrap().pose);
            // Across the storeys each stands in its own floor's frame, at its own height: only the same floor counts, or a
            // body on the stair near one on a floor, in the building's frame, which both floors share.
            let (p, q) = (a.position, b.position);
            if alone.is_some() && ticks % 5 == 0 {
                let of = |k: Id, f: u64| r.fields.get(&k).is_some_and(|m| m.contains_key(&f));
                let show = |k: Id, p: Vec3, n: Id| {
                    format!(
                        "({}, {}, {}) floor {:?}{}{}{}",
                        p.x / 1000,
                        p.y / 1000,
                        p.z / 1000,
                        floors.values().position(|f| *f == n),
                        if r.controller.carried(k) {
                            " carried"
                        } else {
                            ""
                        },
                        if of(k, F_GIVES_WAY) { " gives way" } else { "" },
                        if of(k, F_SHOULDER) { " shoulder" } else { "" }
                    )
                };
                println!(
                    "{ticks}: up {}; down {}; {} mm",
                    show(up.id, p, a.frame.node),
                    show(down.id, q, b.frame.node),
                    dist(Vec3::new(p.x, 0, p.z), Vec3::new(q.x, 0, q.z)) / 1000
                );
            }
            if (p.y - q.y).abs() < 1_500_000 {
                let apart = dist(Vec3::new(p.x, 0, p.z), Vec3::new(q.x, 0, q.z));
                if apart < met {
                    (met, at_floor) = (apart, floors.values().position(|f| *f == a.frame.node));
                }
                inside += i64::from(apart < ROOM);
            }
        }
        let both = [up.id, down.id].map(|b| arrived(&r, b).is_some());
        println!(
            "MEET {what} {size:?} {start} nearest={} floor={at_floor:?} inside={} both={both:?} in {} s",
            met / 1000,
            inside * TICK / 1000,
            ticks * TICK / 1_000_000
        );
        close.fetch_add(usize::from(inside > 0), Ordering::Relaxed);
        // One meeting replayed is held to its time inside the room as well: a few ticks, never a stand there.
        if met < floor || both != [true; 2] || (only.is_some() && inside > BRUSH) {
            out.push(format!(
                "{what}, {size:?}, {start} ticks: {} mm apart at the nearest, arrived {both:?}, {:?}",
                met / 1000,
                [up.id, down.id].map(|b| r.ended.get(&b))
            ));
        }
    }
    out
}

#[test]
#[ignore = "needs Eden's exported facts file"]
fn i8772_two_bodies_meet_on_a_cottages_stair() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../.local/import-eden/eden-2026.facts.json"
    );
    let text = std::fs::read_to_string(path).expect("export Eden's facts first");
    let jobs: Vec<_> = (COTTAGES.iter())
        .flat_map(|&c| [Size::Standard, Size::Medium].map(|s| (c, s)))
        .collect();
    let alone = std::env::var("MEET").ok();
    let jobs: Vec<_> = (jobs.into_iter())
        .filter(|(c, s)| {
            alone
                .as_ref()
                .is_none_or(|m| m.starts_with(&format!("{} {s:?} ", c.0)))
        })
        .collect();
    let (next, close) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let out: Vec<String> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..8)
            .map(|_| {
                scope.spawn(|| {
                    let mut out = Vec::new();
                    while let Some(&(cottage, size)) =
                        jobs.get(next.fetch_add(1, Ordering::Relaxed))
                    {
                        out.extend(meetings(&text, cottage, size, &close, (None, PASSING)));
                    }
                    out
                })
            })
            .collect();
        (workers.into_iter())
            .flat_map(|w| w.join().unwrap())
            .collect()
    });
    assert!(out.is_empty(), "{out:#?}");
    let close = close.into_inner();
    println!("CLOSE {close}");
    assert!(
        close <= CLOSE,
        "{close} meetings inside the room, {CLOSE} on the line before"
    );
}

/// #9192: the meeting that stood for good once a turned step was refused (#8875, PR 9145), replayed: `cliff-house-25`,
/// medium bodies, the one coming down setting out 100 ticks after the one going up. Each asks a step along the upper
/// floor's wall that the wall turns toward the other. Both arrive: the one bound for the link the other came out of
/// gives way, steps to the edge of the strip and stands, and the other passes along the far edge, no nearer than the
/// strip allows ([`STRIP`]; 278 mm and 1.8 s inside the room on main).
#[test]
#[ignore = "needs Eden's exported facts file"]
fn i9192_a_meeting_between_a_wall_and_a_body_is_replayed() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../.local/import-eden/eden-2026.facts.json"
    );
    let text = std::fs::read_to_string(path).expect("export Eden's facts first");
    let cottage = (COTTAGES.iter())
        .find(|c| c.0 == "cliff-house-25")
        .expect("the cottage");
    let close = AtomicUsize::new(0);
    let out = meetings(&text, *cottage, Size::Medium, &close, (Some(100), STRIP));
    assert!(out.is_empty(), "{out:#?}");
}
