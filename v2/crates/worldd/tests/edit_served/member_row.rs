//! #7767: six Souls each send one join and the world builds the two-bay row (`construction/deck_row_2`, 26 places, its
//! middle frame shared) from loose parts beside it. No one sends anything after its join: no creator's edit, no step of
//! a Soul's own. Nothing stands still for over 10 s without the world saying why (`souls:member-waiting`): a body on its
//! way moves, and so does a part on a track of the world's (a lift, a raise, a set-in, a set-down) until the track ends.
use super::member_bay::{field, number, place, slot_kind};
use super::member_unloaded::flat;
use super::*;
use replica::effects::{Cause, Part, read_id};
use replica::rules::json::Value as J;
use replica::world_model::plain;
use std::collections::BTreeSet;
use worldd::assembly::in_slot;

/// The longest the build may stand still with no reason published, and with one.
const SILENT: Duration = Duration::from_secs(10);
const STUCK: Duration = Duration::from_secs(120);
/// The longest one track may take, and how far a body goes to count as on its way, µm.
const TRACK: Duration = Duration::from_secs(40);
const STEP: i64 = 10_000;

#[test]
#[ignore = "nightly: a whole two-bay build, 26 parts one after another"]
fn i7767_six_joins_build_two_bays() {
    let d = scratch("7767-row");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let kinds = root.join("content/kinds");
    let read = |p: &Path| json::parse(&std::fs::read_to_string(p).unwrap()).unwrap();
    let plan = read(&kinds.join("construction/deck_row_2.json"));
    let slots = plan.get("slots").unwrap().obj().unwrap();
    let stock = read(&root.join("tools/playtest/rack-bay/fixtures/two-bay-row-stock.json"));
    let stock = stock.arr().unwrap();
    assert_eq!((slots.len(), stock.len()), (26, 26));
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
    std::fs::copy(
        kinds.join("body/humanoid.json"),
        entries.join("humanoid.json"),
    )
    .unwrap();
    let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
    // West of the row, clear of the loose parts.
    let w = seed_entries(
        &d,
        &testworld::generate(1, 0).unwrap().text,
        6,
        (x / 1000 - 9, z / 1000),
        Some(&entries),
    );
    let content = J::Obj(seeded_entries(&w));
    let structure = sim::structure::Structure::from_entries(&content);
    let author = creator(0xe3);
    static_creator(&w, author.0);
    let socket = d.join("s");
    let server = serve_clocked(&w, &socket);
    server.line("listening ", 120);
    let (_, rules) = served_copy(&w);
    let ground = |k: &str, dx, dz| on_ground(&w, &rules, k, ((x + dx) * 1000, (z + dz) * 1000));
    let num = |v: &J| match v {
        J::Int(i) => i64::try_from(*i).unwrap(),
        _ => panic!("a whole number"),
    };
    let mut ops = vec![ground(field(&plan, "kind"), 0, 0)];
    for row in stock {
        let kind = field(row, "kind");
        let slot = &slots[number(slots, field(row, "place")) as usize - 1].1;
        assert_eq!(slot_kind(slot), kind);
        let at_mm = row.get("atMm").unwrap().arr().unwrap();
        let mut op = ground(kind, num(&at_mm[0]), num(&at_mm[2]));
        let Op::Place { name, at, .. } = &mut op else {
            unreachable!()
        };
        *name = ops.len() as u64 + 1;
        at.orientation = Quat::from_yaw_mdeg(num(row.get("yawMdeg").unwrap())).unwrap();
        ops.push(op);
    }
    let ids = place(&w, &socket, author, &ops);
    let site = ids[&1];
    let stock: BTreeSet<Id> = ids.values().copied().filter(|id| *id != site).collect();
    let (mut copy, _) = served_copy(&w);

    // Everything the world writes from here on is read once, in order.
    let mut log = std::fs::File::open(w.dir.join("log")).unwrap();
    let mut base = Vec::new();
    log.read_to_end(&mut base).unwrap();
    let start = sim::log::recover(&base).unwrap();
    let mut cursor = sim::log::At {
        record: start.first + start.records.len() as u64,
        offset: start.end as u64,
        crc: start.last_crc,
    };
    let mut hands: Vec<Hand> = w.souls.iter().map(|s| Hand::new(&socket, &w, *s)).collect();
    let pin = pinned_activity(&w, "mars:carry_activity");
    let got = hands[0].act("activity:propose", site, BTreeMap::from([(1, pin)]));
    assert_eq!(got.kind, 1, "{got:?}");
    let build = created_by(&w, &got.entries, "mars:carry_activity@");
    for h in &mut hands {
        let got = h.act("activity:join", build, BTreeMap::new());
        assert_eq!(got.kind, 1, "{got:?}");
    }

    let mut placed: BTreeMap<u64, Id> = BTreeMap::new();
    let mut waits: BTreeMap<String, (i64, i64)> = BTreeMap::new();
    let (mut why, mut last) = (String::new(), String::new());
    let (mut waited, mut moved, mut progress) = (0, world_tick(&w), world_tick(&w));
    let mut feet: BTreeMap<Id, Vec3> = BTreeMap::new();
    let mut track = None;
    let mut shown = 0;
    let told = |v: &Value| match v {
        Value::Bytes(b) => String::from_utf8_lossy(b).into_owned(),
        v => format!("{v:?}"),
    };
    loop {
        for l in server.lines.try_iter() {
            eprintln!("  world: {l}");
        }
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
        let now = world_tick(&w);
        if now >= shown + 100 {
            shown = now;
            let at = feet
                .iter()
                .map(|(b, p)| format!("{}:({},{})", b.counter(), p.x / 1000, p.z / 1000));
            eprintln!(
                "TRIAL {} bodies {}",
                now * TICK_US,
                at.collect::<Vec<_>>().join(" ")
            );
        }
        for bytes in chunk.records {
            if sim::recorder::is_input(&bytes) {
                continue;
            }
            let part = Part::read(&bytes).unwrap();
            if let Some(Value::Array(rows)) = part.rest.get(&answers::BODIES) {
                for (body, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                    let at = feet.entry(body).or_insert(pose.position);
                    if flat(*at, pose.position) > STEP {
                        *at = pose.position;
                        moved = now;
                    }
                }
            }
            if part.effects.is_empty() {
                continue;
            }
            structure
                .check(copy.tree(), &part.effects)
                .unwrap_or_else(|r| panic!("{last}: {r:?}"));
            copy.apply(&part).unwrap();
            for e in &part.effects {
                let env = e.envelope;
                assert!(!matches!(env.actor, Actor::Creator(_)), "a creator's edit");
                for v in e.events.iter().flatten() {
                    let f = &v.fields;
                    match v.name.as_str() {
                        "souls:member-waiting" => {
                            assert_eq!(env.cause, Cause::World);
                            let next = told(&f[&2]);
                            if !why.is_empty() && next != why {
                                let n = waits.entry(why.clone()).or_default();
                                *n = (n.0 + 1, n.1.max(now - waited));
                            }
                            if next != why {
                                waited = now;
                            }
                            why = next;
                            let more = f.get(&3).map(told).unwrap_or_default();
                            eprintln!("{} waits {why:?} {more}", env.at);
                            moved = now;
                        }
                        "souls:carry-track" => {
                            let load = read_id(&f[&2]).unwrap();
                            let Value::Text(phase) = &f[&3] else {
                                panic!("a phase")
                            };
                            let runs = ["souls:lift", "souls:raise", "souls:fit", "souls:set-down"];
                            track = runs.contains(&phase.as_str()).then_some(now);
                            last = format!("{} of {}", phase.as_str(), load.counter());
                            eprintln!("{} {last}", env.at);
                            moved = now;
                        }
                        "souls:member-step" | "souls:activity-started" => {
                            moved = now;
                            let mut t = format!(
                                "{} {} on {} by {:?} {f:?}",
                                env.at,
                                v.name.as_str(),
                                env.node.counter(),
                                env.actor
                            );
                            t.truncate(t.char_indices().nth(420).map_or(t.len(), |c| c.0));
                            eprintln!("TRIAL {t}");
                        }
                        _ => {
                            let mut t = format!(
                                "{} {} on {} by {:?} {f:?}",
                                env.at,
                                v.name.as_str(),
                                env.node.counter(),
                                env.actor
                            );
                            t.truncate(t.char_indices().nth(420).map_or(t.len(), |c| c.0));
                            eprintln!("TRIAL {t}");
                        }
                    }
                }
            }
            for k in 1..=slots.len() as u64 {
                let id = in_slot(copy.tree(), site, k);
                match (placed.get(&k), id) {
                    (Some(old), _) => assert_eq!(id, Some(*old), "{}", slots[k as usize - 1].0),
                    (None, Some(id)) => {
                        assert!(stock.contains(&id));
                        placed.insert(k, id);
                        let at = part.effects[0].envelope.at;
                        let (name, n) = (&slots[k as usize - 1].0, placed.len());
                        eprintln!("{at} {n} of 26: {name}");
                        progress = now;
                    }
                    _ => {}
                }
            }
        }
        // Done when every place is filled and no crew of the build is left at work.
        let t = copy.tree();
        let crews = t
            .children(t.handle(w.ground).unwrap())
            .unwrap()
            .iter()
            .filter_map(|h| t.node(*h))
            .filter(|n| {
                n.fields()
                    .get(&worldd::engine::steps::F_MEMBER_ACTIVITY)
                    .is_some_and(|p| *p == build.to_value())
            })
            .count();
        if placed.len() == 26 && crews == 0 {
            break;
        }
        let state = || {
            let open = slots
                .iter()
                .enumerate()
                .filter(|(k, _)| !placed.contains_key(&(*k as u64 + 1)))
                .map(|(_, s)| s.0.as_str())
                .collect::<Vec<_>>();
            format!(
                "{} of 26 placed; last {last}; waits {why:?}; open {open:?}",
                placed.len()
            )
        };
        let on_track = track.is_some_and(|from| world_since(&w, from) <= TRACK);
        assert!(
            !why.is_empty() || on_track || world_since(&w, moved) <= SILENT,
            "nothing moves and no reason is published: {}",
            state()
        );
        assert!(world_since(&w, progress) <= STUCK, "stopped: {}", state());
        pass(&w, Duration::from_millis(250));
    }
    for (why, (n, most)) in waits {
        eprintln!(
            "waited {n} times, at most {} ms: {why}",
            most * TICK_US / 1000
        );
    }
    // Every joint the entry declares, once each, and no other; the three frames are braced.
    let t = copy.tree();
    let of: BTreeMap<Id, u64> = placed.iter().map(|(k, id)| (*id, *k)).collect();
    assert_eq!(of.keys().copied().collect::<BTreeSet<_>>(), stock);
    let pair = |a: u64, b: u64| (a.min(b), a.max(b));
    let (mut want, mut have) = (Vec::new(), Vec::new());
    for (k, id) in &placed {
        let joins = slots[*k as usize - 1].1.get("joins").and_then(J::arr);
        for j in joins.unwrap_or_default() {
            want.push(pair(*k, number(slots, field(j, "to"))));
        }
        for e in t.links_at(*id) {
            let (ty, [a, b], ..) = t.link(e.link).unwrap();
            if structure.joint(ty.as_str()) && *id == a {
                have.push(pair(of[&a], of[&b]));
            }
        }
    }
    want.sort();
    have.sort();
    assert_eq!(want, have);
    assert!(structure.waits(t, site).unwrap().is_empty());
    let frames: BTreeSet<u64> = (1..=26)
        .filter(|k| slot_kind(&slots[*k as usize - 1].1) == "mars:rack_upright_12ft")
        .collect();
    let braced: BTreeSet<u64> = structure.braced(t, site).unwrap().into_iter().collect();
    assert_eq!(braced, frames);
    for id in &stock {
        let n = t.node(t.handle(*id).unwrap()).unwrap();
        assert_eq!(n.parent(), Some(site), "{}", plain(n.kind().as_str()));
    }
    assert!(hands[1..].iter().all(|h| h.sequence == 1) && hands[0].sequence == 2);
    let (replay, _) = served_copy(&w);
    assert_eq!(
        t.state_hashes_whole().unwrap(),
        replay.tree().state_hashes_whole().unwrap()
    );
}
