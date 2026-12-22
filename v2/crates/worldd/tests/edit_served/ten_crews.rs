//! #9234: ten builds whose crews each hold a part they cannot put, and one build that goes on among them, every night.
//! The search for another place to set a part in from is shared by all crews in the world, a bounded number of places a
//! tick (#9186); this is what that costs a tick, how long each crew waits for its answer, and what the build beside
//! them loses. The build that goes on is a shade, the ten are rack decks.
use super::member_bay::{field, number, pinned, place, place_from, slot_kind, staging};
use super::member_unloaded::flat;
use super::*;
use replica::effects::read_id;
use worldd::assembly::in_slot;

/// The answer each of them gets: its put's own, once its search found no other place. A crew that has not come so far
/// says another reason (it settles, it is held up on its way), which is no answer.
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
            (slot_kind(open), dx + 4_700, dz + 1_178),
            (block, dx - 2_267, dz - 1_924),
            (block, dx + 2_267, dz - 1_924),
        ] {
            let mut op = ground(kind, x, z);
            let Op::Place { name, .. } = &mut op else {
                unreachable!()
            };
            *name = ops.len() as u64 + 1;
            ops.push(op);
        }
        let ids = place_from(&w, &socket, author, 100 + 20 * n as u64, &ops);
        others.push((ids[&1], ids[&joist]));
        blocks.push([ids[&(joist + 1)], ids[&(joist + 2)]]);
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
        starts.extend([at(dx + 6_200, dz + 1_178), at(dx + 3_200, dz + 1_178)]);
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
    let initial = sim::log::recover(&base).unwrap();
    let mut cursor = sim::log::At {
        record: initial.first + initial.records.len() as u64,
        offset: initial.end as u64,
        crc: initial.last_crc,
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
    for k in 0..4 {
        join(k, going);
    }
    let from = world_tick(&w);

    // Until the going build is done and every other has said why it waits.
    let mut carrying: Vec<Option<Id>> = vec![None; crews];
    let mut active = vec![false; crews];
    let mut notices = vec![0; crews];
    let mut quiet = vec![0; crews];
    let mut progress = vec![None; crews];
    let workers: Vec<_> = w.souls.iter().skip(5).map(|s| body_of(&w, *s)).collect();
    let mut anchors: Vec<_> = workers.iter().map(|b| body_at(&w, *b)).collect();
    let mut lifted: Vec<Option<i64>> = vec![None; crews];
    let mut waits: Vec<Option<i64>> = vec![None; crews];
    let mut said: Vec<Vec<String>> = vec![Vec::new(); crews];
    let mut done = None;
    let mut cleared = None;
    let mut seated = None;
    let clear = tag == "clear";
    while world_since(&w, from) < Duration::from_secs(150) {
        if tag == "leave" && notices.iter().all(|n| *n == 1) {
            assert!(active.iter().all(|a| *a));
            assert!(waits.iter().all(Option::is_none));
            let before = world_tick(&w);
            let (live, _) = served_copy(&w);
            for (n, &(_, part)) in others.iter().enumerate() {
                let carry = carrying[n].unwrap();
                assert_eq!(place_in(live.tree(), w.ground, part).0, Some(carry));
                eprintln!(
                    "CHECK pending {n} {} lift {} request {before}",
                    replica::world_model::show(carry),
                    lifted[n].unwrap()
                );
            }
            for (i, hand) in hands[5..].iter_mut().enumerate() {
                hand.send("activity:leave", builds[i / 2], BTreeMap::new());
            }
            let mut answers = vec![None; crews * 2];
            let clock = clock_of(&w.dir).unwrap();
            while world_since(&w, before) < Duration::from_secs(60) {
                pass(&w, Duration::from_millis(50));
                let now = world_tick(&w);
                for (i, hand) in hands[5..].iter().enumerate() {
                    let key = (encode(&hand.soul.to_value()).unwrap(), hand.sequence);
                    if answers[i].is_none() && clock.lock().unwrap().answered.contains(&key) {
                        answers[i] = Some(now - before);
                    }
                }
                if answers.iter().all(Option::is_some) {
                    break;
                }
            }
            eprintln!("CHECK leave {} elapsed {:?}", world_tick(&w), answers);
            assert!(answers.iter().all(Option::is_some));
            for hand in &mut hands[5..] {
                let got = socket_end(&mut hand.s);
                assert_eq!(got.kind, 1, "leave result {got:?}");
            }
            let resting = || {
                let (live, _) = served_copy(&w);
                let t = live.tree();
                others
                    .iter()
                    .enumerate()
                    .map(|(n, &(site, part))| {
                        for id in blocks[n] {
                            assert!(t.handle(id).is_some());
                        }
                        for id in [builds[n], carrying[n].unwrap()] {
                            if let Some(h) = t.handle(id) {
                                let fields = t.node(h).unwrap().fields();
                                assert!(
                                    replica::activity::Node::from_fields(fields)
                                        .unwrap()
                                        .members
                                        .is_empty()
                                );
                                assert!(
                                    fields
                                        .get(&sim::activity::F_MEMBER_WAIT)
                                        .is_none_or(|v| matches!(v,Value::Map(m) if m.is_empty()))
                                );
                            }
                        }
                        assert!(in_slot(t, site, number(parts, "joist_1_1")).is_none());
                        let (parent, slot, at) = place_in(t, w.ground, part);
                        assert_eq!(parent, Some(w.ground));
                        assert_eq!(slot, None);
                        at
                    })
                    .collect::<Vec<_>>()
            };
            let first = resting();
            pass(&w, Duration::from_secs(5));
            assert_eq!(first, resting());
            eprintln!("CHECK stable {crews} at {}", world_tick(&w));
            return;
        }
        if clear && cleared.is_none() && lifted[0].is_some_and(|t| world_tick(&w) - t >= 360) {
            place_from(
                &w,
                &socket,
                author,
                10_000,
                &[Op::Remove {
                    node: Ref::Node(blocks[0][1]),
                }],
            );
            cleared = Some(world_tick(&w));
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
            if let Some(Value::Uint(t)) = part.rest.get(&answers::TICK) {
                let tick = i64::try_from(*t).unwrap();
                for n in 0..crews {
                    if let Some(at) = progress[n]
                        && waits[n].is_none()
                        && !active[n]
                    {
                        quiet[n] = quiet[n].max(tick - at);
                    }
                }
                if let Some(Value::Array(rows)) = part.rest.get(&answers::BODIES) {
                    for (id, p, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                        if let Some(k) = workers.iter().position(|b| *b == id)
                            && flat(anchors[k], p.position) >= 100_000
                        {
                            anchors[k] = p.position;
                            if progress[k / 2].is_some() {
                                progress[k / 2] = Some(tick);
                            }
                        }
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
            if clear
                && seated.is_none()
                && in_slot(copy.tree(), others[0].0, number(parts, "joist_1_1"))
                    == Some(others[0].1)
            {
                seated = Some(filled_at);
            }
            for e in &part.effects {
                let tick = e.envelope.at / TICK_US;
                for ev in e.events.iter().flatten() {
                    let f = &ev.fields;
                    for n in 0..crews {
                        if progress[n].is_some()
                            && (builds[n] == e.envelope.node
                                || carrying[n] == Some(e.envelope.node))
                        {
                            progress[n] = Some(tick);
                        }
                    }
                    match ev.name.as_str() {
                        "souls:carry-track" => {
                            let load = read_id(&f[&2]).unwrap();
                            let Some(n) = others.iter().position(|(_, s)| *s == load) else {
                                continue;
                            };
                            let Value::Text(phase) = &f[&3] else {
                                panic!("a carry phase")
                            };
                            progress[n] = Some(tick);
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
                            let name = text(2);
                            let node = copy
                                .tree()
                                .node(copy.tree().handle(builds[n]).unwrap())
                                .unwrap();
                            let Some(Value::Map(record)) =
                                node.fields().get(&sim::activity::F_MEMBER_WAIT)
                            else {
                                panic!("missing record")
                            };
                            assert!(if name.is_empty() {
                                record.is_empty()
                            } else {
                                record.get(&2) == f.get(&2) && record.get(&3) == f.get(&3)
                            });
                            if lifted[n].is_some() {
                                eprintln!("CHECK record {tag} {n} tick {tick} {name}");
                            }
                            if name == "member.checking-room" {
                                assert!(!active[n]);
                                assert_eq!(
                                    text(3),
                                    "The crew is checking where it can stand to fit the part."
                                );
                                assert_eq!(record.len(), 2);
                                assert!((4..=7).all(|k| !record.contains_key(&k)));
                                notices[n] += 1;
                            }
                            active[n] = !name.is_empty();
                            match (lifted[n], name.as_str()) {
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
        if seated.is_some() || done.is_some() && waits.iter().all(Option::is_some) {
            break;
        }
    }

    eprintln!(
        "CHECK result {tag} build {done:?} quiet {quiet:?} waits {waits:?} notices {notices:?} cleared {cleared:?} seated {seated:?}"
    );
    assert_ne!(tag, "leave", "all ten get a notice before leave");
    assert!(done.is_some());
    if tag == "ten" {
        assert_eq!(notices, vec![1; 10]);
    }
    if tag == "one" {
        assert_eq!(notices, vec![0]);
    }
    if clear {
        let node = copy
            .tree()
            .node(copy.tree().handle(builds[0]).unwrap())
            .unwrap();
        let f = node.fields().get(&sim::activity::F_MEMBER_WAIT);
        assert!(
            !matches!(f,Some(Value::Map(m)) if m.get(&2)==Some(&Value::Bytes(b"member.checking-room".to_vec())))
        );
        assert!(notices[0] > 0);
    }
    if clear {
        assert!(seated.is_some());
    } else {
        assert!(waits.iter().all(Option::is_some));
    }
    assert!(quiet.iter().all(|q| *q <= 200));
}
#[test]
#[ignore = "measurement"]
fn i9331_records() {
    let tag = std::env::var("CASE").unwrap();
    world(
        &tag,
        match tag.as_str() {
            "alone" => 0,
            "one" => 1,
            _ => 10,
        },
        if tag == "clear" {
            Obstruction::Fixed
        } else {
            Obstruction::Pallet
        },
    );
}
