//! #9142: six Souls each send one join and the world builds the row of two bays and two storeys
//! (`construction/deck_row_2_storey_2`, 43 places on three 6.1 m frames) from loose parts beside it. No one sends
//! anything after its join. The run says every place as it is filled and every wait as it is said, and where it stops.
//! The creator sets the lower storey ([`LOWER`]); the four sheets of the upper deck are still missing ([`STAND`]).
use super::member_bay::{field, place, slot_kind};
use super::member_unloaded::flat;
use super::*;
use replica::effects::{Part, read_id};
use replica::rules::json::Value as J;
use replica::world_model::{plain, show};
use worldd::assembly::in_slot;

/// A build that fills no place for this long has stopped. A bound on the test, not a rule of the build.
const STOPPED: Duration = Duration::from_secs(240);
/// How many places the creator fills beforehand, unless a run says otherwise: the lower storey and its deck.
const LOWER: usize = 25;
/// How many of the 43 stand in the end today: all but the four sheets of the upper deck, which are not handed up by a
/// joined build yet.
const STAND: usize = 39;
/// The run takes no more real time than this.
const REAL_MOST: Duration = Duration::from_secs(75 * 60);

fn set_field(v: &mut J, key: &str, to: J) {
    let J::Obj(o) = v else { panic!("an object") };
    match o.iter_mut().find(|(k, _)| k == key) {
        Some(slot) => slot.1 = to,
        None => o.push((key.to_owned(), to)),
    }
}

fn write(v: &J) -> String {
    match v {
        J::Null => "null".into(),
        J::Bool(b) => b.to_string(),
        J::Int(i) => i.to_string(),
        J::Str(s) => format!("{s:?}"),
        J::Arr(a) => format!("[{}]", a.iter().map(write).collect::<Vec<_>>().join(",")),
        J::Obj(o) => format!(
            "{{{}}}",
            o.iter()
                .map(|(k, v)| format!("{k:?}:{}", write(v)))
                .collect::<Vec<_>>()
                .join(",")
        ),
        J::Num(n) => n.clone(),
    }
}

/// Where each place's loose part lies, mm from the site, and its turn: the frames beside and before the row, the beams
/// on either side of it, the joists beyond its far end, the sheets beyond its near one. `away`: the outer frames lie
/// with their heads away from the row, else as the plan's own turn has them.
fn lies(label: &str, away: bool) -> (i64, i64, i64) {
    if label == "stair" {
        return (-6_500, -6_000, 0);
    }
    let nth = |s: &str| s.parse::<i64>().unwrap();
    let mut w = label.split('_');
    let (what, bay) = (w.next().unwrap(), nth(w.next().unwrap()));
    let rest: Vec<&str> = w.collect();
    let upper = label.contains("upper");
    let out = if bay == 1 { -1 } else { 1 };
    match what {
        "frame" => match bay {
            1 => (2900, -3048, if away { 90_000 } else { 270_000 }),
            2 => (-2900, -3048, 90_000),
            _ => (0, 6500, if away { 270_000 } else { 90_000 }),
        },
        "beam" => {
            let side = if label.ends_with("_l") { -1 } else { 1 };
            let k = ["low", "high", "upper"]
                .iter()
                .position(|l| *l == rest[0])
                .unwrap() as i64;
            (side * (4900 + 1300 * k), out * 1448, 0)
        }
        "joist" => {
            let x = if upper { 5600 } else { 2700 };
            (-out * x, 4000 + 1000 * (nth(rest[0]) - 1), 0)
        }
        "sheet" => {
            let x = if upper { 5900 } else { 3100 };
            (out * x, -7800 - 1900 * (nth(rest[0]) - 1), 0)
        }
        _ => panic!("no spot for {label}"),
    }
}

