//! Many things taken away in one edit, and brought back in one step (#10130): on Eden, what the edit's checker does for
//! 10 to 256 small things (the most one edit names) that stand free on the open ground, spread over all of it.
//!
//! - **As the checker does it**: the edit is checked (`replica::edit::check`) and planned (`sim::edit::plan_classes`)
//!   on a town that keeps every body size's ground, committed through the history, the ground its guard cut installed on
//!   the town, then undone: the undo's effects found (`History::preview`), guarded (`guard_kept_classes`) on the town as
//!   it is now, written and installed.
//! - **What it prints**: how long each took, whether the ground was built whole and why, and a digest of what came of
//!   it: every body size's map and buildings after the edit and after the undo. Two builds that print the same digests
//!   leave the same ground.
//! - **What it asks** (`MANY_WHOLE=1`): the kept guard judges bodies spread over the ground, among them some that stand
//!   by what is taken away, as the guard that builds the whole ground does.
//!
//! `cargo test -p sim --release --test many_at_once -- --ignored --nocapture`, with Eden's facts exported
//! (`v2/tools/import-eden/README.md`). `MANY=50,150` names the counts.

// Times its own runs: the wall-clock rule (K7) binds the engine, not this test.
#![allow(clippy::disallowed_methods)]

mod common;

use import_eden::F_SOLIDS;
use replica::apply::Replica;
use replica::edit::{Edit, Op, Ref, World, check};
use replica::effects::{Actor, Effect, Part};
use replica::encode::{Value, encode};
use replica::ids::{Id, Minter, Scope, sha256};
use replica::kinds::sizes::Size;
use replica::pose::{Frame, Pose, Quat, Support, Vec3};
use sim::edit::safety::{self, Guard, Known, Who, guard_for, guard_kept_classes};
use sim::edit::undo::{Before, History, When};
use sim::links::{Building, Doors};
use sim::routes::{ALL, Map};
use sim::walk::town::{Rebuilt, Town};
use std::collections::BTreeMap;
use std::time::Instant;

const CLASSES: [Size; 4] = [Size::Small, Size::Medium, Size::Large, Size::Giant];

struct Eden {
    live: Replica,
    town: Town,
    ground: Id,
    world: World,
}

fn eden() -> Eden {
    let path = std::env::var("EDEN_FACTS").unwrap_or_else(|_| {
        format!(
            "{}/../../../.local/import-eden/eden-2026.facts.json",
            env!("CARGO_MANIFEST_DIR")
        )
    });
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let im = import_eden::load(&text).expect("Eden loads");
    let ground = im.nodes["ground"];
    let kinds = im.rules.kinds.clone();
    let header = import_eden::header(im.nodes["world"], &im.rules).expect("the header");
    let (tree, next) = (im.tree.frozen(), im.tree.to_state().next);
    let mut town =
        Town::new(im.tree, ground, Doors::new(header, im.rules, next)).expect("the town");
    town.prepare_classes(CLASSES).expect("the classes");
    Eden {
        live: Replica::restored(town.doors.header.clone(), tree, next),
        town,
        ground,
        world: World {
            creator: Id::new(Scope([0xc0; 16]), 1).expect("an id"),
            kinds,
        },
    }
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1e3
}

/// The open ground's own things with a box of at most 4 m and nothing on or in them, from west to east.
fn loose(w: &Eden) -> Vec<Id> {
    let tree = w.live.tree();
    let small = |row: &Value| {
        let Value::Array(r) = row else { return false };
        let half = |k: usize| matches!(r.get(k), Some(Value::Uint(v)) if *v <= 2_000);
        half(2) && half(3)
    };
    let mut out: Vec<(i64, i64, Id)> = tree
        .children(tree.handle(w.ground).expect("the ground"))
        .unwrap_or(&[])
        .iter()
        .filter(|h| tree.children(**h).is_none_or(<[_]>::is_empty))
        .filter_map(|h| tree.node(*h))
        .filter(|n| {
            matches!(n.fields().get(&F_SOLIDS), Some(Value::Array(rows)) if !rows.is_empty() && rows.iter().all(small))
        })
        .filter_map(|n| n.place().map(|p| (p.position.x, p.position.z, n.id())))
        .collect();
    out.sort();
    out.into_iter().map(|(.., id)| id).collect()
}

