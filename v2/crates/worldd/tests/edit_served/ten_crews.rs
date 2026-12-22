//! #9234: ten builds whose crews each hold a part they cannot put, and one build that goes on among them, every night.
//! The search for another place to set a part in from is shared by all crews in the world, a bounded number of places a
//! tick (#9186); this is what that costs a tick, how long each crew waits for its answer, and what the build beside
//! them loses. The build that goes on is a shade, the ten are rack decks.
use super::member_bay::{field, number, pinned, place, place_from, slot_kind, staging};
use super::member_unloaded::flat;
use super::*;
use replica::effects::read_id;
use replica::rules::json::Value as J;
use worldd::assembly::in_slot;

/// How many crews wait at once.
const CREWS: usize = 10;
/// The answer each of them gets: its put's own, once its search found no other place. A crew that has not come so far
/// says another reason (it settles, it is held up on its way), which is no answer.
const ANSWER: &str = "part.out-of-reach";

/// What one run of the world came to.
struct Figures {
    /// The going build, from its last join to its last place filled, ticks.
    build: i64,
    places: usize,
    /// For each waiting crew: from its part lifted to its [`ANSWER`], ticks.
    waits: Vec<Option<i64>>,
    /// Distinct ticks in that interval when the crew actually spent search tries.
    turns: Vec<usize>,
    /// Each other reason a waiting crew's build gave, in order.
    others: Vec<Vec<String>>,
    health: J,
}

enum Obstruction {
    Pallet,
    Fixed,
}

