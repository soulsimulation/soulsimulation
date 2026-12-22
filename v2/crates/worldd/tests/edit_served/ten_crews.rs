//! #9234: ten builds whose crews each hold a part they cannot put, and one build that goes on among them, every night.
//! The search for another place to set a part in from is shared by all crews in the world, a bounded number of places a
//! tick (#9186); this is what that costs a tick, how long each crew waits for its answer, and what the build beside
//! them loses. The build that goes on is a shade, the ten are rack decks.
use super::member_bay::{field, number, pinned, place, place_from, slot_kind, staging};
use super::member_unloaded::flat;
use super::*;
use replica::effects::read_id;

use worldd::assembly::in_slot;

const ANSWER: &str = "part.out-of-reach";
enum Obstruction {
    Pallet,
    Fixed,
}

/// A served world with one shade that four Souls join, and `crews` more whose joist nobody can stand to put, each
/// joined by two.
fn world(tag: &str, crews: usize, obstruction: Obstruction) {
    let d = scratch(tag);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let kinds = root.join("content/kinds");
    let plan = pinned(
        &kinds.join("carpentry/shade_site.json"),
        "43b55aaebfc99e8dc79407c4f5484a9936ee996a748279f82377b4871fdb877f",
    );
    let slots = plan.get("slots").unwrap().obj().unwrap();
    let entries = d.join("entries");
    std::fs::create_dir(&entries).unwrap();
    for group in ["construction", "carpentry"] {
        for f in std::fs::read_dir(kinds.join(group)).unwrap() {
            let f = f.unwrap();
            if f.path().extension().is_some_and(|x| x == "json") {
                std::fs::copy(f.path(), entries.join(f.file_name())).unwrap();
            }
        }
    }
    let block = match obstruction {
        Obstruction::Pallet => "mars:pallet_crates",
        Obstruction::Fixed => {
            std::fs::write(entries.join("yard_block.json"), super::member_wait::BLOCK).unwrap();
            "yard:block"
        }
    };
    std::fs::copy(
        kinds.join("body/humanoid.json"),
        entries.join("humanoid.json"),
    )
    .unwrap();
    let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
    let souls = 5 + 2 * crews;
    let w = seed_entries(
        &d,
        &testworld::generate(1, 0).unwrap().text,
        souls as u64,
        (x / 1000 - 4, z / 1000 - 5),
        Some(&entries),
    );
    let author = creator(0xe9);
    static_creator(&w, author.0);
    let socket = d.join("s");
    let server = serve_clocked_env(&w, &socket, &[]);
    server.line("listening ", 120);
    let (_, rules) = served_copy(&w);
    let at = |dx: i64, dz: i64| Vec3::new((x + dx) * 1000, 0, (z + dz) * 1000);
    let ground = |k: &str, dx, dz| on_ground(&w, &rules, k, ((x + dx) * 1000, (z + dz) * 1000));

    // The build that goes on, its stock beside it.
    let mut ops = vec![ground(field(&plan, "kind"), 0, 0)];
    for (label, dx, dz, yaw) in staging(slots, &root, false) {
        let mut op = ground(
            slot_kind(&slots[number(slots, &label) as usize - 1].1),
            dx,
            dz,
        );
        let Op::Place { name, at, .. } = &mut op else {
            unreachable!()
        };
        *name = ops.len() as u64 + 1;
        at.orientation = Quat::from_yaw_mdeg(yaw).unwrap();
        ops.push(op);
    }
    let ids = place(&w, &socket, author, &ops);
    // Obstructions beside the two feeds from member_wait (#8717).
    // Both approaches are obstructed, but the carriers can pick up the
    // joist and walk to the feed. The slot itself stays empty. A pallet can
    // be carried away, so the crew waits for that particular pallet.
    let deck = pinned(
        &kinds.join("construction/deck_single.json"),
        "25b40358da65b4dfdf6399146e89ae2353ba07c4364900533e7a4f65f3443d1f",
    );
    let parts = deck.get("slots").unwrap().obj().unwrap();
    let open = &parts[number(parts, "joist_1_1") as usize - 1].1;
    let side = std::env::var("SIDE").unwrap();
    let direction = if side == "mirror" { -1 } else { 1 };
    let target = usize::from(std::env::var("END").unwrap() == "positive");
    let initial = std::env::var("CLEAR_AT").unwrap() == "0";
    let mut blocks = Vec::new();
    let mut others: Vec<(Id, Id)> = Vec::new();
    let sites: Vec<(i64, i64)> = (0..crews as i64)
        .map(|k| ((k % 5 - 2) * 14_000, -14_000 - k / 5 * 12_000))
        .collect();
    for (n, &(dx, dz)) in sites.iter().enumerate() {
        let mut ops = vec![ground(field(&deck, "kind"), dx, dz)];
        for (i, (label, slot)) in parts.iter().enumerate() {
            if label == "joist_1_1" || (i >= 6 && slot_kind(slot) != slot_kind(open)) {
                continue;
            }
            let mut op = ground(slot_kind(slot), 0, 0);
            let Op::Place {
                name, parent, at, ..
            } = &mut op
            else {
                unreachable!()
            };
            *name = ops.len() as u64 + 1;
            *parent = Ref::New(1);
            at.slot = Some(i as u64 + 1);
            at.position = Vec3::ZERO;
            at.support = Support::Slot;
            ops.push(op);
        }
        let joist = ops.len() as u64 + 1;
        for (kind, x, z) in [
            (slot_kind(open), dx + direction * 4_700, dz + 1_178),
            (block, dx - 2_267, dz - 1_924),
            (block, dx + 2_267, dz - 1_924),
        ] {
            if initial && n == 0 && x == dx - 2_267 {
                continue;
            }
            let mut op = ground(kind, x, z);
            let Op::Place { name, .. } = &mut op else {
                unreachable!()
            };
            *name = ops.len() as u64 + 1;
            ops.push(op);
        }
        let ids = place_from(&w, &socket, author, 100 + 20 * n as u64, &ops);
        others.push((ids[&1], ids[&joist]));
        let live = served_copy(&w).0;
        let mut checked = Vec::new();
        for (i, x) in [dx - 2_267, dx + 2_267].into_iter().enumerate() {
            if initial && n == 0 && i == 0 {
                continue;
            }
            let id = ids[&(joist + 1 + checked.len() as u64)];
            let (parent, slot, p) = place_in(live.tree(), w.ground, id);
            assert_eq!((parent, slot), (Some(w.ground), None));
            assert_eq!(
                (p.x, p.z),
                (
                    (testworld::SITE_X + x) * 1000,
                    (testworld::YARD_Z + dz - 1924) * 1000
                )
            );
            checked.push(id);
        }
        blocks.push(checked);
    }

    // Everybody walks to where they start: four beside the going build, one out of the way who proposes, two at each
    // other rail.
    let mut starts = vec![
        at(-3_000, -5_000),
        at(-3_500, -4_134),
        at(-4_500, -4_134),
        at(-5_000, -5_000),
        at(-10_000, -4_000),
    ];
    for &(dx, dz) in &sites {
        starts.extend([
            at(dx + direction * 6_200, dz + 1_178),
            at(dx + direction * 3_200, dz + 1_178),
        ]);
    }
    let mut hands: Vec<Hand> = w.souls.iter().map(|s| Hand::new(&socket, &w, *s)).collect();
    for (hand, to) in hands.iter_mut().zip(&starts) {
        hand.walk_to(w.ground, *to);
    }
    for (hand, to) in hands.iter_mut().zip(&starts) {
        let got = socket_end(&mut hand.s);
        assert_eq!(got.kind, 1, "to its starting place: {got:?}");
        let off = flat(body_at(&w, body_of(&w, hand.soul)), *to);
        assert!(off <= sim::orders::ARRIVED, "{off} µm short");
    }
    // The build, read from the log as the world writes it.
    let mut log = std::fs::File::open(w.dir.join("log")).unwrap();
    let mut base = Vec::new();
    log.read_to_end(&mut base).unwrap();
    let recovery = sim::log::recover(&base).unwrap();
    let mut cursor = sim::log::At {
        record: recovery.first + recovery.records.len() as u64,
        offset: recovery.end as u64,
        crc: recovery.last_crc,
    };
    let (mut copy, _) = served_copy(&w);
    let pin = pinned_activity(&w, "mars:carry_activity");
    let mut propose = |site: Id| {
        let got = hands[4].act("activity:propose", site, BTreeMap::from([(1, pin.clone())]));
        assert_eq!(got.kind, 1, "proposed: {got:?}");
        created_by(&w, &got.entries, "mars:carry_activity@")
    };
    let going = propose(ids[&1]);
    let builds: Vec<Id> = others.iter().map(|(site, _)| propose(*site)).collect();
    let mut join = |k: usize, build: Id| {
        hands[k].send("activity:join", build, BTreeMap::new());
        let got = socket_end(&mut hands[k].s);
        assert_eq!(got.kind, 1, "Soul {k} joins: {got:?}");
    };
    for (n, build) in builds.iter().enumerate() {
        join(5 + 2 * n, *build);
        join(6 + 2 * n, *build);
    }
    let idle = std::env::var("SHADE").as_deref() == Ok("idle");
    if !idle {
        for k in 0..4 {
            join(k, going);
        }
    }

    let from = world_tick(&w);

    // Until the going build is done and every other has said why it waits.
    let mut carrying = vec![None; crews];
    let mut lifted: Vec<Option<i64>> = vec![None; crews];
    let mut waits: Vec<Option<i64>> = vec![None; crews];
    let mut said: Vec<Vec<String>> = vec![Vec::new(); crews];
    let mut done = None;
    let mut cleared = None;
    let mut seat = None;
    let clear_at = std::env::var("CLEAR_AT")
        .ok()
        .and_then(|v| v.parse::<i64>().ok());
    eprintln!(
        "CHECK blocks {:?}",
        blocks[0]
            .iter()
            .copied()
            .map(replica::world_model::show)
            .collect::<Vec<_>>()
    );
    if initial {
        cleared = Some(world_tick(&w));
    }
    let first = body_of(&w, hands[5].soul);
    let mut x = None;
    while world_since(&w, from) < Duration::from_secs(150) {
        if let Some(delay) = clear_at
            && cleared.is_none()
            && lifted[0].is_some_and(|a| world_tick(&w) - a >= delay)
        {
            assert!(waits[0].is_none(), "already answered");
            let action = Op::Remove {
                node: Ref::Node(blocks[0][target]),
            };
            let before = world_tick(&w);
            place_from(&w, &socket, author, 10_000, &[action]);
            cleared = Some(world_tick(&w));
            eprintln!(
                "CHECK remove {tag} {before} {cleared:?} lift {:?}",
                lifted[0]
            );
            assert!(served_copy(&w).0.tree().handle(blocks[0][target]).is_none());
        }
        pass(&w, Duration::from_millis(500));
        let mut tail = Vec::new();
        log.read_to_end(&mut tail).unwrap();
        let chunk = sim::log::recover_from(&base, &tail, cursor)
            .unwrap()
            .unwrap();
        cursor = sim::log::At {
            record: chunk.first + chunk.records.len() as u64,
            offset: chunk.end as u64,
            crc: chunk.last_crc,
        };
        for bytes in chunk.records {
            if sim::recorder::is_input(&bytes) {
                continue;
            }
            let part = replica::effects::Part::read(&bytes).unwrap();
            if let Some(Value::Array(rows)) = part.rest.get(&answers::BODIES) {
                for (id, p, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                    if id == first && x.is_none_or(|old: i64| (old - p.position.x).abs() >= 500_000)
                    {
                        x = Some(p.position.x);
                        eprintln!(
                            "CHECK worker {:?} x {} z {}",
                            part.rest.get(&answers::TICK),
                            p.position.x / 1000,
                            p.position.z / 1000
                        );
                    }
                }
            }
            if part.effects.is_empty() {
                continue;
            }
            copy.apply(&part).unwrap();
            // Use the tick that fills the last place. Rounding to the next
            // half-second could mask most of the two percent allowance.
            let filled_at = match part.rest.get(&answers::TICK) {
                Some(Value::Uint(t)) => i64::try_from(*t).unwrap(),
                _ => part.effects[0].envelope.at / TICK_US,
            };
            if done.is_none()
                && (1..=slots.len() as u64).all(|k| in_slot(copy.tree(), ids[&1], k).is_some())
            {
                done = Some(filled_at - from);
            }
            if seat.is_none()
                && in_slot(copy.tree(), others[0].0, number(parts, "joist_1_1"))
                    == Some(others[0].1)
            {
                seat = Some(filled_at);
                eprintln!("CHECK seated {tag} {filled_at} cleared {cleared:?}");
            }
            for e in &part.effects {
                let tick = e.envelope.at / TICK_US;
                for ev in e.events.iter().flatten() {
                    let f = &ev.fields;
                    match ev.name.as_str() {
                        "souls:carry-track" => {
                            let load = read_id(&f[&2]).unwrap();
                            let Some(n) = others.iter().position(|(_, s)| *s == load) else {
                                continue;
                            };
                            let Value::Text(phase) = &f[&3] else {
                                panic!("a carry phase")
                            };
                            if n == 0 {
                                eprintln!(
                                    "CHECK phase {tag} {tick} {} {phase:?}",
                                    replica::world_model::show(read_id(&f[&1]).unwrap())
                                );
                            }
                            match phase.as_str() {
                                "souls:lifted" => {
                                    if waits[n].is_none() {
                                        assert!(
                                            lifted[n].replace(tick).is_none(),
                                            "crew {n} lifted twice"
                                        );
                                        carrying[n] = Some(read_id(&f[&1]).unwrap());
                                    }
                                }
                                "souls:fit" | "souls:fitted" | "souls:set-down"
                                | "souls:released" => {
                                    assert!(
                                        (n == 0 && cleared.is_some()) || waits[n].is_some(),
                                        "crew {n} stopped holding before its answer"
                                    );
                                }
                                _ => {}
                            }
                        }
                        "souls:member-waiting" => {
                            let Some(n) = builds.iter().position(|b| *b == e.envelope.node) else {
                                continue;
                            };
                            let text = |k: u64| match f.get(&k) {
                                Some(Value::Bytes(b)) => String::from_utf8_lossy(b).into_owned(),
                                _ => String::new(),
                            };
                            if n == 0 {
                                eprintln!(
                                    "CHECK said {tag} {tick} {} {:?}",
                                    text(2),
                                    f.get(&6)
                                        .and_then(|v| read_id(v).ok())
                                        .map(replica::world_model::show)
                                );
                            }
                            if n == 0 && cleared.is_some() {
                                continue;
                            }
                            match (lifted[n], text(2).as_str()) {
                                (_, "") => {}
                                (Some(at), ANSWER) if waits[n].is_none() => {
                                    assert_eq!(f.get(&4), Some(&Value::Uint(0)), "a thing at rest");
                                    assert!(!f.contains_key(&5), "no body was blamed");
                                    assert!(
                                        blocks[n].contains(&read_id(&f[&6]).unwrap()),
                                        "its own obstruction"
                                    );
                                    assert_eq!(
                                        f.get(&7) == Some(&Value::Uint(1)),
                                        matches!(obstruction, Obstruction::Pallet),
                                        "only the pallet can be moved"
                                    );
                                    assert!(text(3).contains("part.unheld"), "{}", text(3));
                                    let (site, part) = others[n];
                                    assert_eq!(
                                        place_in(copy.tree(), w.ground, part).0,
                                        carrying[n]
                                    );
                                    assert!(
                                        in_slot(copy.tree(), site, number(parts, "joist_1_1"))
                                            .is_none()
                                    );
                                    waits[n] = Some(tick - at);
                                }
                                (_, ANSWER) => {}
                                (_, other) if !said[n].iter().any(|s| s == other) => {
                                    said[n].push(other.to_owned());
                                }
                                _ => {}
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        if seat.is_some() || ((idle || done.is_some()) && waits.iter().all(Option::is_some)) {
            break;
        }
    }
    eprintln!(
        "CHECK end {tag} now {} lift {:?} clear {cleared:?} seated {seat:?} waits {waits:?}",
        world_tick(&w),
        lifted[0]
    );
    assert!(cleared.unwrap() < lifted[0].unwrap() || clear_at != Some(0));
    for (n, pair) in blocks.iter().enumerate() {
        for (i, &id) in pair.iter().enumerate() {
            if !initial && n == 0 && i == target {
                continue;
            }
            let (dx, dz) = sites[n];
            let p = place_in(served_copy(&w).0.tree(), w.ground, id).2;
            let offset = if pair.len() == 2 && i == 0 {
                -2267
            } else {
                2267
            };
            assert_eq!(
                (p.x, p.z),
                (
                    (testworld::SITE_X + dx + offset) * 1000,
                    (testworld::YARD_Z + dz - 1924) * 1000
                )
            );
        }
    }
    assert!(seat.is_some(), "did not seat after removal");
}
#[test]
#[ignore = "diagnostic"]
fn i9329_does_a_search_observe_a_removed_obstacle() {
    let n = std::env::var("COUNT").unwrap().parse::<usize>().unwrap();
    let obstruction = if std::env::var("CASE").unwrap() == "fixed" {
        Obstruction::Fixed
    } else {
        Obstruction::Pallet
    };
    world("probe", n, obstruction);
}