/// Bodies on every size's own ground: some spread over all of it, some that stand nearest to one of `by`.
fn bodies(w: &Eden, by: &[Id]) -> Vec<Who> {
    let map = &w.town.map;
    let mut spots = Vec::new();
    for q in 0..map.counts().0 as u32 {
        if map.water_of(q).is_none() {
            let node = map.patch_of(q).node;
            spots.extend(map.standing(q).into_iter().map(|s| (node, s)));
        }
    }
    let tree = w.live.tree();
    let near = by.iter().filter_map(|id| {
        let p = tree.node(tree.handle(*id)?)?.place()?.position;
        let on = spots.iter().filter(|(n, _)| *n == w.ground);
        on.min_by_key(|(_, s)| (s[0] - p.x / 1000).pow(2) + (s[2] - p.z / 1000).pow(2))
            .copied()
    });
    let step = spots.len().div_ceil(200).max(1);
    let all: Vec<_> = near.chain(spots.iter().copied().step_by(step)).collect();
    all.into_iter()
        .enumerate()
        .map(|(k, (node, s))| Who {
            soul: common::id(100 + k as u64),
            body: common::id(5_000 + k as u64),
            pose: Pose {
                frame: Frame { node, slot: None },
                position: Vec3::new(s[0] * 1000, s[1] * 1000, s[2] * 1000),
                orientation: Quat::IDENTITY,
                support: Support::Surface {
                    surface: node,
                    height: 0,
                },
            },
            has: (k as u8) & ALL,
            crossing: None,
            rise: None,
            held_at: None,
        })
        .collect()
}

/// Every size's map and buildings as the town has them, as one short digest: each floor's and square's pieces, the
/// links with their ends and what blocks them, in an order of their own (not the one they were put on in, nor with the
/// versions they were put on at).
fn digest(t: &Town) -> String {
    let of = |map: &Map, buildings: &[Building]| {
        let mut pieces: Vec<String> = (0..map.counts().0 as u32)
            .map(|q| {
                let at = map.patch_of(q);
                format!(
                    "{:?} {:?} {:?} {:?}",
                    at.node,
                    at.square,
                    map.water_of(q),
                    map.piece(q)
                )
            })
            .collect();
        pieces.sort();
        let mut links: Vec<String> = map.links().iter().map(|l| format!("{l:?}")).collect();
        links.sort();
        let mut read: Vec<String> = buildings
            .iter()
            .map(|b| format!("{:?} {:?} {:?}", b.thing, b.links, b.floors.keys()))
            .collect();
        read.sort();
        format!("{pieces:?} {links:?} {read:?}")
    };
    let mut text = of(&t.map, &t.buildings);
    for (size, map, buildings) in t.class_maps() {
        text.push_str(&format!("{size:?} {}", of(map, buildings)));
    }
    let hex: String = sha256(text.as_bytes())
        .iter()
        .take(8)
        .map(|b| format!("{b:02x}"))
        .collect();
    hex
}

fn guards_alike(
    w: &Eden,
    part: &Part,
    kept: &BTreeMap<Size, &Guard>,
    who: &[Who],
    what: &str,
) -> usize {
    let mut found = 0;
    for (&size, guard) in kept {
        let whole = guard_for(w.live.tree(), w.live.header(), Some(w.ground), part, size)
            .expect("the whole guard");
        let v = guard.judge(who);
        assert_eq!(
            v,
            whole.judge(who),
            "{what}, {size:?}: judged as on the whole ground"
        );
        found += v.len();
    }
    found
}

/// `effects` as a part on `copy`, numbered from its version.
fn part_of(copy: &Replica, effects: &[Effect]) -> Part {
    let effects = effects.iter().enumerate().map(|(k, e)| {
        let mut e = e.clone();
        e.envelope.sequence = copy.version() + k as u64;
        e.to_value()
    });
    let v = Value::Map(BTreeMap::from([
        (1, Value::Bytes(copy.header().hash().to_bytes())),
        (2, Value::Array(effects.collect())),
    ]));
    Part::read(&encode(&v).expect("the part's bytes")).expect("the part")
}

fn said(r: &Rebuilt) -> String {
    let whole = r.whole_classes();
    format!(
        "{} squares, {} buildings, whole: {:?} {whole:?}",
        r.squares(),
        r.buildings(),
        r.why
    )
}