/// A served world with one shade that four Souls join, and `crews` more whose joist nobody can stand to put, each
/// joined by two.
fn world(tag: &str, crews: usize, obstruction: Obstruction) -> Figures {
    let d = scratch(tag);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let kinds = root.join("content/kinds");
    let second = std::env::var("BUILD").as_deref() == Ok("rack");
    let plan = if second {
        pinned(
            &kinds.join("construction/deck_single.json"),
            "25b40358da65b4dfdf6399146e89ae2353ba07c4364900533e7a4f65f3443d1f",
        )
    } else {
        pinned(
            &kinds.join("carpentry/shade_site.json"),
            "43b55aaebfc99e8dc79407c4f5484a9936ee996a748279f82377b4871fdb877f",
        )
    };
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
    let ready = std::env::var("READY_AT").unwrap();
    let server = serve_clocked_env(
        &w,
        &socket,
        &[("WORLDD_TEST_BUILD_TURNS", "1"), ("READY_AT", &ready)],
    );
    server.line("listening ", 120);
    let (_, rules) = served_copy(&w);
    let at = |dx: i64, dz: i64| Vec3::new((x + dx) * 1000, 0, (z + dz) * 1000);
    let ground = |k: &str, dx, dz| on_ground(&w, &rules, k, ((x + dx) * 1000, (z + dz) * 1000));

    // The build that goes on, its stock beside it.
    let mut ops = vec![ground(field(&plan, "kind"), 0, 0)];
    for (label, dx, dz, yaw) in staging(slots, &root, second) {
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
    for (n, id) in &ids {
        eprintln!("CHECK stock {n} {}", replica::world_model::show(*id));
    }
    let deck = pinned(
        &kinds.join("construction/deck_single.json"),
        "25b40358da65b4dfdf6399146e89ae2353ba07c4364900533e7a4f65f3443d1f",
    );
    let parts = deck.get("slots").unwrap().obj().unwrap();
    let open = &parts[number(parts, "joist_1_1") as usize - 1].1;
    let supplied = std::env::var("SUPPLIED").unwrap();
    let mut blocks = Vec::new();
    let mut others: Vec<(Id, Id)> = Vec::new();
    let sites: Vec<(i64, i64)> = (0..crews as i64)
        .map(|k| ((k % 5 - 2) * 14_000, -14_000 - k / 5 * 12_000))
        .collect();
    for (n, &(dx, dz)) in sites.iter().enumerate() {
        let mut ops = vec![ground(field(&deck, "kind"), dx, dz)];
        for (i, (label, slot)) in parts.iter().enumerate() {
            if label == "joist_1_1"
                || (i >= 6 && slot_kind(slot) != slot_kind(open) && supplied != "fitted")
            {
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
        if matches!(supplied.as_str(), "nearby" | "common" | "west") {
            let (dx, dz) = match supplied.as_str() {
                "common" => (0, 5500),
                "west" => (-10000, 0),
                _ => (dx, dz),
            };
            for (label, sx, sz, yaw) in staging(parts, &root, true) {
                if !label.starts_with("sheet_") {
                    continue;
                }
                let mut op = ground(
                    slot_kind(&parts[number(parts, &label) as usize - 1].1),
                    dx + sx,
                    dz + sz,
                );
                let Op::Place { name, at, .. } = &mut op else {
                    unreachable!()
                };
                *name = ops.len() as u64 + 1;
                at.orientation = Quat::from_yaw_mdeg(yaw).unwrap();
                ops.push(op);
            }
        }
        let ids = place_from(&w, &socket, author, 100 + 20 * n as u64, &ops);
        for (&number, &id) in &ids {
            eprintln!(
                "CHECK secondary {number} {}",
                replica::world_model::show(id)
            );
        }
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
    let mut named = None;
    let after = std::env::var("CLEAR_AT").as_deref() == Ok("answered");
    let clear_at = std::env::var("CLEAR_AT")
        .ok()
        .and_then(|v| v.parse::<i64>().ok())
        .or(after.then_some(0));
    let show = replica::world_model::show;
    let bodies: Vec<_> = hands.iter().map(|h| body_of(&w, h.soul)).collect();
    let mut positions: Vec<_> = bodies.iter().map(|b| body_at(&w, *b)).collect();
    eprintln!(
        "CHECK members going {} waiting {} bodies {:?}",
        show(going),
        show(builds[0]),
        bodies.iter().copied().map(show).collect::<Vec<_>>()
    );
    let mut waiting_state = vec![];
    let mut seen = vec![];
    let mut at_bar = vec![];
    eprintln!("CHECK zero {from}");
    let mut departed = false;
    let mut waiting_bar = vec![];
    let limit = 900;
    while world_since(&w, from) < Duration::from_secs(limit) {
        if supplied == "vacate" && !departed && world_tick(&w) - from >= 6000 {
            departed = true;
            let start = body_at(&w, bodies[3]);
            let got = hands[3].act("activity:leave", going, BTreeMap::new());
            eprintln!(
                "CHECK leave {} {} kind {} old {start:?}",
                world_tick(&w) - from,
                show(bodies[3]),
                got.kind
            );
            assert_eq!(got.kind, 1);
            hands[3].walk_to(w.ground, at(1500, -7500));
            let got = socket_end(&mut hands[3].s);
            let end = body_at(&w, bodies[3]);
            eprintln!(
                "CHECK walked {} {} kind {} end {end:?} moved {}",
                world_tick(&w) - from,
                show(bodies[3]),
                got.kind,
                flat(start, end)
            );
        }
        if matches!(supplied.as_str(), "leave" | "clear")
            && !departed
            && world_tick(&w) - from >= 3000
        {
            departed = true;
            for i in [6usize, 5] {
                let start = body_at(&w, bodies[i]);
                let got = hands[i].act("activity:leave", builds[0], BTreeMap::new());
                eprintln!(
                    "CHECK leave {} {} kind {} old {start:?}",
                    world_tick(&w),
                    show(bodies[i]),
                    got.kind
                );
                assert_eq!(got.kind, 1);
            }
            if supplied == "clear" {
                for i in [6usize, 5] {
                    let start = body_at(&w, bodies[i]);
                    hands[i].walk_to(w.ground, at(9_000 + (i as i64 - 5) * 1_500, -9_000));
                    let got = socket_end(&mut hands[i].s);
                    let end = body_at(&w, bodies[i]);
                    eprintln!(
                        "CHECK walked {} {} kind {} end {end:?} moved {}",
                        world_tick(&w),
                        show(bodies[i]),
                        got.kind,
                        flat(start, end)
                    );
                    assert_eq!(got.kind, 1);
                }
            }
        }
        if let Some(delay) = clear_at
            && cleared.is_none()
            && (!after || named.is_some())
            && lifted[0].is_some_and(|a| world_tick(&w) - a >= delay)
        {
            assert_eq!(waits[0].is_some(), after, "expected answer timing");
            let removed = named.unwrap_or(blocks[0][1]);
            let action = Op::Remove {
                node: Ref::Node(removed),
            };
            let before = world_tick(&w);
            place_from(&w, &socket, author, 10_000, &[action]);
            cleared = Some(world_tick(&w));
            eprintln!(
                "CHECK remove {tag} {before} {cleared:?} lift {:?}",
                lifted[0]
            );
            assert!(served_copy(&w).0.tree().handle(removed).is_none());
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
            if let (Some(Value::Uint(t)), Some(Value::Array(rows))) = (
                part.rest.get(&answers::TICK),
                part.rest.get(&answers::BODIES),
            ) {
                for (id, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                    if let Some(index) = bodies.iter().position(|b| *b == id) {
                        positions[index] = pose.position;
                    }
                }
                let at = *t as i64 - from;
                if at % 1200 == 0
                    || matches!(
                        at,
                        908 | 929
                            | 931
                            | 935
                            | 952
                            | 1300
                            | 1900
                            | 2200
                            | 2500
                            | 2643
                            | 2683
                            | 2785
                            | 3000
                            | 3332
                            | 4581
                            | 5830
                    )
                {
                    eprintln!(
                        "CHECK positions {at} {:?}",
                        positions
                            .iter()
                            .map(|p| ((p.x / 1000 - x), (p.z / 1000 - z)))
                            .collect::<Vec<_>>()
                    );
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
            let now = filled_at - from;
            let filled: Vec<_> = (1..=slots.len() as u64)
                .filter(|k| in_slot(copy.tree(), ids[&1], *k).is_some())
                .collect();
            let occupied: Vec<_> = (1..=parts.len() as u64)
                .filter_map(|k| in_slot(copy.tree(), others[0].0, k).map(|id| (k, show(id))))
                .collect();
            if occupied != waiting_state {
                eprintln!("CHECK waiting {now} {occupied:?}");
                waiting_state = occupied;
            }
            if matches!(now, 6000 | 12000 | 17990) {
                eprintln!("CHECK state {now} rack {filled:?} other {waiting_state:?}");
            }
            if now <= 3000 {
                waiting_bar = waiting_state.clone();
                at_bar = filled.clone();
            }
            if seen != filled {
                let using: Vec<_> = filled
                    .iter()
                    .filter(|k| **k >= 12)
                    .map(|k| (*k, show(in_slot(copy.tree(), ids[&1], *k).unwrap())))
                    .collect();
                eprintln!("CHECK slots {now} {filled:?} {using:?}");
                seen = filled;
            }
            if done.is_none()
                && (1..=slots.len() as u64).all(|k| in_slot(copy.tree(), ids[&1], k).is_some())
            {
                done = Some(filled_at - from);
            }
            if crews > 0
                && seat.is_none()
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
                            if let Some((index, _)) = ids.iter().find(|(_, id)| **id == load) {
                                let who = replica::world_model::show(read_id(&f[&1]).unwrap());
                                eprintln!(
                                    "CHECK rack {} stock {index} carry {who} {:?}",
                                    tick - from,
                                    f[&3]
                                );
                            }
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
                            if going == e.envelope.node {
                                let why = |k| match f.get(&k) {
                                    Some(Value::Bytes(b)) => {
                                        String::from_utf8_lossy(b).into_owned()
                                    }
                                    _ => String::new(),
                                };
                                eprintln!("CHECK going {} {} {}", tick - from, why(2), why(3));
                            }
                            let Some(n) = builds.iter().position(|b| *b == e.envelope.node) else {
                                continue;
                            };
                            let text = |k: u64| match f.get(&k) {
                                Some(Value::Bytes(b)) => String::from_utf8_lossy(b).into_owned(),
                                _ => String::new(),
                            };
                            if n == 0 {
                                eprintln!("CHECK reason {} {} {}", tick - from, text(2), text(3));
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
                                    if n == 0 {
                                        named = Some(read_id(&f[&6]).unwrap());
                                    }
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
        if seat.is_some()
            || (!after && (idle || done.is_some()) && waits.iter().all(Option::is_some))
        {
            break;
        }
    }
    eprintln!(
        "CHECK end {tag} now {} lift {:?} clear {cleared:?} seated {seat:?} waits {waits:?}",
        world_tick(&w),
        lifted.first().copied().flatten()
    );
    let mut unique = std::collections::BTreeSet::new();
    for plan in [ids[&1], others[0].0] {
        for slot in 1..=13 {
            if let Some(id) = in_slot(copy.tree(), plan, slot) {
                assert!(unique.insert(id));
            }
        }
    }
    eprintln!(
        "CHECK total {} {} first {} waiting {}",
        waiting_bar.len() + at_bar.len(),
        unique.len(),
        seen.len(),
        waiting_state.len()
    );
    let places = (1..=slots.len() as u64)
        .filter(|k| in_slot(copy.tree(), ids[&1], *k).is_some())
        .count();
    // `health.json` is written every two seconds of the machine's own time: the next one but one holds every tick.
    let read = || std::fs::read_to_string(w.dir.join("health.json")).unwrap_or_default();
    let written = |h: &str| json::parse(h).ok().and_then(|h| int_of(h.get("written")?));
    let first = written(&read()).unwrap_or(0);
    let end = Instant::now() + Duration::from_secs(60);
    let health = loop {
        let h = read();
        if written(&h).is_some_and(|n| n >= first + 2) {
            break json::parse(&h).unwrap();
        }
        assert!(Instant::now() < end, "health.json is written: {h}");
        std::thread::sleep(Duration::from_millis(200));
    };
    // Read through the snapshot taken after the last tick. No turn writes
    // from the clock thread, and no simulation event or public health label.
    eprintln!("CHECK bar {at_bar:?} final {seen:?} done {done:?}");
    let mut spans: Vec<(String, i64, i64)> = vec![];
    let mut turns = vec![0; crews];
    let crew_names: Vec<_> = carrying
        .iter()
        .map(|id| id.map(replica::world_model::show))
        .collect();
    let mut previous = None;
    loop {
        let line = server.line("worldd: test turns ", 10);
        let mut fields = line.split_whitespace().skip(3);
        let snapshot = fields.next().unwrap().parse::<i64>().unwrap();
        while let Some(at) = fields.next() {
            let tick = at.parse::<i64>().unwrap() / TICK_US;
            assert!(
                previous.is_none_or(|p| p < tick),
                "at most one turn in a tick"
            );
            previous = Some(tick);
            let crew = fields.next().unwrap();
            if let Some((name, _, until)) = spans.last_mut()
                && name == crew
                && *until + 1 == tick - from
            {
                *until += 1;
            } else {
                spans.push((crew.to_owned(), tick - from, tick - from));
            }
            if let Some(n) = crew_names
                .iter()
                .position(|name| name.as_deref() == Some(crew))
                && let Some(start) = lifted[n]
                && tick >= start
                && waits[n].is_none_or(|wait| tick <= start + wait)
            {
                turns[n] += 1;
            }
        }
        if snapshot >= first + 2 {
            break;
        }
    }
    for (name, start, end) in spans {
        eprintln!("CHECK turns {start} {end} {name}");
    }
    if crews > 0 && waits.iter().all(Option::is_some) {
        let last_lift = lifted.iter().flatten().max().unwrap();
        let first_answer = lifted
            .iter()
            .zip(&waits)
            .map(|(a, b)| a.unwrap() + b.unwrap())
            .min()
            .unwrap();
        assert!(*last_lift < first_answer, "all crews hold at once");
    }
    let elapsed: Vec<_> = lifted
        .iter()
        .zip(&waits)
        .map(|(lift, wait)| lift.map(|at| secs(wait.unwrap_or(world_tick(&w) - at))))
        .collect();
    eprintln!(
        "SPREAD {tag} places {places} build {:?} waits {waits:?} turns {turns:?} observed_s {elapsed:?} cpu {:?} wall {:?}",
        done,
        spread(&health, "builds"),
        spread(&health, "ticks")
    );
    if clear_at.is_some() {
        assert!(seat.is_some(), "did not seat after removal");
    }
    Figures {
        turns,
        build: done.unwrap_or(world_tick(&w) - from),
        places,
        waits,
        others: said,
        health,
    }
}

fn int_of(v: &J) -> Option<i64> {
    match v {
        J::Int(n) => i64::try_from(*n).ok(),
        _ => None,
    }
}

/// Median, 99th of a hundred and longest of a histogram in `health.json`, ms.
fn spread(health: &J, of: &str) -> [f64; 3] {
    let h = health.get(of).expect("a histogram");
    ["p50_us", "p99_us", "max_us"].map(|k| int_of(h.get(k).unwrap()).unwrap() as f64 / 1e3)
}

/// CPU budgets, ms at p99 and the longest build tick. The wall time of
/// the whole tick is reported separately.
const WORK_MOST: [f64; 2] = if cfg!(debug_assertions) {
    [75.0, 90.0]
} else {
    [8.0, 12.0]
};

/// The night's row for the ten crews, written passed or not.
struct Row {
    build: i64,
    places: (usize, usize),
    figures: String,
    faults: Vec<String>,
}

impl Drop for Row {
    fn drop(&mut self) {
        if std::thread::panicking() && self.faults.is_empty() {
            self.faults.push("the test panicked".into());
        }
        let faults = self.faults.join("; ").replace(['|', '\n'], " ");
        super::member_variants::write_row(&format!(
            "| beside ten crews that wait | mars:shade_site | {}/{} | - | - | - | - | {:.2} s{} | {} |",
            self.places.0,
            self.places.1,
            secs(self.build),
            self.figures,
            if faults.is_empty() {
                "pass".to_owned()
            } else {
                format!("FAIL: {faults}")
            },
        ));
    }
}

fn secs(ticks: i64) -> f64 {
    ticks as f64 * TICK_US as f64 / 1e6
}

/// The build beside them ends as soon as alone (within a fiftieth), every crew has its [`ANSWER`] within twice the time one
/// waiting crew takes, and the builds' work in a tick stays under [`WORK_MOST`]. The longest whole tick is in the row
/// and has no limit: it is the machine's time, which a shared runner also gives to others.
#[test]
#[ignore = "nightly: ten crews that wait at once (#9234)"]
fn ten_crews_that_wait_and_one_build_that_goes_on() {
    let mut row = Row {
        build: 0,
        places: (0, 5),
        figures: String::new(),
        faults: Vec::new(),
    };
    let alone = world("ten-alone", 0, Obstruction::Pallet);
    let single = world("ten-single", 1, Obstruction::Pallet);
    let among = world("ten-crews", CREWS, Obstruction::Pallet);
    (row.build, row.places.0) = (among.build, among.places);
    let faults = &mut row.faults;
    for (what, f) in [
        ("alone", &alone),
        ("beside one", &single),
        ("beside ten", &among),
    ] {
        if f.turns.contains(&0) {
            faults.push(format!("{what} a crew received no search turn"));
        }
        if f.places != 5 {
            faults.push(format!("{what} the build filled {} of 5 places", f.places));
        }
    }
    if among.build > alone.build + alone.build / 50 {
        faults.push(format!("it took {:.1} s alone", secs(alone.build)));
    }
    let one = single.waits[0];
    let waits: Vec<i64> = among.waits.iter().flatten().copied().collect();
    let longest = waits.iter().copied().max().unwrap_or(0);
    if waits.len() < CREWS {
        let others: std::collections::BTreeSet<&String> = (among.waits.iter().zip(&among.others))
            .filter(|(w, _)| w.is_none())
            .flat_map(|(_, said)| said)
            .collect();
        faults.push(format!(
            "{} of {CREWS} crews had {ANSWER}, the rest said {others:?}",
            waits.len()
        ));
    }
    if one.is_none_or(|one| longest > 2 * one) {
        faults.push(format!(
            "a crew waited {:.1} s for its answer",
            secs(longest)
        ));
    }
    let [median, most_do, most] = spread(&among.health, "builds");
    if most_do > WORK_MOST[0] || most > WORK_MOST[1] {
        faults.push(format!(
            "the builds' work in a tick passed {WORK_MOST:?} ms"
        ));
    }
    let answers = |f: &Figures| {
        f.waits
            .iter()
            .zip(&f.turns)
            .map(|(wait, turns)| match wait {
                Some(ticks) => format!("{:.2}/{turns}", secs(*ticks)),
                None => format!("missing/{turns}"),
            })
            .collect::<Vec<_>>()
            .join(" ")
    };
    row.figures = format!(
        ", {:+.2} s vs alone, lift to answer s/turns {} one {}, build CPU ms median {median:.3} p99 {most_do:.3} max {most:.3}, tick max {:.3} ms",
        secs(among.build - alone.build),
        answers(&among),
        answers(&single),
        spread(&among.health, "ticks")[2],
    );
    assert!(row.faults.is_empty(), "{:?}", row.faults);
}

/// With permanent obstructions both feeds must be exhausted. Track the
/// longer search separately with the same clock and the same time limit.
#[test]
#[ignore = "diagnostic: ten simultaneous searches at fixed obstructions (#9234)"]
fn ten_permanent_obstructions() {
    let one = world("fixed-single", 1, Obstruction::Fixed);
    let ten = world("fixed-ten", CREWS, Obstruction::Fixed);
    assert_eq!((one.places, ten.places), (5, 5));
    assert!(one.turns[0] > 0 && !ten.turns.contains(&0));
    let limit = 2 * one.waits[0].expect("one crew has an answer");
    assert!(
        ten.waits
            .iter()
            .all(|wait| wait.is_some_and(|t| t <= limit)),
        "limit {limit} ticks, ten waits {:?}, turns {:?}",
        ten.waits,
        ten.turns
    );
    let [_, p99, max] = spread(&ten.health, "builds");
    assert!(p99 <= WORK_MOST[0] && max <= WORK_MOST[1]);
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