/// The upper storey, on a lower one that the creator has set: its beams and the timbers of its floor go in.
/// `STOREYS_PRE` first places of the plan are filled by the creator before anybody joins, [`LOWER`] unless it says so;
/// `STOREYS_LAY=away` lets the two outer frames lie with their heads away from the row beforehand; `STOREYS_PLAN` names
/// another plan.
#[test]
#[ignore = "nightly: a whole upper storey over two bays, one part after another"]
fn i9142_six_joins_build_the_upper_storey_of_two_bays() {
    let d = scratch("9142-row");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let kinds = root.join("content/kinds");
    let read = |p: &Path| json::parse(&std::fs::read_to_string(p).unwrap()).unwrap();
    let pre: usize = std::env::var("STOREYS_PRE").map_or(LOWER, |n| n.parse().unwrap());
    let away = std::env::var("STOREYS_LAY").is_ok_and(|v| v == "away");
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
    for (from, to) in [
        ("body/humanoid.json", "humanoid.json"),
        ("seating/stool.json", "stool.json"),
    ] {
        std::fs::copy(kinds.join(from), entries.join(to)).unwrap();
    }
    // The library's plan opens no joined build yet: this world's copy does.
    let name = std::env::var("STOREYS_PLAN").unwrap_or("deck_row_2_storey_2".into());
    let mut plan = read(&kinds.join(format!("construction/{name}.json")));
    let build = r#"{"build": {"kind": "mars:carry_activity", "most": 1}}"#;
    set_field(&mut plan, "children", json::parse(build).unwrap());
    std::fs::write(entries.join(format!("{name}.json")), write(&plan)).unwrap();
    let slots = plan.get("slots").unwrap().obj().unwrap();
    let n = slots.len();
    assert_eq!(n, if name == "deck_row_2" { 26 } else { 43 });

    let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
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
    let ground =
        |k: &str, dx: i64, dz: i64| on_ground(&w, &rules, k, ((x + dx) * 1000, (z + dz) * 1000));
    let mut ops = vec![ground(field(&plan, "kind"), 0, 0)];
    let mut labels = BTreeMap::new();
    for (label, slot) in &slots[pre..] {
        let (dx, dz, yaw) = lies(label, away);
        let mut op = ground(slot_kind(slot), dx, dz);
        let Op::Place { name, at, .. } = &mut op else {
            unreachable!()
        };
        *name = ops.len() as u64 + 1;
        at.orientation = Quat::from_yaw_mdeg(yaw).unwrap();
        labels.insert(*name, label.as_str());
        ops.push(op);
    }
    // The test world's open ground ends with the last 16 m square a thing reaches: stools far out keep it open.
    for (dx, dz) in [
        (-12_500, -13_000),
        (0, -13_000),
        (12_500, -13_000),
        (-12_500, 11_000),
        (12_500, 11_000),
    ] {
        let mut op = ground("eden:stool", dx, dz);
        let Op::Place { name, .. } = &mut op else {
            unreachable!()
        };
        *name = ops.len() as u64 + 1;
        ops.push(op);
    }
    let ids = place(&w, &socket, author, &ops);
    let site = ids[&1];
    let staged: BTreeMap<Id, &str> = labels.iter().map(|(k, l)| (ids[k], *l)).collect();
    if pre > 0 {
        let ops: Vec<Op> = slots[..pre]
            .iter()
            .enumerate()
            .map(|(k, (_, slot))| {
                let mut op = ground(slot_kind(slot), 0, 0);
                let Op::Place {
                    name, parent, at, ..
                } = &mut op
                else {
                    unreachable!()
                };
                *name = k as u64 + 1;
                *parent = Ref::Node(site);
                *at = Spot {
                    slot: Some(k as u64 + 1),
                    position: Vec3::ZERO,
                    orientation: Quat::IDENTITY,
                    support: Support::Slot,
                };
                op
            })
            .collect();
        super::member_wait::edit_more(&w, &socket, author, &ops);
    }
    let (mut copy, _) = served_copy(&w);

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
    for (k, h) in hands.iter_mut().enumerate() {
        let got = h.act("activity:join", build, BTreeMap::new());
        eprintln!("Soul {k} joins: {} {} {}", got.kind, got.reason, got.detail);
        assert_eq!(got.kind, 1, "Soul {k}: {got:?}");
    }
    eprintln!("members: {:?}", tree_members(&w, build));
    let bodies: Vec<Id> = w.souls.iter().map(|s| body_of(&w, *s)).collect();
    for (k, b) in bodies.iter().enumerate() {
        eprintln!("Soul {k} is {}", show(*b));
    }
    for (id, l) in &staged {
        eprintln!("{} lies for {l}", show(*id));
    }

    let from = world_tick(&w);
    let began = Instant::now();
    let mut placed: BTreeMap<u64, Id> = (1..=n as u64)
        .filter_map(|k| Some((k, in_slot(copy.tree(), site, k)?)))
        .collect();
    eprintln!("START with {} of {n} filled", placed.len());
    assert_eq!(placed.len(), pre);
    let told = |v: &Value| match v {
        Value::Bytes(b) => String::from_utf8_lossy(b).into_owned(),
        v => format!("{v:?}"),
    };
    let mut feet: BTreeMap<Id, Vec3> = BTreeMap::new();
    let (mut why, mut last) = (String::new(), String::from("the joins"));
    let (mut progress, mut shown) = (from, from);
    let stands = |feet: &BTreeMap<Id, Vec3>| {
        bodies
            .iter()
            .map(|b| {
                feet.get(b).map_or("?".to_owned(), |p| {
                    let m = |a: i64, o: i64| (a / 1000 - o) as f64 / 1000.0;
                    format!("{:.2},{:.2}^{:.2}", m(p.x, x), m(p.z, z), m(p.y, 0))
                })
            })
            .collect::<Vec<_>>()
            .join(" ")
    };
    let stopped = loop {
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
        let at = now - from;
        for bytes in chunk.records {
            if sim::recorder::is_input(&bytes) {
                continue;
            }
            let part = Part::read(&bytes).unwrap();
            if let Some(Value::Array(rows)) = part.rest.get(&answers::BODIES) {
                for (body, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                    feet.insert(body, pose.position);
                }
            }
            if part.effects.is_empty() {
                continue;
            }
            structure
                .check(copy.tree(), &part.effects)
                .unwrap_or_else(|r| panic!("{last}: {r:?}"));
            copy.apply(&part).unwrap();
            for v in part.effects.iter().flat_map(|e| e.events.iter().flatten()) {
                let f = &v.fields;
                match v.name.as_str() {
                    "souls:member-waiting" => {
                        why = told(&f[&2]);
                        let more = f.get(&3).map(told).unwrap_or_default();
                        eprintln!("tick {at} waits {why:?} {more}");
                    }
                    "souls:carry-track" => {
                        let load = read_id(&f[&2]).unwrap();
                        let Value::Text(phase) = &f[&3] else {
                            panic!("a phase")
                        };
                        last = format!(
                            "{} of {}",
                            phase.as_str(),
                            staged.get(&load).copied().unwrap_or("a part")
                        );
                        eprintln!("tick {at} {last}");
                    }
                    _ => {}
                }
            }
            for k in 1..=n as u64 {
                let id = in_slot(copy.tree(), site, k);
                match (placed.get(&k), id) {
                    (Some(old), _) if id != Some(*old) => {
                        eprintln!("tick {at} LOST {}", slots[k as usize - 1].0);
                        placed.remove(&k);
                    }
                    (None, Some(id)) => {
                        placed.insert(k, id);
                        eprintln!(
                            "tick {at} PLACED {} of {n}: {} ({})",
                            placed.len(),
                            slots[k as usize - 1].0,
                            staged.get(&id).copied().unwrap_or("?")
                        );
                        progress = now;
                    }
                    _ => {}
                }
            }
        }
        if world_since(&w, progress) >= Duration::from_secs(15)
            && world_since(&w, shown) >= Duration::from_secs(5)
        {
            shown = now;
            eprintln!("tick {at} feet {}", stands(&feet));
        }
        if placed.len() == n {
            break None;
        }
        if world_since(&w, progress) > STOPPED {
            break Some("stopped");
        }
        if began.elapsed() > REAL_MOST {
            break Some("out of real time");
        }
        pass(&w, Duration::from_millis(250));
    };
    let t = copy.tree();
    for (id, l) in &staged {
        let node = t.node(t.handle(*id).unwrap()).unwrap();
        if node.parent() != Some(site) && plain(node.kind().as_str()) == "mars:rack_upright_6m" {
            eprintln!("{l} at {:?} in {:?}", node.place(), node.parent().map(show));
        }
    }
    let open: Vec<&str> = (1..=n as u64)
        .filter(|k| !placed.contains_key(k))
        .map(|k| slots[k as usize - 1].0.as_str())
        .collect();
    eprintln!(
        "RESULT {} of {n} (of them {pre} by the creator), last place at tick {}, {:?}: last {last}; waits {why:?}; feet {}; open {open:?}",
        placed.len(),
        progress - from,
        stopped,
        stands(&feet),
    );
    let near = bodies
        .iter()
        .filter(|b| {
            feet.get(b)
                .is_some_and(|p| flat(*p, v3(x * 1000, 0, z * 1000)) < 15 * M)
        })
        .count();
    eprintln!("{near} of 6 within 15 m of the site");
    let stand = placed.len();
    assert!(stand >= STAND.min(n), "{stand} of {n} places filled");
}