#[test]
#[ignore = "a measure: needs the exported Eden facts file; release build"]
fn eden_many_things_taken_away_and_brought_back() {
    let t = Instant::now();
    let mut w = eden();
    println!(
        "Eden with {} body sizes: {:.0} ms",
        1 + CLASSES.len(),
        ms(t)
    );
    let whole = std::env::var("MANY_WHOLE").is_ok();
    let counts = std::env::var("MANY").unwrap_or_else(|_| "10,20,50,150,256".into());
    let counts: Vec<usize> = counts
        .split(',')
        .map(|n| n.trim().parse().unwrap())
        .collect();
    let all = loose(&w);
    println!("{} things stand free on the open ground", all.len());
    let as_it_was = digest(&w.town);
    println!("ground {as_it_was}");
    let actor = Actor::Creator(w.world.creator);
    let mut history = History::default();
    let mut minter = Minter::new(Scope([0x77; 16]));
    for (k, n) in counts.into_iter().enumerate() {
        if all.len() < n {
            println!("only {} things", all.len());
            continue;
        }
        let pick: Vec<Id> = (0..n)
            .map(|i| all[(2 * i + 1) * all.len() / (2 * n)])
            .collect();
        let who = bodies(&w, &pick[..n.min(40)]);
        let e = Edit {
            claim: None,
            intent: Id::new(Scope([0x11; 16]), 1 + k as u64).expect("an id"),
            actor,
            planned: w.live.version(),
            ops: pick
                .iter()
                .map(|id| Op::Remove {
                    node: Ref::Node(*id),
                })
                .collect(),
        };
        sim::laps::say();
        println!("--");
        let copy = w.live.frozen();
        let t = Instant::now();
        let checked = check(e, &copy, &w.world).expect("the edit is checked");
        let check_ms = ms(t);
        let known = Known::of(&w.town);
        let t = Instant::now();
        let mut planned = sim::edit::plan_classes(
            checked,
            &copy,
            Some(w.ground),
            Some(&known),
            [],
            Minter::new(Scope([0x77; 16])),
        )
        .expect("the edit is planned");
        let plan_ms = ms(t);
        drop(known);
        println!("take {n}: check {check_ms:.0} ms, plan {plan_ms:.0} ms");
        sim::laps::say();
        let kept = planned.take_map().expect("the ground is kept");
        if whole {
            let guard = planned.guard();
            let part = kept.part().clone();
            let found = guards_alike(
                &w,
                &part,
                &BTreeMap::from([(Size::Standard, &*guard)]),
                &who,
                "taken away",
            );
            println!("  {} bodies, {found} unsafe", who.len());
        }
        let before = Before::of(w.live.tree(), pick.iter().copied()).through(planned.stood.clone());
        let done = sim::edit::commit(&mut w.live, &mut minter, &planned, &[], 1_000 + k as i64)
            .expect("the edit is written");
        // The part written has its own times, so its ground is cut again (a world's edit is written as it was planned).
        drop(kept);
        let known = Known::of(&w.town);
        let (_, _, r) = guard_kept_classes(copy.tree(), copy.header(), &done.part, &known, [])
            .expect("the ground");
        drop(known);
        println!("  {}", said(&r));
        let t = Instant::now();
        let (_, left) = (w.town.install_then(&mut Some(r), &done.part, || Ok(())))
            .expect("the ground is installed");
        println!("  put on in {:.1} ms", ms(t));
        drop(left);
        let when = When {
            at: 1_000 + k as i64,
            actor,
        };
        history.record(&before, &w.live, &done.part, None, when);
        println!("  ground {}", digest(&w.town));
        sim::laps::say();
        println!("--");

        let copy = w.live.frozen();
        let t = Instant::now();
        let would = history
            .preview(false, None, &copy, &w.world, actor, 2_000 + k as i64)
            .expect("the undo is found");
        let find_ms = ms(t);
        let part = part_of(&copy, &would.effects);
        let known = Known::of(&w.town);
        let t = Instant::now();
        let stood = safety::stood(copy.tree(), w.ground, &part);
        let (guard, _, r) = guard_kept_classes(copy.tree(), copy.header(), &part, &known, [])
            .expect("the undo's guard");
        let guard_ms = ms(t);
        drop((known, stood));
        sim::laps::say();
        println!(
            "undo {n}: found {find_ms:.0} ms, guard {guard_ms:.0} ms; {}",
            said(&r)
        );
        if whole {
            let found = guards_alike(
                &w,
                &part,
                &BTreeMap::from([(Size::Standard, &guard)]),
                &who,
                "brought back",
            );
            println!("  {} bodies, {found} unsafe", who.len());
        }
        let back = history
            .undo(
                &mut w.live,
                &w.world,
                actor,
                2_000 + k as i64,
                &mut |_, _| Ok(()),
            )
            .expect("the undo is written");
        if !back.stays.is_empty() {
            println!("  stays as it is: {:?}", back.stays);
        }
        let t = Instant::now();
        let (_, left) = (w.town.install_then(&mut Some(r), &back.part, || Ok(())))
            .expect("the ground is installed");
        println!("  put on in {:.1} ms", ms(t));
        drop(left);
        let now = digest(&w.town);
        println!("  ground {now}, as it was: {}", now == as_it_was);
    }
}
